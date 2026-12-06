mod devices;
mod held;
mod inventory;
mod products;
mod reports;
mod sales;
pub mod settings;
mod shifts;
mod terminal;
mod users;

use axum::{
    Router,
    routing::{get, post, put},
};

use crate::{AppState, auth, web};

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/login", post(auth::login))
        .route("/api/logout", post(auth::logout))
        .route("/api/me", get(auth::me))
        .route("/api/users/public", get(users::public_list))
        .route("/api/users", get(users::list).post(users::create))
        .route("/api/users/{id}", put(users::update))
        .route("/api/settings", get(settings::get).put(settings::update))
        .route("/api/catalog", get(products::catalog))
        .route(
            "/api/categories",
            get(products::list_categories).post(products::create_category),
        )
        .route(
            "/api/categories/{id}",
            put(products::update_category).delete(products::delete_category),
        )
        .route("/api/products", get(products::list).post(products::create))
        .route(
            "/api/products/{id}",
            put(products::update).delete(products::archive),
        )
        .route("/api/inventory/{id}/adjust", post(inventory::adjust))
        .route("/api/inventory/movements", get(inventory::movements))
        .route("/api/quote", post(sales::quote))
        .route("/api/sales", get(sales::list).post(sales::checkout))
        .route("/api/sales/{id}", get(sales::detail))
        .route("/api/sales/{id}/refund", post(sales::refund))
        .route("/api/sales/{id}/print", post(sales::print))
        .route("/api/devices", get(devices::list).post(devices::create))
        .route(
            "/api/devices/{id}",
            put(devices::update).delete(devices::remove),
        )
        .route("/api/devices/{id}/test-print", post(devices::test_print))
        .route("/api/devices/{id}/open-drawer", post(devices::open_drawer))
        .route("/api/terminal/payments", post(terminal::start))
        .route("/api/terminal/payments/{id}", get(terminal::get))
        .route("/api/terminal/payments/{id}/cancel", post(terminal::cancel))
        .route("/api/held", get(held::list).post(held::create))
        .route("/api/held/{id}", axum::routing::delete(held::remove))
        .route("/api/shifts", get(shifts::list))
        .route("/api/shifts/current", get(shifts::current))
        .route("/api/shifts/open", post(shifts::open))
        .route("/api/shifts/close", post(shifts::close))
        .route("/api/reports/summary", get(reports::summary))
        .route("/api/reports/sales.csv", get(reports::sales_csv))
        .merge(web::routes())
        .with_state(state)
}

async fn health() -> axum::Json<serde_json::Value> {
    axum::Json(
        serde_json::json!({ "product": crate::PRODUCT, "version": env!("CARGO_PKG_VERSION") }),
    )
}

/// Trim, and turn empty strings into NULL (so UNIQUE columns accept many blanks).
pub fn clean(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// Validate a YYYY-MM-DD date string.
pub fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}
