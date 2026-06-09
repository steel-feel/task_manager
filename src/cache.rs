use dashmap::DashMap;
use crate::models::Task;
use std::sync::Arc;

pub type TaskCache = Arc<DashMap<String, Vec<Task>>>;

pub struct AppState {
    pub db: sqlx::SqlitePool,
    pub task_cache: TaskCache,
    pub latest_2fa_code: Arc<DashMap<String, String>>, // userId -> latestCode (simulating email logs)
    pub jwt_secret: String,
}

impl AppState {
    pub fn new(db: sqlx::SqlitePool, jwt_secret: String) -> Self {
        Self {
            db,
            task_cache: Arc::new(DashMap::new()),
            latest_2fa_code: Arc::new(DashMap::new()),
            jwt_secret,
        }
    }

    pub fn invalidate_cache(&self, user_id: &str) {
        self.task_cache.remove(user_id);
    }
}
