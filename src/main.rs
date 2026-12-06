mod api;
mod auth;
mod db;
mod error;
mod escpos;
mod hardware;
mod money;
mod pricing;
mod terminal;
mod web;

use std::{net::SocketAddr, time::Duration};

use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

#[derive(Clone)]
pub struct AppState {
    /// Read pool (many connections, WAL lets them run alongside the writer).
    pub db: SqlitePool,
    /// Write pool with a single connection: SQLite allows one writer at a time,
    /// so serialising here avoids SQLITE_BUSY under concurrent checkouts.
    pub wdb: SqlitePool,
}

pub const PRODUCT: &str = "RunicDevs Open POS";

struct Args {
    host: String,
    port: u16,
    /// Whether --port was given; if not, we may fall back from 80.
    port_explicit: bool,
    db: String,
    demo: bool,
    open: bool,
    browse: bool,
}

const HELP: &str = "RunicDevs Open POS — a fast, self-hosted point of sale

USAGE:
    open-pos [OPTIONS]

OPTIONS:
    --host <ADDR>   Address to listen on       [default: 0.0.0.0]
    --port <PORT>   Port to listen on          [default: 80, falls back to 7700]
    --db <PATH>     SQLite database file       [default: open-pos.db]
    --no-demo       Start with an empty store (only the admin account)
    --open          Open the register in the default browser once running
    --browse        Only open the register of a server that is already running
                    (used by the desktop launchers); exits 1 if none is found
    -V, --version   Print the version
    -h, --help      Show this help";

/// Plain http on port 80 means tills just type the computer's address.
const DEFAULT_PORT: u16 = 80;
const FALLBACK_PORT: u16 = 7700;

fn parse_args() -> Args {
    let mut a = Args {
        host: "0.0.0.0".into(),
        port: DEFAULT_PORT,
        port_explicit: false,
        db: "open-pos.db".into(),
        demo: true,
        open: false,
        browse: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut val = |name: &str| {
            it.next().unwrap_or_else(|| {
                eprintln!("{name} needs a value");
                std::process::exit(2)
            })
        };
        match arg.as_str() {
            "--host" => a.host = val("--host"),
            "--port" => {
                a.port = val("--port").parse().unwrap_or_else(|_| {
                    eprintln!("--port must be a number");
                    std::process::exit(2)
                });
                a.port_explicit = true;
            }
            "--open" => a.open = true,
            "--browse" => a.browse = true,
            "-V" | "--version" => {
                println!("{PRODUCT} {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0)
            }
            "--db" => a.db = val("--db"),
            "--no-demo" => a.demo = false,
            "-h" | "--help" => {
                println!("{HELP}");
                std::process::exit(0)
            }
            other => {
                eprintln!("unknown option: {other}\n\n{HELP}");
                std::process::exit(2)
            }
        }
    }
    a
}

fn url(host: &str, port: u16) -> String {
    if port == 80 {
        format!("http://{host}")
    } else {
        format!("http://{host}:{port}")
    }
}

/// Is a RunicDevs Open POS server already answering on this port?
async fn already_running(port: u16) -> bool {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let probe = async {
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .ok()?;
        s.write_all(b"GET /api/health HTTP/1.0\r\nHost: localhost\r\n\r\n")
            .await
            .ok()?;
        let mut buf = Vec::new();
        s.read_to_end(&mut buf).await.ok()?;
        Some(String::from_utf8_lossy(&buf).contains(PRODUCT))
    };
    tokio::time::timeout(Duration::from_secs(2), probe)
        .await
        .ok()
        .flatten()
        .unwrap_or(false)
}

/// The port an existing server answers on: the chosen one, or (by default)
/// port 80 or its 7700 fallback.
async fn find_running(args: &Args) -> Option<u16> {
    let ports: &[u16] = if args.port_explicit {
        &[args.port][..]
    } else {
        &[DEFAULT_PORT, FALLBACK_PORT][..]
    };
    for &p in ports {
        if already_running(p).await {
            return Some(p);
        }
    }
    None
}

/// Bind the requested port. Port 80 needs admin rights on Linux and may be
/// taken by another web server, so unless the port was chosen explicitly we
/// fall back to 7700 instead of refusing to start.
async fn bind(args: &Args) -> Result<(tokio::net::TcpListener, u16), Box<dyn std::error::Error>> {
    let addr: SocketAddr = format!("{}:{}", args.host, args.port).parse()?;
    match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => Ok((l, args.port)),
        Err(e) if !args.port_explicit => {
            let why = match e.kind() {
                std::io::ErrorKind::PermissionDenied => {
                    "needs admin rights on this system".to_string()
                }
                std::io::ErrorKind::AddrInUse => "is already in use".to_string(),
                _ => e.to_string(),
            };
            println!("  port {} {why}; using {FALLBACK_PORT} instead", args.port);
            let addr: SocketAddr = format!("{}:{FALLBACK_PORT}", args.host).parse()?;
            Ok((tokio::net::TcpListener::bind(addr).await?, FALLBACK_PORT))
        }
        Err(e) => Err(format!("cannot listen on {addr}: {e}").into()),
    }
}

fn open_browser(url: &str) {
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let r = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    if let Err(e) = r {
        println!("  could not open a browser ({e}); visit {url}");
    }
}

/// Best-effort LAN address so other tills / tablets know where to connect.
/// UDP connect sends no packets; it just picks the outbound interface.
fn lan_ip() -> Option<std::net::IpAddr> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("10.255.255.255:1").ok()?;
    sock.local_addr().ok().map(|a| a.ip())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = parse_args();

    // Desktop launchers: open whichever server is running, waiting briefly in
    // case it is still starting (e.g. right after install or boot).
    if args.browse {
        for _ in 0..20 {
            if let Some(p) = find_running(&args).await {
                open_browser(&url("localhost", p));
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        eprintln!("  {PRODUCT} is not running");
        std::process::exit(1);
    }

    // Launching from a shortcut while the server already runs (e.g. it starts
    // with the computer) must not start a second server on the same database.
    if let Some(p) = find_running(&args).await {
        println!("  {PRODUCT} is already running at {}", url("localhost", p));
        if args.open {
            open_browser(&url("localhost", p));
        }
        return Ok(());
    }

    if let Some(dir) = std::path::Path::new(&args.db).parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir)?;
    }

    let opts = SqliteConnectOptions::new()
        .filename(&args.db)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(10));

    let wdb = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts.clone())
        .await?;
    db::migrate(&wdb).await?;
    if db::seed(&wdb, args.demo).await? {
        println!("  new database created at {}", args.db);
        println!("  sign in as Admin with PIN 1234 (change it in Settings → Staff)");
        if args.demo {
            println!("  demo cashier: Sam, PIN 1111");
        }
    }
    let db = SqlitePoolOptions::new()
        .max_connections(8)
        .connect_with(opts)
        .await?;

    let app = api::router(AppState {
        db: db.clone(),
        wdb: wdb.clone(),
    });

    let (listener, port) = bind(&args).await?;
    println!("\n  {PRODUCT} {} is running", env!("CARGO_PKG_VERSION"));
    println!("  local:   {}", url("localhost", port));
    if args.host == "0.0.0.0"
        && let Some(ip) = lan_ip()
    {
        println!(
            "  network: {}   ← open this on other tills and tablets",
            url(&ip.to_string(), port)
        );
    }
    println!();
    if args.open {
        open_browser(&url("localhost", port));
    }

    let pools_for_exit = (db.clone(), wdb.clone());
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            #[cfg(unix)]
            {
                let mut term =
                    tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                        .expect("install SIGTERM handler");
                tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = term.recv() => {} }
            }
            #[cfg(not(unix))]
            let _ = tokio::signal::ctrl_c().await;
            println!("\n  shutting down…");
            // Open browser tabs hold keep-alive connections that graceful
            // shutdown would wait on forever; give in-flight requests 3s.
            let (db, wdb) = pools_for_exit.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(3)).await;
                close_db(&db, &wdb).await;
                std::process::exit(0);
            });
        })
        .await?;

    close_db(&db, &wdb).await;
    Ok(())
}

/// Fold the write-ahead log back into the database and close every
/// connection, so SQLite removes its -wal/-shm files and the .db on its own is
/// a complete backup.
async fn close_db(db: &SqlitePool, wdb: &SqlitePool) {
    let close = async {
        let _ = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
            .execute(wdb)
            .await;
        db.close().await;
        wdb.close().await;
    };
    let _ = tokio::time::timeout(Duration::from_secs(2), close).await;
}
