use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Utc};
use sqlx::FromRow;

#[derive(Debug, Serialize, Deserialize, Clone, FromRow)]
pub struct User {
    pub id: String,
    pub email: String,
    pub password_hash: String,
    pub role: String, // 'admin' or 'staff'
}

#[derive(Debug, Serialize, Deserialize, Clone, FromRow)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub priority: String,
    pub due_date: DateTime<Utc>,
    pub assigned_to: Option<String>,
    pub created_by: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, FromRow)]
pub struct TwoFaChallenge {
    pub id: String,
    pub user_id: String,
    pub code: String,
    pub expires_at: DateTime<Utc>,
    pub used: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UserView {
    pub email: String,
    pub role: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TaskViewResponse {
    pub user: UserView,
    pub tasks: Vec<Task>,
    pub summary: TaskSummary,
    pub cache: CacheMetadata,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TaskSummary {
    pub total_assigned_tasks: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CacheMetadata {
    pub hit: bool,
}
