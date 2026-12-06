use std::time::Duration;

use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
};
use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{HeaderMap, header::AUTHORIZATION, request::Parts},
};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    AppState,
    error::{ApiResult, AppError, bad},
};

#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct AuthUser {
    pub id: i64,
    pub name: String,
    pub role: String,
}

impl AuthUser {
    pub fn is_admin(&self) -> bool {
        self.role == "admin"
    }
    pub fn require_admin(&self) -> Result<(), AppError> {
        if self.is_admin() {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    headers
        .get(AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(str::to_string)
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let token = bearer(&parts.headers).ok_or(AppError::Unauthorized)?;
        sqlx::query_as::<_, AuthUser>(
            "SELECT u.id, u.name, u.role FROM sessions s JOIN users u ON u.id = s.user_id
             WHERE s.token = ? AND u.active = 1 AND s.created_at > datetime('now', '-7 days')",
        )
        .bind(token)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::Unauthorized)
    }
}

pub fn hash_pin(pin: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(pin.as_bytes(), &salt)
        .expect("argon2 hashing with default params cannot fail")
        .to_string()
}

pub fn verify_pin(pin: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| {
            Argon2::default()
                .verify_password(pin.as_bytes(), &h)
                .is_ok()
        })
        .unwrap_or(false)
}

pub fn validate_pin(pin: &str) -> Result<(), AppError> {
    if (4..=8).contains(&pin.len()) && pin.bytes().all(|b| b.is_ascii_digit()) {
        Ok(())
    } else {
        Err(bad("PIN must be 4–8 digits"))
    }
}

fn new_token() -> String {
    let mut b = [0u8; 32];
    OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[derive(Deserialize)]
pub struct LoginIn {
    user_id: i64,
    pin: String,
}

pub async fn login(State(s): State<AppState>, Json(b): Json<LoginIn>) -> ApiResult<Value> {
    let row: Option<(i64, String, String, String)> =
        sqlx::query_as("SELECT id, name, role, pin_hash FROM users WHERE id = ? AND active = 1")
            .bind(b.user_id)
            .fetch_optional(&s.db)
            .await?;
    let Some((id, name, role, hash)) = row else {
        return Err(bad("Unknown user"));
    };
    let pin = b.pin;
    let ok = tokio::task::spawn_blocking(move || verify_pin(&pin, &hash))
        .await
        .unwrap_or(false);
    if !ok {
        // Slow down PIN guessing.
        tokio::time::sleep(Duration::from_millis(500)).await;
        return Err(bad("Wrong PIN"));
    }
    let token = new_token();
    sqlx::query("INSERT INTO sessions (token, user_id) VALUES (?, ?)")
        .bind(&token)
        .bind(id)
        .execute(&s.wdb)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE created_at < datetime('now', '-7 days')")
        .execute(&s.wdb)
        .await?;
    Ok(Json(
        json!({ "token": token, "user": { "id": id, "name": name, "role": role } }),
    ))
}

pub async fn logout(State(s): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    if let Some(t) = bearer(&headers) {
        sqlx::query("DELETE FROM sessions WHERE token = ?")
            .bind(t)
            .execute(&s.wdb)
            .await?;
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn me(u: AuthUser) -> ApiResult<AuthUser> {
    Ok(Json(u))
}
