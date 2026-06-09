use actix_web::{post, web, HttpResponse, Responder};
use crate::cache::AppState;
use crate::models::{User, TwoFaChallenge};
use crate::auth::{generate_2fa_code, create_jwt};
use uuid::Uuid;
use chrono::{Utc, Duration};
use serde::Deserialize;
use argon2::{
    PasswordHash, PasswordVerifier, Argon2,
};

#[derive(Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[post("/auth/login")]
pub async fn login(
    data: web::Data<AppState>,
    body: web::Json<LoginRequest>,
) -> impl Responder {
    let user = sqlx::query_as::<_, User>(
        "SELECT * FROM users WHERE email = ?"
    )
    .bind(&body.email)
    .fetch_optional(&data.db)
    .await;

    match user {
        Ok(Some(user)) => {
            let parsed_hash = PasswordHash::new(&user.password_hash).expect("Invalid hash in DB");
            if Argon2::default().verify_password(body.password.as_bytes(), &parsed_hash).is_ok() {
                let challenge_id = Uuid::new_v4().to_string();
                let code = generate_2fa_code();
                let expires_at = Utc::now() + Duration::minutes(5);

                sqlx::query(
                    "INSERT INTO two_fa_challenges (id, user_id, code, expires_at) VALUES (?, ?, ?, ?)"
                )
                .bind(&challenge_id)
                .bind(&user.id)
                .bind(&code)
                .bind(expires_at)
                .execute(&data.db)
                .await
                .expect("Failed to insert challenge");

                // Log to console as required
                println!("2FA Code for {}: {}", user.email, code);
                
                // Save for dev endpoint
                data.latest_2fa_code.insert("latest".to_string(), code);

                HttpResponse::Ok().json(serde_json::json!({ "challenge_id": challenge_id }))
            } else {
                HttpResponse::Unauthorized().json(serde_json::json!({ "error": "Invalid password" }))
            }
        }
        Ok(None) => HttpResponse::Unauthorized().json(serde_json::json!({ "error": "User not found" })),
        Err(e) => HttpResponse::InternalServerError().body(e.to_string()),
    }
}

#[derive(Deserialize)]
pub struct Verify2FaRequest {
    pub challenge_id: String,
    pub code: String,
}

#[post("/auth/verify-2fa")]
pub async fn verify_2fa(
    data: web::Data<AppState>,
    body: web::Json<Verify2FaRequest>,
) -> impl Responder {
    let challenge = sqlx::query_as::<_, TwoFaChallenge>(
        "SELECT * FROM two_fa_challenges WHERE id = ? AND used = FALSE"
    )
    .bind(&body.challenge_id)
    .fetch_optional(&data.db)
    .await;

    match challenge {
        Ok(Some(challenge)) => {
            if challenge.code == body.code && challenge.expires_at > Utc::now() {
                // Mark as used
                sqlx::query(
                    "UPDATE two_fa_challenges SET used = TRUE WHERE id = ?"
                )
                .bind(&challenge.id)
                .execute(&data.db)
                .await
                .expect("Failed to update challenge");

                let user = sqlx::query_as::<_, User>(
                    "SELECT * FROM users WHERE id = ?"
                )
                .bind(&challenge.user_id)
                .fetch_one(&data.db)
                .await
                .expect("User not found");

                let token = create_jwt(&user, &data.jwt_secret).expect("Failed to create JWT");
                HttpResponse::Ok().json(serde_json::json!({ "access_token": token }))
            } else {
                HttpResponse::Unauthorized().json(serde_json::json!({ "error": "Invalid or expired code" }))
            }
        }
        Ok(None) => HttpResponse::Unauthorized().json(serde_json::json!({ "error": "Invalid challenge or code already used" })),
        Err(e) => HttpResponse::InternalServerError().body(e.to_string()),
    }
}
