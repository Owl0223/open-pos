use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, SqliteConnection};

use super::clean;
use crate::{
    AppState,
    auth::AuthUser,
    error::{ApiResult, AppError, bad},
};

#[derive(Serialize, FromRow)]
pub struct Shift {
    id: i64,
    user_id: i64,
    user_name: Option<String>,
    opened_at: String,
    closed_at: Option<String>,
    opening_float: i64,
    counted_cash: Option<i64>,
    expected_cash: Option<i64>,
    note: Option<String>,
}

const SHIFT_SELECT: &str =
    "SELECT sh.id, sh.user_id, u.name AS user_name, sh.opened_at, sh.closed_at,
    sh.opening_float, sh.counted_cash, sh.expected_cash, sh.note
    FROM shifts sh LEFT JOIN users u ON u.id = sh.user_id";

pub async fn open_shift_id(
    conn: &mut SqliteConnection,
    user_id: i64,
) -> Result<Option<i64>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT id FROM shifts WHERE user_id = ? AND closed_at IS NULL ORDER BY id DESC LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(conn)
    .await?)
}

/// Figures for a shift: cash expected in the drawer = float + cash taken − cash refunded.
async fn stats(conn: &mut SqliteConnection, shift_id: i64, float: i64) -> Result<Value, AppError> {
    let (count, total): (i64, i64) =
        sqlx::query_as("SELECT COUNT(*), COALESCE(SUM(total), 0) FROM sales WHERE shift_id = ?")
            .bind(shift_id)
            .fetch_one(&mut *conn)
            .await?;
    let by_method: Vec<(String, i64)> = sqlx::query_as(
        "SELECT p.method, COALESCE(SUM(p.amount), 0) FROM payments p JOIN sales s ON s.id = p.sale_id
         WHERE s.shift_id = ? GROUP BY p.method ORDER BY 2 DESC",
    )
    .bind(shift_id)
    .fetch_all(&mut *conn)
    .await?;
    let (refunds, cash_refunds): (i64, i64) = sqlx::query_as(
        "SELECT COALESCE(SUM(amount), 0), COALESCE(SUM(CASE WHEN method = 'cash' THEN amount ELSE 0 END), 0)
         FROM refunds WHERE shift_id = ?",
    )
    .bind(shift_id)
    .fetch_one(&mut *conn)
    .await?;
    let no_sale: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM drawer_events WHERE shift_id = ? AND reason = 'no_sale'",
    )
    .bind(shift_id)
    .fetch_one(&mut *conn)
    .await?;
    let cash_sales = by_method
        .iter()
        .find(|m| m.0 == "cash")
        .map(|m| m.1)
        .unwrap_or(0);
    Ok(json!({
        "sales_count": count,
        "sales_total": total,
        "by_method": by_method.into_iter().map(|(m, a)| json!({ "method": m, "amount": a })).collect::<Vec<_>>(),
        "refunds": refunds,
        "cash_sales": cash_sales,
        "cash_refunds": cash_refunds,
        "expected_cash": float + cash_sales - cash_refunds,
        "no_sale_opens": no_sale,
    }))
}

pub async fn current(State(s): State<AppState>, u: AuthUser) -> ApiResult<Value> {
    let mut conn = s.db.acquire().await?;
    let Some(id) = open_shift_id(&mut conn, u.id).await? else {
        return Ok(Json(Value::Null));
    };
    let shift: Shift = sqlx::query_as(&format!("{SHIFT_SELECT} WHERE sh.id = ?"))
        .bind(id)
        .fetch_one(&mut *conn)
        .await?;
    let st = stats(&mut conn, id, shift.opening_float).await?;
    Ok(Json(json!({ "shift": shift, "stats": st })))
}

#[derive(Deserialize)]
pub struct OpenIn {
    #[serde(default)]
    opening_float: i64,
}

pub async fn open(
    State(s): State<AppState>,
    u: AuthUser,
    Json(b): Json<OpenIn>,
) -> ApiResult<Value> {
    if b.opening_float < 0 {
        return Err(bad("Opening float cannot be negative"));
    }
    let mut tx = s.wdb.begin().await?;
    if open_shift_id(&mut tx, u.id).await?.is_some() {
        return Err(bad("You already have an open shift"));
    }
    sqlx::query("INSERT INTO shifts (user_id, opening_float) VALUES (?, ?)")
        .bind(u.id)
        .bind(b.opening_float)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    current(State(s), u).await
}

#[derive(Deserialize)]
pub struct CloseIn {
    counted_cash: i64,
    note: Option<String>,
}

pub async fn close(
    State(s): State<AppState>,
    u: AuthUser,
    Json(b): Json<CloseIn>,
) -> ApiResult<Value> {
    if b.counted_cash < 0 {
        return Err(bad("Counted cash cannot be negative"));
    }
    let mut tx = s.wdb.begin().await?;
    let id = open_shift_id(&mut tx, u.id)
        .await?
        .ok_or_else(|| bad("You have no open shift"))?;
    let float: i64 = sqlx::query_scalar("SELECT opening_float FROM shifts WHERE id = ?")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    let st = stats(&mut tx, id, float).await?;
    let expected = st["expected_cash"].as_i64().unwrap_or(0);
    sqlx::query(
        "UPDATE shifts SET closed_at = CURRENT_TIMESTAMP, counted_cash = ?, expected_cash = ?, note = ? WHERE id = ?",
    )
    .bind(b.counted_cash)
    .bind(expected)
    .bind(clean(b.note))
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let shift: Shift = sqlx::query_as(&format!("{SHIFT_SELECT} WHERE sh.id = ?"))
        .bind(id)
        .fetch_one(&s.db)
        .await?;
    Ok(Json(json!({ "shift": shift, "stats": st })))
}

/// Admins see every shift; cashiers see their own.
pub async fn list(State(s): State<AppState>, u: AuthUser) -> ApiResult<Vec<Shift>> {
    let rows = sqlx::query_as(&format!(
        "{SHIFT_SELECT} WHERE (?1 = 1 OR sh.user_id = ?2) ORDER BY sh.id DESC LIMIT 100"
    ))
    .bind(u.is_admin())
    .bind(u.id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}
