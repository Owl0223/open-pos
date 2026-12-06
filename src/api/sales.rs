use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, SqliteConnection, SqlitePool};

use super::{clean, devices, settings, shifts, valid_date};
use crate::{
    AppState,
    auth::AuthUser,
    error::{ApiResult, AppError, bad},
    escpos, hardware,
    pricing::{self, Discount, LineIn, Totals},
    terminal::Provider,
};

pub const METHODS: &[&str] = &["cash", "card", "mobile", "other"];

// ---------- cart & pricing ----------

#[derive(Deserialize, Clone)]
pub struct DiscountIn {
    /// "percent" (value 10 = 10%) or "amount" (value in minor units)
    kind: String,
    value: f64,
}

fn discount(d: &Option<DiscountIn>) -> Result<Discount, AppError> {
    let Some(d) = d else {
        return Ok(Discount::None);
    };
    if !d.value.is_finite() || d.value < 0.0 {
        return Err(bad("Discount must be a positive number"));
    }
    match d.kind.as_str() {
        "percent" if d.value <= 100.0 => Ok(Discount::Percent((d.value * 100.0).round() as i64)),
        "percent" => Err(bad("A percentage discount cannot exceed 100%")),
        "amount" => Ok(Discount::Amount(d.value.round() as i64)),
        _ => Err(bad("Discount kind must be percent or amount")),
    }
}

#[derive(Deserialize)]
pub struct CartLine {
    product_id: i64,
    qty: f64,
    #[serde(default)]
    discount: Option<DiscountIn>,
}

#[derive(Deserialize)]
pub struct CartIn {
    lines: Vec<CartLine>,
    #[serde(default)]
    order_discount: Option<DiscountIn>,
}

#[derive(FromRow)]
struct PRow {
    id: i64,
    name: String,
    sku: Option<String>,
    price: i64,
    cost: i64,
    tax_rate: i64,
    track_stock: bool,
    stock: f64,
    by_weight: bool,
}

struct Priced {
    rows: Vec<PRow>,
    qtys: Vec<f64>,
    totals: Totals,
}

/// Price a cart against current product data. Used for live quotes and, inside
/// the checkout transaction, for the authoritative totals.
async fn price_cart(
    conn: &mut SqliteConnection,
    cart: &CartIn,
    inclusive: bool,
) -> Result<Priced, AppError> {
    if cart.lines.is_empty() {
        return Err(bad("The cart is empty"));
    }
    if cart.lines.len() > 1000 {
        return Err(bad("Too many lines in one sale"));
    }
    let (mut rows, mut qtys, mut ins) = (vec![], vec![], vec![]);
    for l in &cart.lines {
        if !l.qty.is_finite() || l.qty <= 0.0 || l.qty > 100_000.0 {
            return Err(bad("Invalid quantity"));
        }
        let qty = (l.qty * 1000.0).round() / 1000.0;
        let p: PRow = sqlx::query_as(
            "SELECT id, name, sku, price, cost, tax_rate, track_stock, stock, by_weight
             FROM products WHERE id = ? AND active = 1",
        )
        .bind(l.product_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| bad(format!("Product #{} is no longer available", l.product_id)))?;
        if !p.by_weight && qty.fract() != 0.0 {
            return Err(bad(format!("{} is sold in whole units", p.name)));
        }
        ins.push(LineIn {
            unit_price: p.price,
            qty,
            discount: discount(&l.discount)?,
            tax_rate: p.tax_rate,
        });
        rows.push(p);
        qtys.push(qty);
    }
    let totals = pricing::compute(&ins, discount(&cart.order_discount)?, inclusive);
    Ok(Priced { rows, qtys, totals })
}

pub async fn quote(
    State(s): State<AppState>,
    _u: AuthUser,
    Json(cart): Json<CartIn>,
) -> ApiResult<Totals> {
    let st = settings::load(&s.db).await?;
    let mut conn = s.db.acquire().await?;
    let p = price_cart(&mut conn, &cart, settings::flag(&st, "tax_inclusive")).await?;
    Ok(Json(p.totals))
}

// ---------- checkout ----------

#[derive(Deserialize)]
pub struct PaymentIn {
    method: String,
    amount: i64,
    /// An approved card-terminal payment backing this tender.
    #[serde(default)]
    terminal_payment_id: Option<i64>,
}

#[derive(Deserialize)]
pub struct CheckoutIn {
    #[serde(flatten)]
    cart: CartIn,
    payments: Vec<PaymentIn>,
    #[serde(default)]
    note: Option<String>,
    /// The till's hardware profile, for the cash drawer and receipt printer.
    #[serde(default)]
    device_id: Option<i64>,
}

fn qty_str(q: f64) -> String {
    let s = format!("{q:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub async fn checkout(
    State(s): State<AppState>,
    u: AuthUser,
    Json(b): Json<CheckoutIn>,
) -> ApiResult<Value> {
    let st = settings::load(&s.db).await?;
    let inclusive = settings::flag(&st, "tax_inclusive");
    let allow_negative = settings::flag(&st, "allow_negative_stock");

    let mut tx = s.wdb.begin().await?;
    let shift_id = shifts::open_shift_id(&mut tx, u.id)
        .await?
        .ok_or_else(|| bad("Open a shift before taking payments"))?;
    let p = price_cart(&mut tx, &b.cart, inclusive).await?;
    let total = p.totals.total;

    // Non-cash tenders are applied first and must not exceed the total; cash
    // covers the rest and is the only tender that produces change.
    let mut noncash: Vec<(&str, i64, Option<i64>)> = vec![];
    let mut cash_tendered = 0i64;
    for pay in &b.payments {
        if !METHODS.contains(&pay.method.as_str()) {
            return Err(bad(format!("Unknown payment method: {}", pay.method)));
        }
        if pay.amount < 0 {
            return Err(bad("Payment amounts cannot be negative"));
        }
        if let Some(tp) = pay.terminal_payment_id {
            // The card was charged on a terminal: the amount must match an
            // approved payment that no other sale has claimed.
            let row: Option<(String, i64, Option<i64>)> = sqlx::query_as(
                "SELECT status, amount, sale_id FROM terminal_payments WHERE id = ?",
            )
            .bind(tp)
            .fetch_optional(&mut *tx)
            .await?;
            match row {
                Some((status, amount, None))
                    if status == "approved" && amount == pay.amount && pay.method == "card" => {}
                Some((_, _, Some(_))) => {
                    return Err(bad("That card payment is already linked to another sale"));
                }
                _ => return Err(bad("The card payment was not approved for this amount")),
            }
        }
        if pay.amount == 0 {
            continue;
        }
        if pay.method == "cash" {
            cash_tendered += pay.amount;
        } else {
            noncash.push((pay.method.as_str(), pay.amount, pay.terminal_payment_id));
        }
    }
    let noncash_sum: i64 = noncash.iter().map(|x| x.1).sum();
    if noncash_sum > total {
        return Err(bad("Card and mobile payments are more than the amount due"));
    }
    let cash_needed = total - noncash_sum;
    if cash_tendered < cash_needed {
        return Err(bad(format!(
            "Payment is short by {}",
            settings::money(&st).ascii(cash_needed - cash_tendered)
        )));
    }
    let change = cash_tendered - cash_needed;

    let sale_id = sqlx::query(
        "INSERT INTO sales (user_id, shift_id, subtotal, discount, tax, total, tendered, change_due, note)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(u.id)
    .bind(shift_id)
    .bind(p.totals.subtotal)
    .bind(p.totals.discount)
    .bind(p.totals.tax)
    .bind(total)
    .bind(noncash_sum + cash_tendered)
    .bind(change)
    .bind(clean(b.note))
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();
    sqlx::query("UPDATE sales SET receipt_no = printf('R%06d', id) WHERE id = ?")
        .bind(sale_id)
        .execute(&mut *tx)
        .await?;

    let mut stock_need: HashMap<i64, f64> = HashMap::new();
    for (i, row) in p.rows.iter().enumerate() {
        let line = &p.totals.lines[i];
        sqlx::query(
            "INSERT INTO sale_items (sale_id, product_id, name, sku, qty, unit_price, unit_cost,
             discount, tax_rate, tax, total) VALUES (?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(sale_id)
        .bind(row.id)
        .bind(&row.name)
        .bind(&row.sku)
        .bind(p.qtys[i])
        .bind(row.price)
        .bind(row.cost)
        .bind(line.discount)
        .bind(row.tax_rate)
        .bind(line.tax)
        .bind(line.total)
        .execute(&mut *tx)
        .await?;
        if row.track_stock {
            *stock_need.entry(row.id).or_default() += p.qtys[i];
        }
    }

    for (pid, qty) in &stock_need {
        let row = p.rows.iter().find(|r| r.id == *pid).expect("row exists");
        if !allow_negative && row.stock + 1e-9 < *qty {
            return Err(bad(format!(
                "Not enough stock for {} (only {} left)",
                row.name,
                qty_str(row.stock.max(0.0))
            )));
        }
        sqlx::query(
            "UPDATE products SET stock = stock - ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
        )
        .bind(qty)
        .bind(pid)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO stock_movements (product_id, delta, reason, ref_id, user_id) VALUES (?, ?, 'sale', ?, ?)",
        )
        .bind(pid)
        .bind(-qty)
        .bind(sale_id)
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    }

    let mut applied: Vec<(&str, i64, Option<i64>)> = noncash;
    if cash_needed > 0 {
        applied.push(("cash", cash_needed, None));
    }
    for (method, amount, tp) in applied {
        sqlx::query("INSERT INTO payments (sale_id, method, amount, terminal_payment_id) VALUES (?, ?, ?, ?)")
            .bind(sale_id)
            .bind(method)
            .bind(amount)
            .bind(tp)
            .execute(&mut *tx)
            .await?;
        if let Some(tp) = tp {
            sqlx::query("UPDATE terminal_payments SET sale_id = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(sale_id)
                .bind(tp)
                .execute(&mut *tx)
                .await?;
        }
    }

    tx.commit().await?;
    let mut detail = sale_detail(&s.db, sale_id).await?;
    detail["hardware"] = devices::after_transaction(
        &s,
        b.device_id,
        u.id,
        &detail,
        &st,
        cash_needed > 0,
        true,
        "sale",
    )
    .await;
    Ok(Json(detail))
}

#[derive(Deserialize)]
pub struct PrintIn {
    device_id: i64,
}

/// Print (or reprint) a receipt on a till's thermal printer.
pub async fn print(
    State(s): State<AppState>,
    _u: AuthUser,
    Path(id): Path<i64>,
    Json(b): Json<PrintIn>,
) -> ApiResult<Value> {
    let detail = sale_detail(&s.db, id).await?;
    let st = settings::load(&s.db).await?;
    let d = devices::fetch(&s.db, b.device_id).await?;
    let uri = d
        .printer_uri
        .as_deref()
        .filter(|p| !p.is_empty())
        .ok_or_else(|| bad("This till has no printer"))?;
    hardware::send(
        uri,
        &escpos::sale_receipt(&detail, &st, d.paper_width as usize, false),
    )
    .await
    .map_err(bad)?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- reading sales ----------

#[derive(Serialize, FromRow)]
struct Sale {
    id: i64,
    receipt_no: Option<String>,
    user_id: i64,
    cashier: Option<String>,
    shift_id: Option<i64>,
    subtotal: i64,
    discount: i64,
    tax: i64,
    total: i64,
    tendered: i64,
    change_due: i64,
    refunded: i64,
    status: String,
    note: Option<String>,
    created_at: String,
    created_local: String,
}

#[derive(Serialize, FromRow)]
struct SaleItem {
    id: i64,
    product_id: Option<i64>,
    name: String,
    sku: Option<String>,
    qty: f64,
    unit_price: i64,
    unit_cost: i64,
    discount: i64,
    tax_rate: i64,
    tax: i64,
    total: i64,
    refunded_qty: f64,
}

#[derive(Serialize, FromRow)]
struct Payment {
    method: String,
    amount: i64,
    terminal_payment_id: Option<i64>,
}

#[derive(Serialize, FromRow)]
struct Refund {
    id: i64,
    user_name: Option<String>,
    amount: i64,
    method: String,
    reason: Option<String>,
    restock: bool,
    created_at: String,
}

async fn sale_detail(pool: &SqlitePool, id: i64) -> Result<Value, AppError> {
    let sale: Sale = sqlx::query_as(
        "SELECT s.id, s.receipt_no, s.user_id, u.name AS cashier, s.shift_id, s.subtotal, s.discount,
                s.tax, s.total, s.tendered, s.change_due, s.refunded, s.status, s.note, s.created_at,
                datetime(s.created_at, 'localtime') AS created_local
         FROM sales s LEFT JOIN users u ON u.id = s.user_id WHERE s.id = ?",
    )
    .bind(id)
    .fetch_one(pool)
    .await?;
    let items: Vec<SaleItem> = sqlx::query_as(
        "SELECT id, product_id, name, sku, qty, unit_price, unit_cost, discount, tax_rate, tax, total, refunded_qty
         FROM sale_items WHERE sale_id = ? ORDER BY id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let payments: Vec<Payment> = sqlx::query_as(
        "SELECT method, amount, terminal_payment_id FROM payments WHERE sale_id = ? ORDER BY id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let refunds: Vec<Refund> = sqlx::query_as(
        "SELECT r.id, u.name AS user_name, r.amount, r.method, r.reason, r.restock, r.created_at
         FROM refunds r LEFT JOIN users u ON u.id = r.user_id WHERE r.sale_id = ? ORDER BY r.id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    Ok(json!({ "sale": sale, "items": items, "payments": payments, "refunds": refunds }))
}

pub async fn detail(
    State(s): State<AppState>,
    _u: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<Value> {
    Ok(Json(sale_detail(&s.db, id).await?))
}

#[derive(Deserialize)]
pub struct ListQuery {
    from: Option<String>,
    to: Option<String>,
    q: Option<String>,
    limit: Option<i64>,
}

#[derive(Serialize, FromRow)]
pub struct SaleRow {
    id: i64,
    receipt_no: Option<String>,
    created_at: String,
    cashier: Option<String>,
    total: i64,
    refunded: i64,
    status: String,
    items: f64,
    methods: Option<String>,
}

pub async fn list(
    State(s): State<AppState>,
    _u: AuthUser,
    Query(q): Query<ListQuery>,
) -> ApiResult<Vec<SaleRow>> {
    let from = q.from.filter(|d| valid_date(d));
    let to = q.to.filter(|d| valid_date(d));
    let search = clean(q.q).map(|v| format!("%{v}%"));
    let rows = sqlx::query_as(
        "SELECT s.id, s.receipt_no, s.created_at, u.name AS cashier, s.total, s.refunded, s.status,
                (SELECT COALESCE(SUM(qty), 0.0) FROM sale_items WHERE sale_id = s.id) AS items,
                (SELECT group_concat(DISTINCT method) FROM payments WHERE sale_id = s.id) AS methods
         FROM sales s LEFT JOIN users u ON u.id = s.user_id
         WHERE (?1 IS NULL OR date(s.created_at, 'localtime') >= ?1)
           AND (?2 IS NULL OR date(s.created_at, 'localtime') <= ?2)
           AND (?3 IS NULL OR s.receipt_no LIKE ?3 OR u.name LIKE ?3
                OR EXISTS (SELECT 1 FROM sale_items si WHERE si.sale_id = s.id AND si.name LIKE ?3))
         ORDER BY s.id DESC LIMIT ?4",
    )
    .bind(from)
    .bind(to)
    .bind(search)
    .bind(q.limit.unwrap_or(300).clamp(1, 5000))
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

// ---------- refunds ----------

#[derive(Deserialize)]
pub struct RefundLine {
    sale_item_id: i64,
    qty: f64,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
pub struct RefundIn {
    items: Vec<RefundLine>,
    #[serde(default = "yes")]
    restock: bool,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    device_id: Option<i64>,
}

struct RefundLinePlan {
    item_id: i64,
    product_id: Option<i64>,
    qty: f64,
    amount: i64,
    track: bool,
}

struct RefundPlan {
    lines: Vec<RefundLinePlan>,
    amount: i64,
    total: i64,
    refunded: i64,
}

/// Validate a refund request and work out what each line is worth.
async fn plan_refund(
    conn: &mut SqliteConnection,
    id: i64,
    items: &[RefundLine],
) -> Result<RefundPlan, AppError> {
    let (total, refunded): (i64, i64) =
        sqlx::query_as("SELECT total, refunded FROM sales WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(AppError::NotFound)?;
    let mut lines = vec![];
    for l in items {
        if !l.qty.is_finite() || l.qty < 0.0 {
            return Err(bad("Invalid refund quantity"));
        }
        if l.qty == 0.0 {
            continue;
        }
        let (product_id, qty, item_total, refunded_qty, track): (
            Option<i64>,
            f64,
            i64,
            f64,
            Option<bool>,
        ) = sqlx::query_as(
            "SELECT si.product_id, si.qty, si.total, si.refunded_qty, p.track_stock
                 FROM sale_items si LEFT JOIN products p ON p.id = si.product_id
                 WHERE si.id = ? AND si.sale_id = ?",
        )
        .bind(l.sale_item_id)
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| bad("That item is not on this sale"))?;
        let remaining = qty - refunded_qty;
        if l.qty > remaining + 1e-9 {
            return Err(bad("Cannot refund more than was sold"));
        }
        let already: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(amount), 0) FROM refund_items WHERE sale_item_id = ?",
        )
        .bind(l.sale_item_id)
        .fetch_one(&mut *conn)
        .await?;
        // The final refund of a line takes whatever is left, so rounding never
        // makes the refunded total drift from what was paid.
        let amount = if (remaining - l.qty).abs() < 1e-9 {
            item_total - already
        } else {
            (item_total as f64 * l.qty / qty).round() as i64
        };
        lines.push(RefundLinePlan {
            item_id: l.sale_item_id,
            product_id,
            qty: l.qty,
            amount,
            track: track.unwrap_or(false),
        });
    }
    if lines.is_empty() {
        return Err(bad("Choose at least one item to refund"));
    }
    let amount = lines.iter().map(|l| l.amount).sum();
    Ok(RefundPlan {
        lines,
        amount,
        total,
        refunded,
    })
}

pub async fn refund(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
    Json(b): Json<RefundIn>,
) -> ApiResult<Value> {
    u.require_admin()?;
    let method = b.method.clone().unwrap_or_else(|| "cash".into());
    if !METHODS.contains(&method.as_str()) {
        return Err(bad("Unknown refund method"));
    }
    let st = settings::load(&s.db).await?;

    // 1. Validate on a read connection first.
    let plan = {
        let mut conn = s.db.acquire().await?;
        plan_refund(&mut conn, id, &b.items).await?
    };

    // 2. Card refunds for terminal payments go back to the card through the
    //    provider *before* we record them, and outside the write transaction
    //    so a slow network call never blocks other tills' checkouts.
    let mut terminal_refunds: Vec<(i64, i64)> = vec![];
    if method == "card" {
        let tps: Vec<(i64, String, Option<String>, i64, i64)> = sqlx::query_as(
            "SELECT id, provider, provider_ref, amount, refunded FROM terminal_payments
             WHERE sale_id = ? AND status = 'approved' ORDER BY id",
        )
        .bind(id)
        .fetch_all(&s.db)
        .await?;
        let mut left = plan.amount;
        for (tp_id, provider, provider_ref, amount, refunded) in tps {
            let take = left.min(amount - refunded);
            if take <= 0 {
                continue;
            }
            let p = Provider::for_refund(&provider, &st).map_err(bad)?;
            p.refund(provider_ref.as_deref().unwrap_or(""), take)
                .await
                .map_err(|e| bad(format!("Card refund failed: {e}")))?;
            terminal_refunds.push((tp_id, take));
            left -= take;
            if left == 0 {
                break;
            }
        }
    }

    // 3. Record it.
    let mut tx = s.wdb.begin().await?;
    let plan = plan_refund(&mut tx, id, &b.items).await?;
    let shift_id = shifts::open_shift_id(&mut tx, u.id).await?;
    let refund_id = sqlx::query(
        "INSERT INTO refunds (sale_id, user_id, shift_id, amount, method, reason, restock) VALUES (?,?,?,?,?,?,?)",
    )
    .bind(id)
    .bind(u.id)
    .bind(shift_id)
    .bind(plan.amount)
    .bind(&method)
    .bind(clean(b.reason))
    .bind(b.restock)
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();

    for l in &plan.lines {
        sqlx::query(
            "INSERT INTO refund_items (refund_id, sale_item_id, qty, amount) VALUES (?, ?, ?, ?)",
        )
        .bind(refund_id)
        .bind(l.item_id)
        .bind(l.qty)
        .bind(l.amount)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE sale_items SET refunded_qty = refunded_qty + ? WHERE id = ?")
            .bind(l.qty)
            .bind(l.item_id)
            .execute(&mut *tx)
            .await?;
        if let (true, true, Some(pid)) = (b.restock, l.track, l.product_id) {
            sqlx::query("UPDATE products SET stock = stock + ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(l.qty)
                .bind(pid)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "INSERT INTO stock_movements (product_id, delta, reason, ref_id, user_id) VALUES (?, ?, 'refund', ?, ?)",
            )
            .bind(pid)
            .bind(l.qty)
            .bind(id)
            .bind(u.id)
            .execute(&mut *tx)
            .await?;
        }
    }
    for (tp_id, take) in &terminal_refunds {
        sqlx::query("UPDATE terminal_payments SET refunded = refunded + ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(take)
            .bind(tp_id)
            .execute(&mut *tx)
            .await?;
    }

    let new_refunded = plan.refunded + plan.amount;
    let status = if new_refunded >= plan.total {
        "refunded"
    } else {
        "partial"
    };
    sqlx::query("UPDATE sales SET refunded = ?, status = ? WHERE id = ?")
        .bind(new_refunded)
        .bind(status)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    let mut detail = sale_detail(&s.db, id).await?;
    detail["card_refunded"] = json!(terminal_refunds.iter().map(|t| t.1).sum::<i64>());
    detail["hardware"] = devices::after_transaction(
        &s,
        b.device_id,
        u.id,
        &detail,
        &st,
        method == "cash",
        false,
        "refund",
    )
    .await;
    Ok(Json(detail))
}
