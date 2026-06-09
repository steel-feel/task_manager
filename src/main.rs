mod models;
mod auth;
mod cache;
mod handlers;

#[cfg(test)]
mod tests;

use actix_web::{web, App, HttpServer, middleware::Logger};
use sqlx::sqlite::SqlitePoolOptions;
use dotenvy::dotenv;
use std::env;
use crate::cache::AppState;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    dotenv().ok();
    env_logger::init_from_env(env_logger::Env::new().default_filter_or("info"));

    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let jwt_secret = env::var("JWT_SECRET").expect("JWT_SECRET must be set");
    let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = env::var("PORT").unwrap_or_else(|_| "8080".to_string());
    let port: u16 = port.parse().expect("PORT must be a number");

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("Failed to create pool");

    // Run migrations
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("Failed to run migrations");

    let app_state = web::Data::new(AppState::new(pool, jwt_secret));

    println!("Server running at http://{}:{}", host, port);

    HttpServer::new(move || {
        App::new()
            .app_data(app_state.clone())
            .wrap(Logger::default())
            .service(handlers::seed::seed_users)
            .service(handlers::auth::login)
            .service(handlers::auth::verify_2fa)
            .service(handlers::dev::get_latest_email_log)
            .service(handlers::tasks::create_task)
            .service(handlers::tasks::assign_tasks)
            .service(handlers::tasks::view_my_tasks)
    })
    .bind((host, port))?
    .run()
    .await
}
