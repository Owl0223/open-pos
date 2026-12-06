//! Till hardware profiles. Each browser that acts as a till picks one: it says
//! which receipt printer (and so which cash drawer) and which card terminal
//! that till uses.

use axum::{
    Json,
    extract::{Path, State},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, SqlitePool};

use super::{clean, settings::Settings, shifts};
use crate::{
    AppState,
    auth::AuthUser,
    error::{ApiResult, AppError, bad},
    escpos, hardware,
};

#[derive(Serialize, FromRow, Clone)]
pub struct Device {
    pub id: i64,
    pub name: String,
    pub printer_uri: Option<String>,
    pub paper_width: i64,
    pub auto_print: bool,
    pub drawer_on_cash: bool,
    pub terminal_provider: String,
    pub terminal_reader: Option<String>,
    pub terminal_simulated: bool,
}

const COLS: &str =
    "id, name, printer_uri, paper_width, auto_print, drawer_on_cash, terminal_provider,
    terminal_reader, terminal_simulated";

pub async fn fetch(pool: &SqlitePool, id: i64) -> Result<Device, AppError> {
    Ok(
        sqlx::query_as(&format!("SELECT {COLS} FROM devices WHERE id = ?"))
            .bind(id)
            .fetch_one(pool)
            .await?,
    )
}

pub async fn list(State(s): State<AppState>, _u: AuthUser) -> ApiResult<Vec<Device>> {
    Ok(Json(
        sqlx::query_as(&format!("SELECT {COLS} FROM devices ORDER BY name"))
            .fetch_all(&s.db)
            .await?,
    ))
}

#[derive(Deserialize)]
pub struct DeviceIn {
    name: String,
    printer_uri: Option<String>,
    #[serde(default = "w48")]
    paper_width: i64,
    #[serde(default)]
    auto_print: bool,
    #[serde(default = "yes")]
    drawer_on_cash: bool,
    #[serde(default = "none")]
    terminal_provider: String,
    terminal_reader: Option<String>,
    #[serde(default)]
    terminal_simulated: bool,
}

fn w48() -> i64 {
    48
}
fn yes() -> bool {
    true
}
fn none() -> String {
    "none".into()
}

impl DeviceIn {
    fn validate(&mut self) -> Result<(), AppError> {
        self.name = self.name.trim().to_string();
        if self.name.is_empty() {
            return Err(bad("Give the till a name"));
        }
        self.printer_uri = clean(self.printer_uri.take());
        if !hardware::valid_uri(self.printer_uri.as_deref().unwrap_or("")) {
            return Err(bad(
                "Printer address must start with tcp://, file:// or cups://",
            ));
        }
        if !(24..=64).contains(&self.paper_width) {
            return Err(bad("Characters per line must be between 24 and 64"));
        }
        if !["none", "simulator", "stripe"].contains(&self.terminal_provider.as_str()) {
            return Err(bad("Unknown card terminal provider"));
        }
        self.terminal_reader = clean(self.terminal_reader.take());
        Ok(())
    }
}

pub async fn create(
    State(s): State<AppState>,
    u: AuthUser,
    Json(mut b): Json<DeviceIn>,
) -> ApiResult<Device> {
    u.require_admin()?;
    b.validate()?;
    let id = sqlx::query(
        "INSERT INTO devices (name, printer_uri, paper_width, auto_print, drawer_on_cash, terminal_provider,
         terminal_reader, terminal_simulated) VALUES (?,?,?,?,?,?,?,?)",
    )
    .bind(&b.name)
    .bind(&b.printer_uri)
    .bind(b.paper_width)
    .bind(b.auto_print)
    .bind(b.drawer_on_cash)
    .bind(&b.terminal_provider)
    .bind(&b.terminal_reader)
    .bind(b.terminal_simulated)
    .execute(&s.wdb)
    .await?
    .last_insert_rowid();
    Ok(Json(fetch(&s.db, id).await?))
}

pub async fn update(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
    Json(mut b): Json<DeviceIn>,
) -> ApiResult<Device> {
    u.require_admin()?;
    b.validate()?;
    let n = sqlx::query(
        "UPDATE devices SET name=?, printer_uri=?, paper_width=?, auto_print=?, drawer_on_cash=?,
         terminal_provider=?, terminal_reader=?, terminal_simulated=? WHERE id=?",
    )
    .bind(&b.name)
    .bind(&b.printer_uri)
    .bind(b.paper_width)
    .bind(b.auto_print)
    .bind(b.drawer_on_cash)
    .bind(&b.terminal_provider)
    .bind(&b.terminal_reader)
    .bind(b.terminal_simulated)
    .bind(id)
    .execute(&s.wdb)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(fetch(&s.db, id).await?))
}

pub async fn remove(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<Value> {
    u.require_admin()?;
    sqlx::query("DELETE FROM devices WHERE id = ?")
        .bind(id)
        .execute(&s.wdb)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

fn printer(d: &Device) -> Result<&str, AppError> {
    d.printer_uri
        .as_deref()
        .filter(|p| !p.is_empty())
        .ok_or_else(|| bad(format!("{} has no printer configured", d.name)))
}

pub async fn test_print(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<Value> {
    u.require_admin()?;
    let d = fetch(&s.db, id).await?;
    hardware::send(
        printer(&d)?,
        &escpos::test_page(d.paper_width as usize, &d.name),
    )
    .await
    .map_err(bad)?;
    Ok(Json(json!({ "ok": true })))
}

/// Record every drawer opening. "No sale" opens are a classic loss vector, so
/// they're counted per shift.
pub async fn log_drawer(
    s: &AppState,
    device_id: i64,
    user_id: i64,
    reason: &str,
    ref_id: Option<i64>,
) {
    let Ok(mut conn) = s.wdb.acquire().await else {
        return;
    };
    let shift = shifts::open_shift_id(&mut conn, user_id)
        .await
        .ok()
        .flatten();
    let _ = sqlx::query("INSERT INTO drawer_events (device_id, user_id, shift_id, reason, ref_id) VALUES (?,?,?,?,?)")
        .bind(device_id)
        .bind(user_id)
        .bind(shift)
        .bind(reason)
        .bind(ref_id)
        .execute(&mut *conn)
        .await;
}

pub async fn open_drawer(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<Value> {
    let d = fetch(&s.db, id).await?;
    hardware::send(printer(&d)?, &escpos::drawer_only())
        .await
        .map_err(bad)?;
    log_drawer(&s, d.id, u.id, "no_sale", None).await;
    Ok(Json(json!({ "ok": true })))
}

#[allow(clippy::too_many_arguments)]
/// After a sale or refund: open the drawer for cash and/or print the receipt,
/// according to the till's profile. Never fails the sale; problems are reported
/// back so the cashier can retry.
pub async fn after_transaction(
    s: &AppState,
    device_id: Option<i64>,
    user_id: i64,
    detail: &Value,
    st: &Settings,
    cash: bool,
    allow_print: bool,
    reason: &str,
) -> Value {
    let Some(id) = device_id else {
        return json!({});
    };
    let Ok(d) = fetch(&s.db, id).await else {
        return json!({ "error": "This till's hardware profile no longer exists" });
    };
    let Some(uri) = d.printer_uri.as_deref().filter(|p| !p.is_empty()) else {
        return json!({});
    };
    let kick = cash && d.drawer_on_cash;
    let print = allow_print && d.auto_print;
    if !kick && !print {
        return json!({});
    }
    let bytes = if print {
        escpos::sale_receipt(detail, st, d.paper_width as usize, kick)
    } else {
        escpos::drawer_only()
    };
    match hardware::send(uri, &bytes).await {
        Ok(()) => {
            if kick {
                log_drawer(s, d.id, user_id, reason, detail["sale"]["id"].as_i64()).await;
            }
            json!({ "printed": print, "drawer": kick })
        }
        Err(e) => json!({ "error": e }),
    }
}
