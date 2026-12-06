use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::products::{Product, fetch_product};
use crate::{
    AppState,
    auth::AuthUser,
    error::{ApiResult, AppError, bad},
};

#[derive(Deserialize)]
pub struct AdjustIn {
    /// receive | waste | adjust | count
    reason: String,
    value: f64,
    note: Option<String>,
}

/// - receive: add `value` units (a delivery)
/// - waste:   remove `value` units (spoiled, broken, expired)
/// - adjust:  add a signed correction
/// - count:   a stocktake; `value` is the counted quantity
pub async fn adjust(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
    Json(b): Json<AdjustIn>,
) -> ApiResult<Product> {
    u.require_admin()?;
    if !b.value.is_finite() || b.value.abs() > 1e9 {
        return Err(bad("Invalid quantity"));
    }
    let mut tx = s.wdb.begin().await?;
    let stock: f64 = sqlx::query_scalar("SELECT stock FROM products WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound)?;
    let delta = match b.reason.as_str() {
        "receive" => b.value.abs(),
        "waste" => -b.value.abs(),
        "adjust" => b.value,
        "count" => b.value - stock,
        _ => return Err(bad("Reason must be receive, waste, adjust or count")),
    };
    let delta = (delta * 1000.0).round() / 1000.0;
    if delta != 0.0 {
        sqlx::query(
            "UPDATE products SET stock = stock + ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
        )
        .bind(delta)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO stock_movements (product_id, delta, reason, user_id, note) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(delta)
        .bind(&b.reason)
        .bind(u.id)
        .bind(super::clean(b.note))
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(Json(fetch_product(&s.db, id).await?))
}

#[derive(Deserialize)]
pub struct MovementQuery {
    product_id: Option<i64>,
    limit: Option<i64>,
}

#[derive(Serialize, FromRow)]
pub struct Movement {
    id: i64,
    product_id: i64,
    product_name: Option<String>,
    delta: f64,
    reason: String,
    ref_id: Option<i64>,
    user_name: Option<String>,
    note: Option<String>,
    created_at: String,
}

pub async fn movements(
    State(s): State<AppState>,
    u: AuthUser,
    Query(q): Query<MovementQuery>,
) -> ApiResult<Vec<Movement>> {
    u.require_admin()?;
    let rows = sqlx::query_as(
        "SELECT m.id, m.product_id, p.name AS product_name, m.delta, m.reason, m.ref_id,
                u.name AS user_name, m.note, m.created_at
         FROM stock_movements m
         LEFT JOIN products p ON p.id = m.product_id
         LEFT JOIN users u ON u.id = m.user_id
         WHERE (?1 IS NULL OR m.product_id = ?1)
         ORDER BY m.id DESC LIMIT ?2",
    )
    .bind(q.product_id)
    .bind(q.limit.unwrap_or(200).clamp(1, 2000))
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}
