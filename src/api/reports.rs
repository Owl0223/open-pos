use axum::{
    Json,
    extract::{Query, State},
    http::header::{CONTENT_DISPOSITION, CONTENT_TYPE},
    response::IntoResponse,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use super::valid_date;
use crate::{
    AppState,
    auth::AuthUser,
    error::{ApiResult, AppError},
};

#[derive(Deserialize)]
pub struct Range {
    from: Option<String>,
    to: Option<String>,
}

/// Resolve the requested range to local-time YYYY-MM-DD bounds (default: today).
async fn range(pool: &SqlitePool, r: Range) -> Result<(String, String), AppError> {
    let today: String = sqlx::query_scalar("SELECT date('now', 'localtime')")
        .fetch_one(pool)
        .await?;
    let from = r
        .from
        .filter(|d| valid_date(d))
        .unwrap_or_else(|| today.clone());
    let to = r.to.filter(|d| valid_date(d)).unwrap_or(today);
    Ok(if from <= to { (from, to) } else { (to, from) })
}

const IN_RANGE: &str = "date(s.created_at, 'localtime') BETWEEN ?1 AND ?2";

pub async fn summary(
    State(s): State<AppState>,
    u: AuthUser,
    Query(r): Query<Range>,
) -> ApiResult<Value> {
    u.require_admin()?;
    let db = &s.db;
    let (from, to) = range(db, r).await?;

    let (count, subtotal, discount, tax, total): (i64, i64, i64, i64, i64) = sqlx::query_as(&format!(
        "SELECT COUNT(*), COALESCE(SUM(subtotal),0), COALESCE(SUM(discount),0), COALESCE(SUM(tax),0),
                COALESCE(SUM(total),0) FROM sales s WHERE {IN_RANGE}"
    ))
    .bind(&from)
    .bind(&to)
    .fetch_one(db)
    .await?;

    let (refund_count, refunds): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(*), COALESCE(SUM(amount),0) FROM refunds
         WHERE date(created_at, 'localtime') BETWEEN ?1 AND ?2",
    )
    .bind(&from)
    .bind(&to)
    .fetch_one(db)
    .await?;

    let cogs: i64 = sqlx::query_scalar(&format!(
        "SELECT CAST(COALESCE(ROUND(SUM(si.unit_cost * (si.qty - si.refunded_qty))), 0) AS INTEGER)
         FROM sale_items si JOIN sales s ON s.id = si.sale_id WHERE {IN_RANGE}"
    ))
    .bind(&from)
    .bind(&to)
    .fetch_one(db)
    .await?;

    let by_method: Vec<(String, i64, i64)> = sqlx::query_as(&format!(
        "SELECT p.method, COALESCE(SUM(p.amount),0), COUNT(DISTINCT p.sale_id)
         FROM payments p JOIN sales s ON s.id = p.sale_id WHERE {IN_RANGE}
         GROUP BY p.method ORDER BY 2 DESC"
    ))
    .bind(&from)
    .bind(&to)
    .fetch_all(db)
    .await?;

    let by_day: Vec<(String, i64, i64)> = sqlx::query_as(&format!(
        "SELECT date(s.created_at, 'localtime') AS d, COUNT(*), COALESCE(SUM(s.total),0)
         FROM sales s WHERE {IN_RANGE} GROUP BY d ORDER BY d"
    ))
    .bind(&from)
    .bind(&to)
    .fetch_all(db)
    .await?;

    let by_hour: Vec<(i64, i64, i64)> = sqlx::query_as(&format!(
        "SELECT CAST(strftime('%H', s.created_at, 'localtime') AS INTEGER) AS h, COUNT(*), COALESCE(SUM(s.total),0)
         FROM sales s WHERE {IN_RANGE} GROUP BY h ORDER BY h"
    ))
    .bind(&from)
    .bind(&to)
    .fetch_all(db)
    .await?;

    let top_products: Vec<(String, f64, i64)> = sqlx::query_as(&format!(
        "SELECT si.name, COALESCE(SUM(si.qty),0.0), COALESCE(SUM(si.total),0)
         FROM sale_items si JOIN sales s ON s.id = si.sale_id WHERE {IN_RANGE}
         GROUP BY COALESCE(si.product_id, si.name) ORDER BY 3 DESC LIMIT 10"
    ))
    .bind(&from)
    .bind(&to)
    .fetch_all(db)
    .await?;

    let by_category: Vec<(String, String, i64)> = sqlx::query_as(&format!(
        "SELECT COALESCE(c.name, 'Uncategorised'), COALESCE(c.color, '#94a3b8'), COALESCE(SUM(si.total),0)
         FROM sale_items si JOIN sales s ON s.id = si.sale_id
         LEFT JOIN products p ON p.id = si.product_id LEFT JOIN categories c ON c.id = p.category_id
         WHERE {IN_RANGE} GROUP BY 1, 2 ORDER BY 3 DESC"
    ))
    .bind(&from)
    .bind(&to)
    .fetch_all(db)
    .await?;

    let by_cashier: Vec<(String, i64, i64)> = sqlx::query_as(&format!(
        "SELECT COALESCE(u.name, '—'), COUNT(*), COALESCE(SUM(s.total),0)
         FROM sales s LEFT JOIN users u ON u.id = s.user_id WHERE {IN_RANGE}
         GROUP BY s.user_id ORDER BY 3 DESC"
    ))
    .bind(&from)
    .bind(&to)
    .fetch_all(db)
    .await?;

    let low_stock: Vec<(i64, String, f64, f64)> = sqlx::query_as(
        "SELECT id, name, stock, low_stock FROM products
         WHERE active = 1 AND track_stock = 1 AND stock <= low_stock ORDER BY stock, name LIMIT 50",
    )
    .fetch_all(db)
    .await?;

    let net = total - refunds;
    Ok(Json(json!({
        "from": from, "to": to,
        "sales_count": count,
        "subtotal": subtotal,
        "discount": discount,
        "tax": tax,
        "total": total,
        "refund_count": refund_count,
        "refunds": refunds,
        "net": net,
        "avg_ticket": if count > 0 { total / count } else { 0 },
        "cogs": cogs,
        // Profit on goods actually kept: revenue net of tax and refunds, minus their cost.
        "gross_profit": net - tax - cogs,
        "by_method": by_method.iter().map(|(m, a, c)| json!({ "method": m, "amount": a, "count": c })).collect::<Vec<_>>(),
        "by_day": by_day.iter().map(|(d, c, t)| json!({ "day": d, "count": c, "total": t })).collect::<Vec<_>>(),
        "by_hour": by_hour.iter().map(|(h, c, t)| json!({ "hour": h, "count": c, "total": t })).collect::<Vec<_>>(),
        "top_products": top_products.iter().map(|(n, q, r)| json!({ "name": n, "qty": q, "revenue": r })).collect::<Vec<_>>(),
        "by_category": by_category.iter().map(|(n, c, t)| json!({ "name": n, "color": c, "total": t })).collect::<Vec<_>>(),
        "by_cashier": by_cashier.iter().map(|(n, c, t)| json!({ "name": n, "count": c, "total": t })).collect::<Vec<_>>(),
        "low_stock": low_stock.iter().map(|(id, n, s, l)| json!({ "id": id, "name": n, "stock": s, "low_stock": l })).collect::<Vec<_>>(),
    })))
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub async fn sales_csv(
    State(s): State<AppState>,
    u: AuthUser,
    Query(r): Query<Range>,
) -> Result<impl IntoResponse, AppError> {
    u.require_admin()?;
    let (from, to) = range(&s.db, r).await?;
    let money = super::settings::money(&super::settings::load(&s.db).await?);
    let cents = |c: i64| money.plain(c);
    // receipt, date, cashier, subtotal, discount, tax, total, refunded, status, payments
    type CsvRow = (
        String,
        String,
        Option<String>,
        i64,
        i64,
        i64,
        i64,
        i64,
        String,
        Option<String>,
    );
    let rows: Vec<CsvRow> =
        sqlx::query_as(&format!(
            "SELECT COALESCE(s.receipt_no, ''), datetime(s.created_at, 'localtime'), u.name, s.subtotal, s.discount,
                    s.tax, s.total, s.refunded, s.status,
                    (SELECT group_concat(method || ':' || amount, ' ')
                     FROM payments WHERE sale_id = s.id)
             FROM sales s LEFT JOIN users u ON u.id = s.user_id WHERE {IN_RANGE} ORDER BY s.id"
        ))
        .bind(&from)
        .bind(&to)
        .fetch_all(&s.db)
        .await?;

    let mut out =
        String::from("receipt,date,cashier,subtotal,discount,tax,total,refunded,status,payments\n");
    for r in rows {
        out.push_str(
            &[
                csv_field(&r.0),
                r.1,
                csv_field(r.2.as_deref().unwrap_or("")),
                cents(r.3),
                cents(r.4),
                cents(r.5),
                cents(r.6),
                cents(r.7),
                r.8,
                csv_field(
                    &r.9.as_deref()
                        .unwrap_or("")
                        .split(' ')
                        .filter(|t| !t.is_empty())
                        .map(|t| match t.split_once(':') {
                            Some((m, a)) => format!("{m}:{}", cents(a.parse().unwrap_or(0))),
                            None => t.to_string(),
                        })
                        .collect::<Vec<_>>()
                        .join(" "),
                ),
            ]
            .join(","),
        );
        out.push('\n');
    }
    Ok((
        [
            (CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (
                CONTENT_DISPOSITION,
                format!("attachment; filename=\"sales_{from}_{to}.csv\""),
            ),
        ],
        out,
    ))
}
