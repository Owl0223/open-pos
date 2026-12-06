use std::collections::HashMap;

use axum::{Json, extract::State};
use sqlx::SqlitePool;

use crate::{
    AppState,
    auth::AuthUser,
    error::{ApiResult, AppError, bad},
    money::{Money, currency_digits},
};

/// Known settings and their defaults.
pub const DEFAULTS: &[(&str, &str)] = &[
    ("store_name", "Open POS"),
    ("store_address", ""),
    ("store_phone", ""),
    ("tax_id", ""),
    ("currency", "USD"),
    // Derived from `currency` on save; sent to clients so they format consistently.
    ("currency_decimals", "2"),
    // BCP 47 tag for number formatting, e.g. en-IN for lakh grouping. Blank = browser default.
    ("locale", ""),
    ("tax_inclusive", "0"),
    ("allow_negative_stock", "1"),
    ("receipt_footer", "Thank you for your visit!"),
    ("stripe_secret_key", ""),
];

/// Never sent to the browser in full.
const SECRETS: &[&str] = &["stripe_secret_key"];

pub type Settings = HashMap<String, String>;

pub async fn load(pool: &SqlitePool) -> Result<Settings, AppError> {
    let mut m: Settings = DEFAULTS
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM settings")
        .fetch_all(pool)
        .await?;
    m.extend(rows);
    let digits = currency_digits(&m["currency"]);
    m.insert("currency_decimals".into(), digits.to_string());
    Ok(m)
}

pub fn flag(s: &Settings, key: &str) -> bool {
    matches!(s.get(key).map(String::as_str), Some("1" | "true"))
}

pub fn money(s: &Settings) -> Money {
    Money::new(s.get("currency").map(String::as_str).unwrap_or("USD"))
}

/// Settings safe to hand to any signed-in user: secrets are reduced to a hint.
pub fn public(mut s: Settings) -> Settings {
    for k in SECRETS {
        if let Some(v) = s.get_mut(*k) {
            let tail: String = v
                .chars()
                .rev()
                .take(4)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            *v = if v.is_empty() {
                String::new()
            } else {
                format!("••••{tail}")
            };
        }
    }
    s
}

pub async fn get(State(s): State<AppState>, _u: AuthUser) -> ApiResult<Settings> {
    Ok(Json(public(load(&s.db).await?)))
}

pub async fn update(
    State(s): State<AppState>,
    u: AuthUser,
    Json(body): Json<Settings>,
) -> ApiResult<Settings> {
    u.require_admin()?;
    if let Some(c) = body.get("currency")
        && (c.len() != 3 || !c.bytes().all(|b| b.is_ascii_alphabetic()))
    {
        return Err(bad(
            "Currency must be a 3-letter ISO code such as USD, EUR or INR",
        ));
    }
    if let Some(l) = body.get("locale")
        && (l.len() > 35 || !l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    {
        return Err(bad("Locale must look like en-US or en-IN"));
    }
    let mut tx = s.wdb.begin().await?;
    for (k, v) in body {
        if k == "currency_decimals" || !DEFAULTS.iter().any(|(d, _)| *d == k) {
            continue;
        }
        // The browser only ever sees the masked secret; sending it back means "unchanged".
        if SECRETS.contains(&k.as_str()) && v.starts_with("••••") {
            continue;
        }
        let v = if k == "currency" {
            v.to_uppercase()
        } else {
            v.trim().to_string()
        };
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES (?, ?)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        )
        .bind(k)
        .bind(v)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(Json(public(load(&s.db).await?)))
}
