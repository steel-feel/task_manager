use actix_web::{get, web, HttpResponse, Responder};
use crate::cache::AppState;

#[get("/dev/email-logs/latest")]
pub async fn get_latest_email_log(data: web::Data<AppState>) -> impl Responder {
    match data.latest_2fa_code.get("latest") {
        Some(code) => HttpResponse::Ok().json(serde_json::json!({ "code": code.value() })),
        None => HttpResponse::NotFound().json(serde_json::json!({ "error": "No logs found" })),
    }
}
