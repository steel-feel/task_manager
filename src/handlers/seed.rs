use actix_web::{post, web, HttpResponse, Responder};
use crate::cache::AppState;
use crate::models::User;
use uuid::Uuid;
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHasher, SaltString},
    Argon2,
};

#[post("/seed/users")]
pub async fn seed_users(data: web::Data<AppState>) -> impl Responder {
    let argon2 = Argon2::default();
    let salt = SaltString::generate(&mut OsRng);

    let admin_password = "admin_password";
    let admin_hash = argon2
        .hash_password(admin_password.as_bytes(), &salt)
        .expect("Error hashing password")
        .to_string();

    let staff_password = "staff_password";
    let staff_hash = argon2
        .hash_password(staff_password.as_bytes(), &salt)
        .expect("Error hashing password")
        .to_string();

    let admin_id = Uuid::new_v4().to_string();
    let staff_id = Uuid::new_v4().to_string();

    let res = sqlx::query(
        "INSERT OR IGNORE INTO users (id, email, password_hash, role) VALUES (?, ?, ?, ?), (?, ?, ?, ?)"
    )
    .bind(&admin_id)
    .bind("admin@example.com")
    .bind(&admin_hash)
    .bind("admin")
    .bind(&staff_id)
    .bind("jamesbond@example.com")
    .bind(&staff_hash)
    .bind("staff")
    .execute(&data.db)
    .await;

    match res {
        Ok(_) => HttpResponse::Ok().json(serde_json::json!({"message": "Users seeded successfully"})),
        Err(e) => HttpResponse::InternalServerError().body(e.to_string()),
    }
}
