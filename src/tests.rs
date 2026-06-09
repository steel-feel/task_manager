use actix_web::{test, web, App};
use crate::cache::AppState;
use crate::handlers;
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
use serde_json::json;
use chrono::Utc;

async fn setup_test_app(db_name: &str) -> (impl actix_web::dev::Service<
    actix_http::Request,
    Response = actix_web::dev::ServiceResponse,
    Error = actix_web::Error,
>, SqlitePool) {
    let database_url = format!("sqlite://{}", db_name);
    let _ = std::fs::remove_file(db_name);

    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect(&database_url)
        .await
        .expect("Failed to create test pool");

    // Run migrations
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("Failed to run migrations");

    let app_state = web::Data::new(AppState::new(pool.clone(), "test_secret_key_1234567890".to_string()));

    let app = test::init_service(
        App::new()
            .app_data(app_state.clone())
            .service(handlers::seed::seed_users)
            .service(handlers::auth::login)
            .service(handlers::auth::verify_2fa)
            .service(handlers::dev::get_latest_email_log)
            .service(handlers::tasks::create_task)
            .service(handlers::tasks::assign_tasks)
            .service(handlers::tasks::view_my_tasks)
    ).await;

    (app, pool)
}

#[tokio::test]
async fn test_2fa_validation_edge_cases() {
    let (app, pool) = setup_test_app("test_task_manager_edge.db").await;

    // 1. Seed users
    let req = test::TestRequest::post().uri("/seed/users").to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    // 2. Start login to get challenge_id
    let req = test::TestRequest::post()
        .uri("/auth/login")
        .set_json(json!({
            "email": "admin@example.com",
            "password": "admin_password"
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = test::read_body_json(resp).await;
    let challenge_id = body["challenge_id"].as_str().expect("challenge_id exists").to_string();

    // 3. Test incorrect code
    let req = test::TestRequest::post()
        .uri("/auth/verify-2fa")
        .set_json(json!({
            "challenge_id": challenge_id,
            "code": "000000" // Wrong code
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_web::http::StatusCode::UNAUTHORIZED);

    // 4. Test expired code
    // Manually set expiration to past in database
    let past_time = Utc::now() - chrono::Duration::minutes(10);
    sqlx::query("UPDATE two_fa_challenges SET expires_at = ? WHERE id = ?")
        .bind(past_time)
        .bind(&challenge_id)
        .execute(&pool)
        .await
        .expect("Failed to update challenge expiration");

    // Get the correct code
    let req = test::TestRequest::get().uri("/dev/email-logs/latest").to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = test::read_body_json(resp).await;
    let correct_code = body["code"].as_str().expect("code exists").to_string();

    // Try to verify with expired challenge
    let req = test::TestRequest::post()
        .uri("/auth/verify-2fa")
        .set_json(json!({
            "challenge_id": challenge_id,
            "code": correct_code
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_web::http::StatusCode::UNAUTHORIZED);

    // 5. Test reused code
    // Start login again
    let req = test::TestRequest::post()
        .uri("/auth/login")
        .set_json(json!({
            "email": "admin@example.com",
            "password": "admin_password"
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = test::read_body_json(resp).await;
    let challenge_id = body["challenge_id"].as_str().expect("challenge_id exists").to_string();

    // Get the new correct code
    let req = test::TestRequest::get().uri("/dev/email-logs/latest").to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = test::read_body_json(resp).await;
    let correct_code = body["code"].as_str().expect("code exists").to_string();

    // First verification (success)
    let req = test::TestRequest::post()
        .uri("/auth/verify-2fa")
        .set_json(json!({
            "challenge_id": challenge_id,
            "code": &correct_code
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = test::read_body_json(resp).await;
    assert!(body.get("access_token").is_some());

    // Second verification (reuse - failure)
    let req = test::TestRequest::post()
        .uri("/auth/verify-2fa")
        .set_json(json!({
            "challenge_id": challenge_id,
            "code": correct_code
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_web::http::StatusCode::UNAUTHORIZED);

    // Clean up
    let _ = std::fs::remove_file("test_task_manager_edge.db");
}

#[tokio::test]
async fn test_task_manager_flow() {
    let (app, pool) = setup_test_app("test_task_manager_flow.db").await;

    // 1. Seed users
    let req = test::TestRequest::post().uri("/seed/users").to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    // Retrieve James Bond's user ID from the database for later assignment
    let james_bond: (String,) = sqlx::query_as("SELECT id FROM users WHERE email = ?")
        .bind("jamesbond@example.com")
        .fetch_one(&pool)
        .await
        .expect("James Bond should exist in db");
    let james_bond_id = james_bond.0;

    // 2. Start login as Admin
    let req = test::TestRequest::post()
        .uri("/auth/login")
        .set_json(json!({
            "email": "admin@example.com",
            "password": "admin_password"
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = test::read_body_json(resp).await;
    let challenge_id = body["challenge_id"].as_str().expect("challenge_id exists").to_string();
    assert!(body.get("access_token").is_none());

    // 3. Retrieve verification code
    let req = test::TestRequest::get().uri("/dev/email-logs/latest").to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = test::read_body_json(resp).await;
    let admin_code = body["code"].as_str().expect("code exists").to_string();

    // 4. Verify Admin 2FA
    let req = test::TestRequest::post()
        .uri("/auth/verify-2fa")
        .set_json(json!({
            "challenge_id": challenge_id,
            "code": admin_code
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = test::read_body_json(resp).await;
    let admin_token = body["access_token"].as_str().expect("access_token exists").to_string();

    // 5. Create exactly 5 tasks as Admin
    let mut task_ids = Vec::new();
    for i in 1..=5 {
        let req = test::TestRequest::post()
            .uri("/tasks")
            .insert_header(("Authorization", format!("Bearer {}", admin_token)))
            .set_json(json!({
                "title": format!("Task {}", i),
                "description": format!("Description for task {}", i),
                "status": "todo",
                "priority": "medium",
                "due_date": Utc::now() + chrono::Duration::days(1)
            }))
            .to_request();
        let resp = test::call_service(&app, req).await;
        assert!(resp.status().is_success());
        let body: serde_json::Value = test::read_body_json(resp).await;
        let task_id = body["id"].as_str().expect("task id exists").to_string();
        task_ids.push(task_id);
    }
    assert_eq!(task_ids.len(), 5);

    // 6. Assign exactly 3 of those tasks to James Bond
    let assigned_tasks = vec![task_ids[0].clone(), task_ids[1].clone(), task_ids[2].clone()];
    let req = test::TestRequest::post()
        .uri("/tasks/assign")
        .insert_header(("Authorization", format!("Bearer {}", admin_token)))
        .set_json(json!({
            "task_ids": assigned_tasks,
            "user_id": james_bond_id
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    // 7. Start login as James Bond and retrieve verification code
    let req = test::TestRequest::post()
        .uri("/auth/login")
        .set_json(json!({
            "email": "jamesbond@example.com",
            "password": "staff_password"
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = test::read_body_json(resp).await;
    let jb_challenge_id = body["challenge_id"].as_str().expect("challenge_id exists").to_string();

    let req = test::TestRequest::get().uri("/dev/email-logs/latest").to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = test::read_body_json(resp).await;
    let jb_code = body["code"].as_str().expect("code exists").to_string();

    // 8. Verify James Bond 2FA
    let req = test::TestRequest::post()
        .uri("/auth/verify-2fa")
        .set_json(json!({
            "challenge_id": jb_challenge_id,
            "code": jb_code
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = test::read_body_json(resp).await;
    let jb_token = body["access_token"].as_str().expect("access_token exists").to_string();

    // Attempt to create a task as James Bond (must return 403 Forbidden)
    let req = test::TestRequest::post()
        .uri("/tasks")
        .insert_header(("Authorization", format!("Bearer {}", jb_token)))
        .set_json(json!({
            "title": "Unauthorized Task",
            "description": "I should not be allowed to create this",
            "status": "todo",
            "priority": "low",
            "due_date": Utc::now() + chrono::Duration::days(1)
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_web::http::StatusCode::FORBIDDEN);

    // 9. Call GET /tasks/view-my-tasks as James Bond (cache.hit = false, exactly 3 tasks)
    let req = test::TestRequest::get()
        .uri("/tasks/view-my-tasks")
        .insert_header(("Authorization", format!("Bearer {}", jb_token)))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = test::read_body_json(resp).await;
    
    let tasks = body["tasks"].as_array().expect("tasks is array");
    assert_eq!(tasks.len(), 3);
    assert_eq!(body["cache"]["hit"].as_bool(), Some(false));
    assert_eq!(body["summary"]["total_assigned_tasks"].as_u64(), Some(3));

    // 10. Call GET /tasks/view-my-tasks again (cache.hit = true)
    let req = test::TestRequest::get()
        .uri("/tasks/view-my-tasks")
        .insert_header(("Authorization", format!("Bearer {}", jb_token)))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = test::read_body_json(resp).await;

    let tasks = body["tasks"].as_array().expect("tasks is array");
    assert_eq!(tasks.len(), 3);
    assert_eq!(body["cache"]["hit"].as_bool(), Some(true));
    assert_eq!(body["summary"]["total_assigned_tasks"].as_u64(), Some(3));

    // Clean up
    let _ = std::fs::remove_file("test_task_manager_flow.db");
}
