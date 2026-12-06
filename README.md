# RunicDevs Open POS

[Download](https://github.com/Owl0223/open-pos/releases/latest) · [Report a bug](https://github.com/Owl0223/open-pos/issues) · [Contribute](#contributing)

A fast, self-hosted point-of-sale system for cafés, shops and small supermarkets.

It's a single Rust binary with the web UI built in, and SQLite for storage. There's no cloud account and no subscription, and you don't need to set up a database server. Run it on any computer in the shop, then open it in a browser on the counter PC, a tablet or a second till.

## Features

**Selling**
- Product grid with category filters and instant search
- Barcode scanning: USB/Bluetooth scanners work anywhere on the register screen
- Items sold by weight (price per kg)
- Line discounts and order discounts (percent or fixed amount)
- Tax-exclusive (US style) or tax-inclusive (VAT/GST style) pricing, with a rate per product
- Cash with quick-tender buttons and change calculation; card, mobile, or split payments
- Card terminal integration: send the amount to the reader, poll for approval, refunds go back to the card (Stripe Terminal, plus a built-in simulator)
- Thermal receipt printing over ESC/POS, and cash drawer kick on cash sales, cash refunds and logged "no sale" opens
- Any currency: correct decimals for every ISO code (¥ has none, KWD has three), with optional locale formatting such as Indian lakh grouping
- Park an order and resume it later from any till
- Receipt reprints from sales history, to the thermal printer or through the browser
- Keyboard shortcuts: `F2` search, `F9` or `Ctrl/⌘+Enter` charge, `Esc` close

**Back office**
- Inventory: stock is deducted on each sale, with receive, waste and stock-count adjustments, low-stock alerts and a full movement history
- Refunds: partial or full, with optional restocking
- Shifts: open with a cash float, close with a counted total, and see the drawer over/short
- Reports: net sales, gross profit, tax, discounts, refunds, sales by hour/day, payment methods, categories, top products, staff, and CSV export
- Staff: PIN sign-in, admin and cashier roles
- Light and dark themes, responsive down to phone size

## Install

**[Download the latest release](https://github.com/Owl0223/open-pos/releases/latest)**. Direct links for v0.2.0:

| System | Download | What it sets up |
|---|---|---|
| **macOS** 13+ (Apple silicon and Intel) | [RunicDevs-Open-POS-0.2.0-macos-universal.dmg](https://github.com/Owl0223/open-pos/releases/download/v0.2.0/RunicDevs-Open-POS-0.2.0-macos-universal.dmg) | Drag **RunicDevs Open POS** to Applications. Opening it starts the server and opens the register; quitting it stops the server. App menu → *Start at Login* keeps it running on a till Mac. |
| **Windows** 10/11 x64 | [RunicDevs-Open-POS-0.2.0-windows-x64-setup.exe](https://github.com/Owl0223/open-pos/releases/download/v0.2.0/RunicDevs-Open-POS-0.2.0-windows-x64-setup.exe) | Start-menu and desktop shortcuts, optional start-with-Windows, and a firewall rule so other tills can connect. |
| **Debian / Ubuntu** (x64) | [runicdevs-open-pos_0.2.0_amd64.deb](https://github.com/Owl0223/open-pos/releases/download/v0.2.0/runicdevs-open-pos_0.2.0_amd64.deb) | A hardened systemd service on port 80 under its own `openpos` user, plus a desktop launcher. |
| **Raspberry Pi OS / ARM Linux** | [runicdevs-open-pos_0.2.0_arm64.deb](https://github.com/Owl0223/open-pos/releases/download/v0.2.0/runicdevs-open-pos_0.2.0_arm64.deb) | Same as above, for 64-bit ARM. |

Just the binary, no installer: [macOS](https://github.com/Owl0223/open-pos/releases/download/v0.2.0/open-pos-0.2.0-macos-universal.tar.gz) · [Windows](https://github.com/Owl0223/open-pos/releases/download/v0.2.0/open-pos-0.2.0-windows-x64.zip) · [Linux x64](https://github.com/Owl0223/open-pos/releases/download/v0.2.0/open-pos-0.2.0-x86_64-linux.tar.gz) · [Linux ARM](https://github.com/Owl0223/open-pos/releases/download/v0.2.0/open-pos-0.2.0-aarch64-linux.tar.gz) · [SHA-256 checksums](https://github.com/Owl0223/open-pos/releases/download/v0.2.0/SHA256SUMS.txt)

Data lives in `~/Library/Application Support/RunicDevs Open POS` (macOS), `C:\ProgramData\RunicDevs Open POS` (Windows) or `/var/lib/open-pos` (Linux).

After installing, the register opens at **http://localhost**. Other devices use the network address printed in the log.

**Install as an app on tablets and tills:** the web UI is a Progressive Web App. In Chrome or Edge, use the **Install** button in the sidebar (or the address bar); on iPad, use Share → Add to Home Screen. Browsers only offer installation over HTTPS or on `localhost`, so on other devices put the server behind HTTPS (for example Caddy or a Tailscale certificate) to get the full install prompt.

**Uninstall.** Uninstalling removes everything the installer put on the system. Your sales data is only deleted if you choose to:

| System | How | Data |
|---|---|---|
| macOS | Quit the app and drag it to the Bin. No password. | Your data stays in `~/Library/Application Support/RunicDevs Open POS` (and the log in `~/Library/Logs`), like any Mac app. Delete that folder too to remove everything. |
| Windows | Settings → Apps → RunicDevs Open POS → Uninstall | Asks whether to delete `C:\ProgramData\RunicDevs Open POS`. Silent uninstalls keep it. |
| Linux | `sudo apt remove runicdevs-open-pos` keeps data. `sudo apt purge runicdevs-open-pos` deletes the data and the `openpos` user. | |

Upgrades install over the top: the running server is stopped, replaced and restarted, and data is kept.

## Quick start (from source)

You need [Rust](https://rustup.rs) 1.85 or newer.

```bash
cargo run --release
```

Then open <http://localhost>. It listens on port 80 so tills only need the computer's address. If port 80 is taken, or needs admin rights (Linux), it falls back to 7700 and prints the address it chose. The first run creates `open-pos.db` with a demo café:

| User  | PIN  | Role    |
|-------|------|---------|
| Admin | 1234 | admin   |
| Sam   | 1111 | cashier |

**Change the admin PIN** under Settings → Staff before real use. To start with an empty catalogue, use `--no-demo`.

```
open-pos [OPTIONS]
    --host <ADDR>   Address to listen on       [default: 0.0.0.0]
    --port <PORT>   Port to listen on          [default: 80, falls back to 7700]
    --db <PATH>     SQLite database file       [default: open-pos.db]
    --no-demo       Start with an empty store (only the admin account)
    --open          Open the register in the default browser once running
    -V, --version   Print the version
```

The release binary at `target/release/open-pos` is self-contained. Copy it to the shop computer and run it.

### Multiple tills

Run one server. Every other till, tablet or phone on the same network opens the **network** address printed at startup (for example `http://192.168.1.20`). All terminals share the same catalogue, stock and sales in real time. Each cashier opens their own shift.

### Hardware

Each screen that acts as a till picks a **till profile** (Settings → Hardware → "This browser is"). A profile sets:

| | |
|---|---|
| **Receipt printer** | Any ESC/POS thermal printer (Epson TM series, Star in ESC/POS mode, Xprinter, Rongta…). The address is `tcp://192.168.1.50:9100` for network printers, `file:///dev/usb/lp0` for USB/serial on Linux, or `cups://QueueName` for a CUPS queue on macOS/Linux. |
| **Cash drawer** | Plugs into the printer's RJ11 drawer port. Opens on cash sales and cash refunds, or from the register's drawer button. Every open is logged, and "no sale" opens show on the shift report. |
| **Card terminal** | `simulator` approves after a few seconds and declines amounts ending in .13, so you can demo it without hardware. `stripe` uses [Stripe Terminal's server-driven integration](https://docs.stripe.com/terminal/payments/setup-integration?terminal-sdk-platform=server-driven) (WisePOS E, Reader S700). Add your secret key under Settings → Payments and the reader ID to the profile. A test key plus a simulated reader exercises the real API end to end. |

**Card payment flow:** the till asks the server to start a payment. The server creates a PaymentIntent and hands it to the reader, and the till polls while the customer taps. Checkout only accepts a terminal payment that is approved, has a matching amount and isn't already linked to another sale. If saving the sale fails after the card was charged, the cashier can void the charge from the same screen. Card refunds on terminal payments go back through the provider before they're recorded.

### Backups

All your data is in the single `.db` file. The server folds its write-ahead log into that file on shutdown, so a copy of a stopped server's database is a complete backup. On a running server, use `sqlite3 open-pos.db ".backup backup.db"`.

## Architecture

```
src/
  main.rs        CLI, SQLite pools, HTTP server
  db.rs          schema migrations + first-run seed
  pricing.rs     cart maths (discount allocation, tax) + unit tests
  money.rs       currency minor units and ASCII formatting
  escpos.rs      ESC/POS receipt builder and drawer pulse
  hardware.rs    printer transports: TCP, device file, CUPS
  terminal.rs    card terminal providers: simulator, Stripe Terminal
  auth.rs        PIN hashing (argon2), sessions, auth extractor
  api/           JSON endpoints: products, sales, refunds, inventory, shifts,
                 held orders, reports, users, settings, devices, terminal
web/             index.html, app.js, app.css (embedded at compile time)
```

- **Money** is stored as integer minor units (cents, paise, fils) and tax rates as basis points, so there's no floating-point drift. The number of decimals comes from the currency.
- **The server is the source of truth for totals.** The UI asks `/api/quote` instead of duplicating the pricing logic, and checkout reprices inside the same transaction that writes the sale and deducts stock.
- **SQLite runs in WAL mode** with a single-connection write pool, so concurrent checkouts are serialised instead of failing with `SQLITE_BUSY`, while reads run in parallel.
- **External calls never run inside the write transaction.** Card refunds hit the provider first and are recorded afterwards, so a slow network can't block the other tills' checkouts.
- **Secrets stay on the server.** The Stripe key is only ever returned masked (`••••1234`), and sending the mask back means "unchanged".
- **Products are archived, not deleted**, and sale lines keep a snapshot of name, price, cost and tax, so old receipts and reports never change.

Stack: [axum](https://github.com/tokio-rs/axum), [sqlx](https://github.com/launchbadge/sqlx), [tokio](https://tokio.rs), [argon2](https://crates.io/crates/argon2). The frontend is vanilla JS with no build step.

### Building the installers

| Target | Command | Runs on |
|---|---|---|
| macOS `.dmg` (universal app) | `packaging/macos/build.sh` | macOS 13+ with Xcode command line tools and both `aarch64`/`x86_64` Rust targets. Set `MACOS_SIGN_IDENTITY` to sign. |
| Linux `.deb` | `packaging/linux/build-deb.sh` | Debian/Ubuntu. From macOS/Windows, use `packaging/linux/docker-build.sh [amd64\|arm64]`. |
| Windows setup `.exe` | `iscc /DAppVersion=<v> packaging\windows\installer.iss` | Windows with [Inno Setup 6](https://jrsoftware.org/isinfo.php) |

Pushing a tag such as `v0.2.0` runs `.github/workflows/release.yml`. It runs fmt, clippy and the tests, builds all of the above on GitHub's macOS, Linux (x64 and ARM) and Windows runners, and publishes them with SHA-256 checksums as a GitHub release.

### Developing

```bash
cargo test                                   # pricing unit tests
OPEN_POS_WEB_DIR=web cargo run -- --db data/dev.db   # UI served from disk: edit, then refresh
```

The data layer uses sqlx, so moving to PostgreSQL for multi-store setups mostly means swapping the pool type and adjusting a few SQLite-specific functions (`date(..., 'localtime')`, `printf`).

## Roadmap ideas

- Product variants and modifiers (sizes, milk options)
- Customers and loyalty points
- Purchase orders and suppliers
- Offline mode for tills (service worker + sync)
- Multi-store with PostgreSQL
- More terminal providers behind the same interface (Adyen, SumUp, Razorpay/Pine Labs for India)

## Contributing

Contributions are welcome, whether code, bug reports, translations, or testing with real hardware.

1. Look at the [open issues](https://github.com/Owl0223/open-pos/issues), or open one to discuss what you'd like to change.
2. Fork the repo and create a branch.
3. Run `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` before opening a pull request.
4. For UI changes, `OPEN_POS_WEB_DIR=web cargo run -- --db data/dev.db` serves the frontend from disk, so you can edit and refresh.

Areas where help is especially useful:
- Testing with real receipt printers, cash drawers and card terminals
- More card terminal providers (Adyen, SumUp, Razorpay, Pine Labs)
- Product variants and modifiers (sizes, milk options)
- Customers and loyalty
- Translations

## License

MIT. See [LICENSE](LICENSE).
