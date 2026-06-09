use actix_web::{get, post, web, HttpResponse, Responder};
use crate::cache::AppState;
use crate::models::{Task, TaskViewResponse, UserView, TaskSummary, CacheMetadata};
use crate::auth::Claims;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct CreateTaskRequest {
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub priority: String,
    pub due_date: DateTime<Utc>,
}

#[post("/tasks")]
pub async fn create_task(
    data: web::Data<AppState>,
    claims: Claims,
    body: web::Json<CreateTaskRequest>,
) -> impl Responder {
    if claims.role != "admin" {
        return HttpResponse::Forbidden().json(serde_json::json!({ "error": "Admin only" }));
    }

    let task_id = Uuid::new_v4().to_string();
    let res = sqlx::query(
        "INSERT INTO tasks (id, title, description, status, priority, due_date, created_by) VALUES (?, ?, ?, ?, ?, ?, ?)"
    )
    .bind(&task_id)
    .bind(&body.title)
    .bind(&body.description)
    .bind(&body.status)
    .bind(&body.priority)
    .bind(&body.due_date)
    .bind(&claims.sub)
    .execute(&data.db)
    .await;

    match res {
        Ok(_) => {
            let task = Task {
                id: task_id,
                title: body.title.clone(),
                description: body.description.clone(),
                status: body.status.clone(),
                priority: body.priority.clone(),
                due_date: body.due_date,
                assigned_to: None,
                created_by: claims.sub,
            };
            HttpResponse::Ok().json(task)
        }
        Err(e) => HttpResponse::InternalServerError().body(e.to_string()),
    }
}

#[derive(Deserialize)]
pub struct AssignTaskRequest {
    pub task_ids: Vec<String>,
    pub user_id: String,
}

#[post("/tasks/assign")]
pub async fn assign_tasks(
    data: web::Data<AppState>,
    claims: Claims,
    body: web::Json<AssignTaskRequest>,
) -> impl Responder {
    if claims.role != "admin" {
        return HttpResponse::Forbidden().json(serde_json::json!({ "error": "Admin only" }));
    }

    // Update database
    for task_id in &body.task_ids {
        sqlx::query(
            "UPDATE tasks SET assigned_to = ? WHERE id = ?"
        )
        .bind(&body.user_id)
        .bind(task_id)
        .execute(&data.db)
        .await
        .expect("Failed to update task");
    }

    // Invalidate cache for the assigned user
    data.invalidate_cache(&body.user_id);

    HttpResponse::Ok().json(serde_json::json!({ "message": format!("Assigned {} tasks to user {}", body.task_ids.len(), body.user_id) }))
}

#[get("/tasks/view-my-tasks")]
pub async fn view_my_tasks(
    data: web::Data<AppState>,
    claims: Claims,
) -> impl Responder {
    let user_id = claims.sub.clone();

    // Check cache
    if let Some(cached_tasks) = data.task_cache.get(&user_id) {
        let tasks = cached_tasks.value().clone();
        let response = TaskViewResponse {
            user: UserView { email: claims.email, role: claims.role },
            tasks: tasks.clone(),
            summary: TaskSummary { total_assigned_tasks: tasks.len() },
            cache: CacheMetadata { hit: true },
        };
        return HttpResponse::Ok().json(response);
    }

    // Load from DB
    let tasks = sqlx::query_as::<_, Task>(
        "SELECT * FROM tasks WHERE assigned_to = ?"
    )
    .bind(&user_id)
    .fetch_all(&data.db)
    .await
    .expect("Failed to fetch tasks");

    // Save to cache
    data.task_cache.insert(user_id, tasks.clone());

    let response = TaskViewResponse {
        user: UserView { email: claims.email, role: claims.role },
        tasks: tasks.clone(),
        summary: TaskSummary { total_assigned_tasks: tasks.len() },
        cache: CacheMetadata { hit: false },
    };

    HttpResponse::Ok().json(response)
}
