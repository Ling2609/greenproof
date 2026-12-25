use crate::{
    App, auth,
    error::{Fail, denied, missing},
    groups, preview, proofs, team,
};
use axum::{
    Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use std::sync::Arc;

#[derive(rust_embed::RustEmbed)]
#[folder = "../dist"]
#[allow_missing = true]
struct Site;

pub fn router(app: Arc<App>) -> Router {
    let api = Router::new()
        .route("/site", get(auth::site_info))
        .route("/forgot", post(auth::forgot))
        .route("/me", get(auth::me).patch(auth::change_me))
        .route("/me/notify", post(auth::notify))
        .route("/confirm", post(auth::confirm_notify))
        .route("/me/delete", post(auth::delete_me))
        .route("/signup", post(auth::sign_up))
        .route("/signin", post(auth::sign_in))
        .route("/signout", post(auth::sign_out))
        .route("/reset", post(auth::reset))
        .route("/groups", post(groups::create))
        .route(
            "/groups/{slug}",
            get(groups::show).patch(groups::edit).delete(groups::remove),
        )
        .route("/groups/{slug}/join-code", post(groups::new_join_code))
        .route("/groups/{slug}/leave", post(groups::leave))
        .route("/groups/{slug}/export.csv", get(groups::export))
        .route("/groups/{slug}/drives", post(groups::create_drive))
        .route(
            "/groups/{slug}/members/{id}",
            axum::routing::patch(groups::set_role).delete(groups::remove_member),
        )
        .route("/join/{code}", get(groups::invite).post(groups::join))
        .route(
            "/drives/{id}",
            get(groups::show_drive)
                .patch(groups::edit_drive)
                .delete(groups::remove_drive),
        )
        .route(
            "/drives/{id}/proofs",
            post(proofs::send).layer(DefaultBodyLimit::max(2 * proofs::MAX_UPLOAD + (64 << 10))),
        )
        .route("/my/proofs", get(proofs::mine))
        .route("/review", get(proofs::queue))
        .route(
            "/proofs/{code}",
            delete(proofs::withdraw)
                .get(proofs::show)
                .patch(proofs::set_public),
        )
        .route("/proofs/{code}/record", get(proofs::entries))
        .route("/proofs/{code}/photo/{size}", get(proofs::picture))
        .route("/proofs/{code}/team", get(team::show).post(team::add_me))
        .route("/proofs/{code}/team/{id}", delete(team::remove))
        .route("/proofs/{code}/{verdict}", post(proofs::verdict))
        .route("/record", get(proofs::public_record))
        .fallback(|| async { missing("Page") })
        .layer(DefaultBodyLimit::max(64 << 10));
    Router::new()
        .route("/healthz", get(healthz))
        .nest("/api", api)
        .fallback(site)
        .layer(tower_http::compression::CompressionLayer::new())
        .layer(middleware::from_fn_with_state(app.clone(), guard))
        .with_state(app)
}

async fn healthz(State(app): State<Arc<App>>) -> Response {
    match app.db().query_row("SELECT 1", [], |_| Ok(())) {
        Ok(()) => "ok".into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

/// Refuses changes that another website asked the visitor's browser to make.
fn from_elsewhere(h: &HeaderMap) -> bool {
    let get = |n: &str| h.get(n).and_then(|v| v.to_str().ok());
    if let Some(site) = get("sec-fetch-site") {
        return !matches!(site, "same-origin" | "none");
    }
    match (get("origin"), get("host")) {
        (Some(o), Some(host)) => o.split_once("://").map(|x| x.1) != Some(host),
        _ => false,
    }
}

async fn guard(State(app): State<Arc<App>>, req: Request, next: Next) -> Response {
    let api = req.uri().path().starts_with("/api/");
    let mut res = if *req.method() != Method::GET && from_elsewhere(req.headers()) {
        denied("That request came from another website.").into_response()
    } else {
        next.run(req).await
    };
    // Requests the framework itself turns away get the same shape of answer as the rest.
    let plain = |h: &HeaderMap| {
        h.get(header::CONTENT_TYPE)
            .is_none_or(|t| t.as_bytes().starts_with(b"text/plain"))
    };
    if api && (res.status().is_client_error() || res.status().is_server_error()) && plain(res.headers()) {
        res = Fail(res.status(), "That request could not be understood.".into()).into_response();
    }
    let h = res.headers_mut();
    let mut set = |k: &'static str, v: &'static str| h.insert(k, HeaderValue::from_static(v));
    set(
        "content-security-policy",
        "default-src 'self'; img-src 'self' blob: data:; style-src 'self' 'unsafe-inline'; object-src 'none'; \
         base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
    );
    set("x-content-type-options", "nosniff");
    set("referrer-policy", "same-origin");
    set(
        "permissions-policy",
        "geolocation=(), microphone=(), camera=(self)",
    );
    if app.set.https() {
        set("strict-transport-security", "max-age=31536000");
    }
    if api && !h.contains_key(header::CACHE_CONTROL) {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    res
}

/// Serves the built website from inside this program. Unknown paths get the app
/// itself, which then shows the right page or a "not found".
async fn site(State(app): State<Arc<App>>, uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let kind = match path.rsplit('.').next() {
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        Some("png") => "image/png",
        Some("webmanifest") => "application/manifest+json",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    };
    if let Some(f) = Site::get(path).filter(|_| path != "index.html") {
        let keep = if path.starts_with("assets/") {
            "public, max-age=31536000, immutable"
        } else if path == "sw.js" {
            "no-cache"
        } else {
            "public, max-age=3600"
        };
        return (
            [(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, keep)],
            f.data,
        )
            .into_response();
    }
    if path.starts_with("assets/") {
        return StatusCode::NOT_FOUND.into_response();
    }
    match Site::get("index.html") {
        Some(f) => (
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (header::CACHE_CONTROL, "no-cache"),
            ],
            match preview::tags(&app, path) {
                Some(tags) => String::from_utf8_lossy(&f.data)
                    .replacen("</head>", &format!("{tags}</head>"), 1)
                    .into_bytes()
                    .into(),
                None => f.data,
            },
        )
            .into_response(),
        None => (
            StatusCode::NOT_FOUND,
            "The website is not built yet. Run `npm run build`, then rebuild the server.",
        )
            .into_response(),
    }
}
