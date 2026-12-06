use axum::{
    Json,
    extract::{Path, State},
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::{devices, settings};
use crate::{
    AppState,
    auth::AuthUser,
    error::{ApiResult, AppError, bad},
    terminal::{self, Provider},
};

#[derive(Serialize, FromRow)]
pub struct TerminalPayment {
    id: i64,
    device_id: Option<i64>,
    provider: String,
    amount: i64,
    currency: String,
    status: String,
    provider_ref: Option<String>,
    message: Option<String>,
    sale_id: Option<i64>,
    created_at: String,
}

async fn fetch(s: &AppState, id: i64) -> Result<TerminalPayment, AppError> {
    Ok(sqlx::query_as(
        "SELECT id, device_id, provider, amount, currency, status, provider_ref, message, sale_id, created_at
         FROM terminal_payments WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&s.db)
    .await?)
}

async fn provider_for(s: &AppState, device_id: i64) -> Result<Provider, AppError> {
    let d = devices::fetch(&s.db, device_id).await?;
    let st = settings::load(&s.db).await?;
    Provider::configure(
        &d.terminal_provider,
        d.terminal_reader.as_deref(),
        d.terminal_simulated,
        &st,
    )
    .map_err(bad)
}

#[derive(Deserialize)]
pub struct StartIn {
    device_id: i64,
    amount: i64,
}

/// Send an amount to this till's card terminal. Poll `GET` for the result.
pub async fn start(
    State(s): State<AppState>,
    u: AuthUser,
    Json(b): Json<StartIn>,
) -> ApiResult<TerminalPayment> {
    if b.amount <= 0 {
        return Err(bad("Amount must be more than zero"));
    }
    let provider = provider_for(&s, b.device_id).await?;
    let currency = settings::load(&s.db).await?["currency"].clone();
    let id = sqlx::query(
        "INSERT INTO terminal_payments (device_id, user_id, provider, amount, currency) VALUES (?,?,?,?,?)",
    )
    .bind(b.device_id)
    .bind(u.id)
    .bind(provider.name())
    .bind(b.amount)
    .bind(&currency)
    .execute(&s.wdb)
    .await?
    .last_insert_rowid();
    tokio::spawn(terminal::run(s.clone(), id, provider, b.amount, currency));
    Ok(Json(fetch(&s, id).await?))
}

pub async fn get(
    State(s): State<AppState>,
    _u: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<TerminalPayment> {
    Ok(Json(fetch(&s, id).await?))
}

/// Cancel a payment still waiting for the card, or void an approved one that
/// never became a sale (e.g. checkout failed after the card was charged).
pub async fn cancel(
    State(s): State<AppState>,
    _u: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<TerminalPayment> {
    let p = fetch(&s, id).await?;
    let provider = match p.device_id {
        Some(d) => provider_for(&s, d).await.ok(),
        None => None,
    };
    match (p.status.as_str(), p.sale_id) {
        ("pending", _) => {
            sqlx::query("UPDATE terminal_payments SET status = 'cancelled', message = 'Cancelled at the till', updated_at = CURRENT_TIMESTAMP WHERE id = ? AND status = 'pending'")
                .bind(id)
                .execute(&s.wdb)
                .await?;
            if let Some(pr) = provider {
                pr.cancel(p.provider_ref.as_deref()).await;
            }
        }
        ("approved", None) => {
            let pr =
                provider.ok_or_else(|| bad("Cannot reach this payment's terminal to void it"))?;
            pr.refund(p.provider_ref.as_deref().unwrap_or(""), p.amount)
                .await
                .map_err(|e| bad(format!("Void failed: {e}")))?;
            sqlx::query("UPDATE terminal_payments SET status = 'voided', refunded = amount, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(id)
                .execute(&s.wdb)
                .await?;
        }
        ("approved", Some(_)) => {
            return Err(bad(
                "This payment belongs to a sale; refund the sale instead",
            ));
        }
        _ => {}
    }
    Ok(Json(fetch(&s, id).await?))
}
