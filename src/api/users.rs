use axum::{
    Json,
    extract::{Path, State},
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{
    AppState,
    auth::{AuthUser, hash_pin, validate_pin},
    error::{ApiResult, AppError, bad},
};

#[derive(Serialize, FromRow)]
pub struct User {
    id: i64,
    name: String,
    role: String,
    active: bool,
    created_at: String,
}

#[derive(Serialize, FromRow)]
pub struct PublicUser {
    id: i64,
    name: String,
    role: String,
}

/// Names shown on the sign-in screen (tap your name, enter your PIN).
pub async fn public_list(State(s): State<AppState>) -> ApiResult<Vec<PublicUser>> {
    let rows =
        sqlx::query_as("SELECT id, name, role FROM users WHERE active = 1 ORDER BY role, name")
            .fetch_all(&s.db)
            .await?;
    Ok(Json(rows))
}

pub async fn list(State(s): State<AppState>, u: AuthUser) -> ApiResult<Vec<User>> {
    u.require_admin()?;
    let rows = sqlx::query_as(
        "SELECT id, name, role, active, created_at FROM users ORDER BY active DESC, name",
    )
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

fn check_role(r: &str) -> Result<(), AppError> {
    if r == "admin" || r == "cashier" {
        Ok(())
    } else {
        Err(bad("Role must be admin or cashier"))
    }
}

#[derive(Deserialize)]
pub struct UserIn {
    name: String,
    pin: String,
    role: String,
}

pub async fn create(
    State(s): State<AppState>,
    u: AuthUser,
    Json(b): Json<UserIn>,
) -> ApiResult<User> {
    u.require_admin()?;
    let name = b.name.trim();
    if name.is_empty() {
        return Err(bad("Name is required"));
    }
    validate_pin(&b.pin)?;
    check_role(&b.role)?;
    let hash = hash_pin(&b.pin);
    let id = sqlx::query("INSERT INTO users (name, pin_hash, role) VALUES (?, ?, ?)")
        .bind(name)
        .bind(hash)
        .bind(&b.role)
        .execute(&s.wdb)
        .await?
        .last_insert_rowid();
    fetch(&s, id).await
}

#[derive(Deserialize)]
pub struct UserPatch {
    name: Option<String>,
    pin: Option<String>,
    role: Option<String>,
    active: Option<bool>,
}

pub async fn update(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
    Json(b): Json<UserPatch>,
) -> ApiResult<User> {
    u.require_admin()?;
    let mut tx = s.wdb.begin().await?;
    let (role, active): (String, bool) =
        sqlx::query_as("SELECT role, active FROM users WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(AppError::NotFound)?;

    let new_role = b.role.clone().unwrap_or(role.clone());
    let new_active = b.active.unwrap_or(active);
    check_role(&new_role)?;
    if role == "admin" && active && (new_role != "admin" || !new_active) {
        let others: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM users WHERE role = 'admin' AND active = 1 AND id != ?",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if others == 0 {
            return Err(bad("Keep at least one active admin"));
        }
    }

    if let Some(name) = b.name.as_deref().map(str::trim) {
        if name.is_empty() {
            return Err(bad("Name is required"));
        }
        sqlx::query("UPDATE users SET name = ? WHERE id = ?")
            .bind(name)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(pin) = b.pin.as_deref().filter(|p| !p.is_empty()) {
        validate_pin(pin)?;
        sqlx::query("UPDATE users SET pin_hash = ? WHERE id = ?")
            .bind(hash_pin(pin))
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("UPDATE users SET role = ?, active = ? WHERE id = ?")
        .bind(&new_role)
        .bind(new_active)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if !new_active || b.pin.is_some() {
        // Sign the user out everywhere when they are disabled or their PIN changes.
        if id != u.id {
            sqlx::query("DELETE FROM sessions WHERE user_id = ?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    fetch(&s, id).await
}

async fn fetch(s: &AppState, id: i64) -> ApiResult<User> {
    let row = sqlx::query_as("SELECT id, name, role, active, created_at FROM users WHERE id = ?")
        .bind(id)
        .fetch_one(&s.db)
        .await?;
    Ok(Json(row))
}
