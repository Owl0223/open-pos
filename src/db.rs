use sqlx::SqlitePool;

use crate::auth::hash_pin;

/// Schema migrations, applied in order and tracked with `PRAGMA user_version`.
/// Append new entries; never edit an existing one.
const MIGRATIONS: &[&str] = &[
    r#"
BEGIN;

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE users (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE,
    pin_hash   TEXT NOT NULL,
    role       TEXT NOT NULL CHECK (role IN ('admin', 'cashier')),
    active     INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE sessions (
    token      TEXT PRIMARY KEY,
    user_id    INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE categories (
    id    INTEGER PRIMARY KEY,
    name  TEXT NOT NULL UNIQUE,
    color TEXT NOT NULL DEFAULT '#64748b',
    sort  INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE products (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL,
    sku         TEXT UNIQUE,
    barcode     TEXT UNIQUE,
    category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
    price       INTEGER NOT NULL CHECK (price >= 0),
    cost        INTEGER NOT NULL DEFAULT 0,
    tax_rate    INTEGER NOT NULL DEFAULT 0,
    track_stock INTEGER NOT NULL DEFAULT 1,
    stock       REAL NOT NULL DEFAULT 0,
    low_stock   REAL NOT NULL DEFAULT 0,
    by_weight   INTEGER NOT NULL DEFAULT 0,
    active      INTEGER NOT NULL DEFAULT 1,
    created_at  TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at  TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX idx_products_category ON products(category_id);

CREATE TABLE shifts (
    id            INTEGER PRIMARY KEY,
    user_id       INTEGER NOT NULL REFERENCES users(id),
    opened_at     TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    closed_at     TEXT,
    opening_float INTEGER NOT NULL DEFAULT 0,
    counted_cash  INTEGER,
    expected_cash INTEGER,
    note          TEXT
);
CREATE INDEX idx_shifts_user ON shifts(user_id, closed_at);

CREATE TABLE sales (
    id         INTEGER PRIMARY KEY,
    receipt_no TEXT UNIQUE,
    user_id    INTEGER NOT NULL REFERENCES users(id),
    shift_id   INTEGER REFERENCES shifts(id),
    subtotal   INTEGER NOT NULL,
    discount   INTEGER NOT NULL,
    tax        INTEGER NOT NULL,
    total      INTEGER NOT NULL,
    tendered   INTEGER NOT NULL,
    change_due INTEGER NOT NULL,
    refunded   INTEGER NOT NULL DEFAULT 0,
    status     TEXT NOT NULL DEFAULT 'completed',
    note       TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX idx_sales_created ON sales(created_at);
CREATE INDEX idx_sales_shift ON sales(shift_id);

CREATE TABLE sale_items (
    id           INTEGER PRIMARY KEY,
    sale_id      INTEGER NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
    product_id   INTEGER REFERENCES products(id) ON DELETE SET NULL,
    name         TEXT NOT NULL,
    sku          TEXT,
    qty          REAL NOT NULL,
    unit_price   INTEGER NOT NULL,
    unit_cost    INTEGER NOT NULL DEFAULT 0,
    discount     INTEGER NOT NULL DEFAULT 0,
    tax_rate     INTEGER NOT NULL DEFAULT 0,
    tax          INTEGER NOT NULL DEFAULT 0,
    total        INTEGER NOT NULL,
    refunded_qty REAL NOT NULL DEFAULT 0
);
CREATE INDEX idx_sale_items_sale ON sale_items(sale_id);

CREATE TABLE payments (
    id      INTEGER PRIMARY KEY,
    sale_id INTEGER NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
    method  TEXT NOT NULL,
    amount  INTEGER NOT NULL
);
CREATE INDEX idx_payments_sale ON payments(sale_id);

CREATE TABLE refunds (
    id         INTEGER PRIMARY KEY,
    sale_id    INTEGER NOT NULL REFERENCES sales(id),
    user_id    INTEGER NOT NULL REFERENCES users(id),
    shift_id   INTEGER REFERENCES shifts(id),
    amount     INTEGER NOT NULL,
    method     TEXT NOT NULL,
    reason     TEXT,
    restock    INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX idx_refunds_sale ON refunds(sale_id);

CREATE TABLE refund_items (
    id           INTEGER PRIMARY KEY,
    refund_id    INTEGER NOT NULL REFERENCES refunds(id) ON DELETE CASCADE,
    sale_item_id INTEGER NOT NULL REFERENCES sale_items(id),
    qty          REAL NOT NULL,
    amount       INTEGER NOT NULL
);

CREATE TABLE stock_movements (
    id         INTEGER PRIMARY KEY,
    product_id INTEGER NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    delta      REAL NOT NULL,
    reason     TEXT NOT NULL,
    ref_id     INTEGER,
    user_id    INTEGER REFERENCES users(id),
    note       TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX idx_movements_product ON stock_movements(product_id, id);

CREATE TABLE held_orders (
    id         INTEGER PRIMARY KEY,
    user_id    INTEGER NOT NULL REFERENCES users(id),
    label      TEXT NOT NULL,
    data       TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

COMMIT;
"#,
    // v2: hardware (receipt printers / cash drawers), card terminals, drawer audit log.
    r#"
BEGIN;

CREATE TABLE devices (
    id                 INTEGER PRIMARY KEY,
    name               TEXT NOT NULL UNIQUE,
    printer_uri        TEXT,
    paper_width        INTEGER NOT NULL DEFAULT 48,
    auto_print         INTEGER NOT NULL DEFAULT 0,
    drawer_on_cash     INTEGER NOT NULL DEFAULT 1,
    terminal_provider  TEXT NOT NULL DEFAULT 'none',
    terminal_reader    TEXT,
    terminal_simulated INTEGER NOT NULL DEFAULT 0,
    created_at         TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE terminal_payments (
    id           INTEGER PRIMARY KEY,
    device_id    INTEGER REFERENCES devices(id) ON DELETE SET NULL,
    user_id      INTEGER NOT NULL REFERENCES users(id),
    provider     TEXT NOT NULL,
    amount       INTEGER NOT NULL,
    currency     TEXT NOT NULL,
    status       TEXT NOT NULL DEFAULT 'pending',
    provider_ref TEXT,
    message      TEXT,
    sale_id      INTEGER REFERENCES sales(id),
    refunded     INTEGER NOT NULL DEFAULT 0,
    created_at   TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at   TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX idx_terminal_payments_sale ON terminal_payments(sale_id);

CREATE TABLE drawer_events (
    id         INTEGER PRIMARY KEY,
    device_id  INTEGER REFERENCES devices(id) ON DELETE SET NULL,
    user_id    INTEGER NOT NULL REFERENCES users(id),
    shift_id   INTEGER REFERENCES shifts(id),
    reason     TEXT NOT NULL,
    ref_id     INTEGER,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX idx_drawer_events_shift ON drawer_events(shift_id);

ALTER TABLE payments ADD COLUMN terminal_payment_id INTEGER REFERENCES terminal_payments(id);

COMMIT;
"#,
];

pub async fn migrate(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let version: i64 = sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(pool)
        .await?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        sqlx::raw_sql(sql).execute(pool).await?;
        sqlx::raw_sql(&format!("PRAGMA user_version = {}", i + 1))
            .execute(pool)
            .await?;
        println!("  applied migration {}", i + 1);
    }
    Ok(())
}

/// First run only: create an admin account and (optionally) a demo store.
pub async fn seed(pool: &SqlitePool, demo: bool) -> Result<bool, sqlx::Error> {
    let users: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await?;
    if users > 0 {
        return Ok(false);
    }
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO users (name, pin_hash, role) VALUES ('Admin', ?, 'admin')")
        .bind(hash_pin("1234"))
        .execute(&mut *tx)
        .await?;

    if demo {
        sqlx::query("INSERT INTO users (name, pin_hash, role) VALUES ('Sam', ?, 'cashier')")
            .bind(hash_pin("1111"))
            .execute(&mut *tx)
            .await?;
        for (k, v) in [
            ("store_name", "Corner Café & Market"),
            ("store_address", "12 Harbour Street"),
            ("store_phone", "(555) 010-2030"),
        ] {
            sqlx::query("INSERT INTO settings (key, value) VALUES (?, ?)")
                .bind(k)
                .bind(v)
                .execute(&mut *tx)
                .await?;
        }

        let cats = [
            ("Coffee", "#a16207"),
            ("Tea & Drinks", "#0e7490"),
            ("Bakery", "#c2410c"),
            ("Snacks", "#7c3aed"),
            ("Grocery", "#15803d"),
        ];
        for (i, (name, color)) in cats.iter().enumerate() {
            sqlx::query("INSERT INTO categories (id, name, color, sort) VALUES (?, ?, ?, ?)")
                .bind(i as i64 + 1)
                .bind(name)
                .bind(color)
                .bind(i as i64)
                .execute(&mut *tx)
                .await?;
        }

        // (name, sku, category, price, cost, tax bp, track stock, stock, low, by weight)
        type Seed = (
            &'static str,
            &'static str,
            i64,
            i64,
            i64,
            i64,
            bool,
            f64,
            f64,
            bool,
        );
        #[rustfmt::skip]
        let products: &[Seed] = &[
            ("Espresso",           "COF-ESP", 1, 300, 60,  825, false, 0.0, 0.0, false),
            ("Americano",          "COF-AME", 1, 350, 70,  825, false, 0.0, 0.0, false),
            ("Cappuccino",         "COF-CAP", 1, 450, 95,  825, false, 0.0, 0.0, false),
            ("Latte",              "COF-LAT", 1, 475, 100, 825, false, 0.0, 0.0, false),
            ("Flat White",         "COF-FLW", 1, 450, 95,  825, false, 0.0, 0.0, false),
            ("Mocha",              "COF-MOC", 1, 500, 120, 825, false, 0.0, 0.0, false),
            ("Chai Latte",         "TEA-CHA", 2, 450, 90,  825, false, 0.0, 0.0, false),
            ("Green Tea",          "TEA-GRN", 2, 300, 40,  825, false, 0.0, 0.0, false),
            ("Iced Lemon Tea",     "TEA-ICE", 2, 375, 60,  825, false, 0.0, 0.0, false),
            ("Sparkling Water",    "DRK-SPW", 2, 250, 80,  825, true, 48.0, 12.0, false),
            ("Orange Juice",       "DRK-OJ",  2, 400, 150, 825, true, 24.0, 6.0, false),
            ("Croissant",          "BAK-CRO", 3, 350, 110, 825, true, 30.0, 8.0, false),
            ("Pain au Chocolat",   "BAK-PAC", 3, 395, 130, 825, true, 24.0, 8.0, false),
            ("Blueberry Muffin",   "BAK-MUF", 3, 375, 120, 825, true, 18.0, 6.0, false),
            ("Banana Bread",       "BAK-BAN", 3, 325, 90,  825, true, 12.0, 4.0, false),
            ("Cinnamon Roll",      "BAK-CIN", 3, 425, 140, 825, true, 4.0, 6.0, false),
            ("Potato Chips",       "SNK-CHP", 4, 199, 70,  825, true, 60.0, 15.0, false),
            ("Dark Chocolate Bar", "SNK-CHO", 4, 299, 110, 825, true, 40.0, 10.0, false),
            ("Granola Bar",        "SNK-GRA", 4, 179, 60,  825, true, 3.0, 10.0, false),
            ("Mixed Nuts",         "SNK-NUT", 4, 499, 210, 825, true, 25.0, 6.0, false),
            ("Whole Milk 1L",      "GRO-MLK", 5, 249, 150, 0,   true, 20.0, 6.0, false),
            ("Free-range Eggs 12", "GRO-EGG", 5, 549, 330, 0,   true, 15.0, 5.0, false),
            ("Sourdough Loaf",     "GRO-SDL", 5, 650, 240, 0,   true, 8.0, 3.0, false),
            ("Bananas",            "GRO-BAN", 5, 189, 80,  0,   true, 22.5, 5.0, true),
            ("Coffee Beans 250g",  "GRO-BNS", 5, 1299, 600, 0,  true, 0.0, 4.0, false),
        ];
        for (i, p) in products.iter().enumerate() {
            let barcode = format!("20000000{:05}", i + 1);
            let res = sqlx::query(
                "INSERT INTO products (name, sku, barcode, category_id, price, cost, tax_rate,
                 track_stock, stock, low_stock, by_weight) VALUES (?,?,?,?,?,?,?,?,?,?,?)",
            )
            .bind(p.0)
            .bind(p.1)
            .bind(&barcode)
            .bind(p.2)
            .bind(p.3)
            .bind(p.4)
            .bind(p.5)
            .bind(p.6)
            .bind(p.7)
            .bind(p.8)
            .bind(p.9)
            .execute(&mut *tx)
            .await?;
            if p.6 && p.7 > 0.0 {
                sqlx::query(
                    "INSERT INTO stock_movements (product_id, delta, reason, note) VALUES (?, ?, 'initial', 'Opening stock')",
                )
                .bind(res.last_insert_rowid())
                .bind(p.7)
                .execute(&mut *tx)
                .await?;
            }
        }
    }
    tx.commit().await?;
    Ok(true)
}
