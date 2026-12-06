use axum::{
    Json,
    extract::{Path, State},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;

use super::{clean, settings};
use crate::{
    AppState,
    auth::AuthUser,
    error::{ApiResult, AppError, bad},
};

#[derive(Serialize, FromRow)]
pub struct Category {
    id: i64,
    name: String,
    color: String,
    sort: i64,
}

#[derive(Serialize, FromRow)]
pub struct Product {
    pub id: i64,
    pub name: String,
    pub sku: Option<String>,
    pub barcode: Option<String>,
    pub category_id: Option<i64>,
    pub price: i64,
    pub cost: i64,
    pub tax_rate: i64,
    pub track_stock: bool,
    pub stock: f64,
    pub low_stock: f64,
    pub by_weight: bool,
    pub active: bool,
}

pub const PRODUCT_COLS: &str = "id, name, sku, barcode, category_id, price, cost, tax_rate, track_stock, stock, low_stock, by_weight, active";

pub async fn fetch_product(pool: &sqlx::SqlitePool, id: i64) -> Result<Product, AppError> {
    Ok(
        sqlx::query_as(&format!("SELECT {PRODUCT_COLS} FROM products WHERE id = ?"))
            .bind(id)
            .fetch_one(pool)
            .await?,
    )
}

/// Everything the register needs in one request.
pub async fn catalog(State(s): State<AppState>, _u: AuthUser) -> ApiResult<Value> {
    let settings = settings::public(settings::load(&s.db).await?);
    let categories: Vec<Category> =
        sqlx::query_as("SELECT id, name, color, sort FROM categories ORDER BY sort, name")
            .fetch_all(&s.db)
            .await?;
    let products: Vec<Product> = sqlx::query_as(&format!(
        "SELECT {PRODUCT_COLS} FROM products WHERE active = 1 ORDER BY name"
    ))
    .fetch_all(&s.db)
    .await?;
    Ok(Json(
        json!({ "settings": settings, "categories": categories, "products": products }),
    ))
}

pub async fn list(State(s): State<AppState>, _u: AuthUser) -> ApiResult<Vec<Product>> {
    let rows = sqlx::query_as(&format!(
        "SELECT {PRODUCT_COLS} FROM products ORDER BY active DESC, name"
    ))
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
pub struct ProductIn {
    name: String,
    sku: Option<String>,
    barcode: Option<String>,
    category_id: Option<i64>,
    price: i64,
    #[serde(default)]
    cost: i64,
    #[serde(default)]
    tax_rate: i64,
    #[serde(default = "yes")]
    track_stock: bool,
    /// Only used on create; later changes go through inventory adjustments.
    #[serde(default)]
    stock: f64,
    #[serde(default)]
    low_stock: f64,
    #[serde(default)]
    by_weight: bool,
    #[serde(default = "yes")]
    active: bool,
}

impl ProductIn {
    fn validate(&mut self) -> Result<(), AppError> {
        self.name = self.name.trim().to_string();
        if self.name.is_empty() {
            return Err(bad("Product name is required"));
        }
        if self.price < 0 || self.cost < 0 {
            return Err(bad("Price and cost cannot be negative"));
        }
        if !(0..=10_000).contains(&self.tax_rate) {
            return Err(bad("Tax rate must be between 0% and 100%"));
        }
        if !self.stock.is_finite() || !self.low_stock.is_finite() || self.low_stock < 0.0 {
            return Err(bad("Invalid stock values"));
        }
        self.sku = clean(self.sku.take());
        self.barcode = clean(self.barcode.take());
        Ok(())
    }
}

pub async fn create(
    State(s): State<AppState>,
    u: AuthUser,
    Json(mut b): Json<ProductIn>,
) -> ApiResult<Product> {
    u.require_admin()?;
    b.validate()?;
    let mut tx = s.wdb.begin().await?;
    let id = sqlx::query(
        "INSERT INTO products (name, sku, barcode, category_id, price, cost, tax_rate, track_stock,
         stock, low_stock, by_weight, active) VALUES (?,?,?,?,?,?,?,?,?,?,?,?)",
    )
    .bind(&b.name)
    .bind(&b.sku)
    .bind(&b.barcode)
    .bind(b.category_id)
    .bind(b.price)
    .bind(b.cost)
    .bind(b.tax_rate)
    .bind(b.track_stock)
    .bind(b.stock)
    .bind(b.low_stock)
    .bind(b.by_weight)
    .bind(b.active)
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();
    if b.track_stock && b.stock != 0.0 {
        sqlx::query(
            "INSERT INTO stock_movements (product_id, delta, reason, user_id, note)
             VALUES (?, ?, 'initial', ?, 'Opening stock')",
        )
        .bind(id)
        .bind(b.stock)
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(Json(fetch_product(&s.db, id).await?))
}

pub async fn update(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
    Json(mut b): Json<ProductIn>,
) -> ApiResult<Product> {
    u.require_admin()?;
    b.validate()?;
    let n = sqlx::query(
        "UPDATE products SET name=?, sku=?, barcode=?, category_id=?, price=?, cost=?, tax_rate=?,
         track_stock=?, low_stock=?, by_weight=?, active=?, updated_at=CURRENT_TIMESTAMP WHERE id=?",
    )
    .bind(&b.name)
    .bind(&b.sku)
    .bind(&b.barcode)
    .bind(b.category_id)
    .bind(b.price)
    .bind(b.cost)
    .bind(b.tax_rate)
    .bind(b.track_stock)
    .bind(b.low_stock)
    .bind(b.by_weight)
    .bind(b.active)
    .bind(id)
    .execute(&s.wdb)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(fetch_product(&s.db, id).await?))
}

/// Products are archived, never deleted, so old receipts and reports stay intact.
pub async fn archive(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<Product> {
    u.require_admin()?;
    sqlx::query("UPDATE products SET active = 0, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(id)
        .execute(&s.wdb)
        .await?;
    Ok(Json(fetch_product(&s.db, id).await?))
}

// ---------- categories ----------

fn default_color() -> String {
    "#64748b".into()
}

#[derive(Deserialize)]
pub struct CategoryIn {
    name: String,
    #[serde(default = "default_color")]
    color: String,
    #[serde(default)]
    sort: i64,
}

fn check_category(b: &CategoryIn) -> Result<(), AppError> {
    if b.name.trim().is_empty() {
        return Err(bad("Category name is required"));
    }
    let c = b.color.as_bytes();
    if c.len() != 7 || c[0] != b'#' || !c[1..].iter().all(u8::is_ascii_hexdigit) {
        return Err(bad("Colour must look like #1a2b3c"));
    }
    Ok(())
}

pub async fn list_categories(State(s): State<AppState>, _u: AuthUser) -> ApiResult<Vec<Category>> {
    let rows = sqlx::query_as("SELECT id, name, color, sort FROM categories ORDER BY sort, name")
        .fetch_all(&s.db)
        .await?;
    Ok(Json(rows))
}

pub async fn create_category(
    State(s): State<AppState>,
    u: AuthUser,
    Json(b): Json<CategoryIn>,
) -> ApiResult<Category> {
    u.require_admin()?;
    check_category(&b)?;
    let id = sqlx::query("INSERT INTO categories (name, color, sort) VALUES (?, ?, ?)")
        .bind(b.name.trim())
        .bind(&b.color)
        .bind(b.sort)
        .execute(&s.wdb)
        .await?
        .last_insert_rowid();
    let row = sqlx::query_as("SELECT id, name, color, sort FROM categories WHERE id = ?")
        .bind(id)
        .fetch_one(&s.db)
        .await?;
    Ok(Json(row))
}

pub async fn update_category(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
    Json(b): Json<CategoryIn>,
) -> ApiResult<Category> {
    u.require_admin()?;
    check_category(&b)?;
    sqlx::query("UPDATE categories SET name = ?, color = ?, sort = ? WHERE id = ?")
        .bind(b.name.trim())
        .bind(&b.color)
        .bind(b.sort)
        .bind(id)
        .execute(&s.wdb)
        .await?;
    let row = sqlx::query_as("SELECT id, name, color, sort FROM categories WHERE id = ?")
        .bind(id)
        .fetch_one(&s.db)
        .await?;
    Ok(Json(row))
}

pub async fn delete_category(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<Value> {
    u.require_admin()?;
    sqlx::query("DELETE FROM categories WHERE id = ?")
        .bind(id)
        .execute(&s.wdb)
        .await?;
    Ok(Json(json!({ "ok": true })))
}
