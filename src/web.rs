//! The web UI is compiled into the binary, so a release build is a single file.
//! Set OPEN_POS_WEB_DIR=web to serve from disk while developing the UI.

use axum::{
    Router,
    http::header::{CACHE_CONTROL, CONTENT_TYPE},
    response::IntoResponse,
    routing::get,
};

use crate::AppState;

macro_rules! asset {
    ($name:literal, $mime:literal) => {
        (
            $name,
            $mime,
            include_bytes!(concat!("../web/", $name)) as &'static [u8],
        )
    };
}

const FILES: &[(&str, &str, &[u8])] = &[
    asset!("index.html", "text/html; charset=utf-8"),
    asset!("app.js", "application/javascript; charset=utf-8"),
    asset!("app.css", "text/css; charset=utf-8"),
    asset!("favicon.svg", "image/svg+xml"),
    asset!("mark.svg", "image/svg+xml"),
    asset!("wordmark.svg", "image/svg+xml"),
    asset!("manifest.webmanifest", "application/manifest+json"),
    asset!("icon-192.png", "image/png"),
    asset!("icon-512.png", "image/png"),
    asset!("icon-maskable-512.png", "image/png"),
    asset!("apple-touch-icon.png", "image/png"),
];

fn serve(name: &str) -> impl IntoResponse + use<> {
    let (_, mime, embedded) = FILES.iter().find(|f| f.0 == name).expect("known file");
    let body = std::env::var("OPEN_POS_WEB_DIR")
        .ok()
        .and_then(|dir| std::fs::read(format!("{dir}/{name}")).ok())
        .unwrap_or_else(|| embedded.to_vec());
    // HTML/JS/CSS revalidate so updates show up at once; images can be cached.
    let cache = if name.ends_with(".png") {
        "public, max-age=86400"
    } else {
        "no-cache"
    };
    ([(CONTENT_TYPE, *mime), (CACHE_CONTROL, cache)], body)
}

pub fn routes() -> Router<AppState> {
    let mut r = Router::new().route("/", get(|| async { serve("index.html") }));
    for (name, _, _) in FILES {
        if *name != "index.html" {
            r = r.route(&format!("/{name}"), get(move || async move { serve(name) }));
        }
    }
    r
}
