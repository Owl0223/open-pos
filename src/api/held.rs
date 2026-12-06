//! Parked carts: a customer steps away, the cashier parks the order and serves
//! the next person. Stored server-side so any till can resume it.

use axum::{
    Json,
    extract::{Path, State},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    AppState,
    auth::AuthUser,
    error::{ApiResult, bad},
};

pub async fn list(State(s): State<AppState>, _u: AuthUser) -> ApiResult<Vec<Value>> {
    let rows: Vec<(i64, String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT h.id, h.label, h.data, h.created_at, u.name FROM held_orders h
         LEFT JOIN users u ON u.id = h.user_id ORDER BY h.id",
    )
    .fetch_all(&s.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(id, label, data, created_at, user)| {
                json!({
                    "id": id, "label": label, "created_at": created_at, "user_name": user,
                    "data": serde_json::from_str::<Value>(&data).unwrap_or(Value::Null),
                })
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
pub struct HeldIn {
    label: String,
    data: Value,
}

pub async fn create(
    State(s): State<AppState>,
    u: AuthUser,
    Json(b): Json<HeldIn>,
) -> ApiResult<Value> {
    let label = b.label.trim();
    let label = if label.is_empty() {
        "Parked order"
    } else {
        label
    };
    let data = b.data.to_string();
    if data.len() > 256 * 1024 {
        return Err(bad("Order is too large to park"));
    }
    let id = sqlx::query("INSERT INTO held_orders (user_id, label, data) VALUES (?, ?, ?)")
        .bind(u.id)
        .bind(label)
        .bind(data)
        .execute(&s.wdb)
        .await?
        .last_insert_rowid();
    Ok(Json(json!({ "id": id })))
}

pub async fn remove(
    State(s): State<AppState>,
    _u: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<Value> {
    sqlx::query("DELETE FROM held_orders WHERE id = ?")
        .bind(id)
        .execute(&s.wdb)
        .await?;
    Ok(Json(json!({ "ok": true })))
}
