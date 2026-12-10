//! Local HTTP bridge for the browser extension.
//!
//! - Binds to 127.0.0.1 only (preferred port 47821, then the next 9).
//! - `POST /pair` exchanges the 6-digit code for a bearer token.
//! - Every other endpoint (except `/health`) requires `Authorization: Bearer <token>`.
//! - `Origin`: browser-extension origins only. A request carrying any other Origin
//!   (i.e. from a web page) is rejected; authed requests must come from the origin
//!   recorded at pairing time.
//! - Bodies are capped at 64 KiB and requests are rate limited.

pub mod pairing;
pub mod protocol;

use std::{
    net::{Ipv4Addr, SocketAddr},
    num::NonZeroU32,
    sync::{Arc, RwLock},
};

use axum::{
    extract::{DefaultBodyLimit, Path, Request, State},
    http::{header, HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use governor::{DefaultDirectRateLimiter, Quota, RateLimiter};
use serde_json::json;

use crate::{
    engine::Engine,
    error::Error,
    media::ytdlp,
    model::{Download, MediaKind, NewDownload},
    settings::Settings,
};
use pairing::Pairing;
use protocol::*;

pub const DEFAULT_PORT: u16 = 47821;
pub const PORT_RANGE: u16 = 10;
const BODY_LIMIT: usize = 64 * 1024;

pub type CaptureHook = Arc<dyn Fn(&Download) + Send + Sync>;

#[derive(Clone)]
pub struct BridgeState {
    pub engine: Arc<Engine>,
    pub settings: Arc<RwLock<Settings>>,
    pub pairing: Arc<Pairing>,
    pub on_capture: Option<CaptureHook>,
    limiter: Arc<DefaultDirectRateLimiter>,
}

impl BridgeState {
    pub fn new(
        engine: Arc<Engine>,
        settings: Arc<RwLock<Settings>>,
        pairing: Arc<Pairing>,
        on_capture: Option<CaptureHook>,
    ) -> Self {
        let q = Quota::per_second(NonZeroU32::new(20).unwrap()).allow_burst(NonZeroU32::new(60).unwrap());
        Self { engine, settings, pairing, on_capture, limiter: Arc::new(RateLimiter::direct(q)) }
    }
}

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<Error> for ApiError {
    fn from(e: Error) -> Self {
        let code = match e {
            Error::NotFound(_) => StatusCode::NOT_FOUND,
            Error::Invalid(_) => StatusCode::BAD_REQUEST,
            _ => StatusCode::BAD_GATEWAY,
        };
        ApiError(code, e.to_string())
    }
}

/// `Some(origin)` for extension origins, `None` when absent; Err for anything else.
fn extension_origin(h: &HeaderMap) -> Result<Option<String>, ApiError> {
    match h.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        None => Ok(None),
        Some(o) if o.starts_with("chrome-extension://") || o.starts_with("moz-extension://") => {
            Ok(Some(o.trim_end_matches('/').to_string()))
        }
        Some(_) => Err(ApiError(StatusCode::FORBIDDEN, "origin not allowed".into())),
    }
}

fn authorize(s: &BridgeState, h: &HeaderMap) -> Result<(), ApiError> {
    let origin = extension_origin(h)?;
    let token = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or_else(|| ApiError(StatusCode::UNAUTHORIZED, "missing token".into()))?;
    if !s.pairing.authorize(token.trim(), origin.as_deref()) {
        return Err(ApiError(StatusCode::UNAUTHORIZED, "invalid token".into()));
    }
    Ok(())
}

async fn guard(State(s): State<BridgeState>, req: Request, next: Next) -> Response {
    if s.limiter.check().is_err() {
        return ApiError(StatusCode::TOO_MANY_REQUESTS, "slow down".into()).into_response();
    }
    if let Err(e) = extension_origin(req.headers()) {
        return e.into_response();
    }
    next.run(req).await
}

pub fn router(state: BridgeState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/pair", post(pair))
        .route("/capture-rules", get(capture_rules))
        .route("/downloads", post(create_download))
        .route("/downloads/{id}", get(get_download))
        .route("/media/resolve", post(resolve))
        .layer(axum::middleware::from_fn_with_state(state.clone(), guard))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .with_state(state)
}

async fn health(State(s): State<BridgeState>) -> Json<HealthResponse> {
    Json(HealthResponse { app: "mydm", version: env!("CARGO_PKG_VERSION"), paired: s.pairing.is_paired() })
}

async fn pair(State(s): State<BridgeState>, h: HeaderMap, Json(req): Json<PairRequest>) -> Result<Json<PairResponse>, ApiError> {
    let origin = extension_origin(&h)?;
    if req.code.len() != 6 || !req.code.chars().all(|c| c.is_ascii_digit()) {
        return Err(ApiError(StatusCode::BAD_REQUEST, "code must be 6 digits".into()));
    }
    match s.pairing.pair(&req.code, origin).await {
        Some(token) => Ok(Json(PairResponse { token, app_version: env!("CARGO_PKG_VERSION").into() })),
        None => Err(ApiError(StatusCode::FORBIDDEN, "wrong or expired code".into())),
    }
}

async fn capture_rules(State(s): State<BridgeState>, h: HeaderMap) -> Result<Json<CaptureRules>, ApiError> {
    authorize(&s, &h)?;
    let st = s.settings.read().unwrap();
    Ok(Json(CaptureRules {
        enabled: st.bridge_enabled,
        extensions: st.capture_extensions.clone(),
        min_size_kib: st.capture_min_size_kib,
    }))
}

fn host_of(u: &str) -> Option<String> {
    url::Url::parse(u).ok()?.host_str().map(|h| h.trim_start_matches("www.").to_ascii_lowercase())
}

/// Cookies for streaming sites are only forwarded to yt-dlp when the user enabled
/// "use browser cookies for this site".
fn cookie_allowed(settings: &Settings, req_kind: MediaKind, page_url: &str) -> bool {
    if req_kind == MediaKind::File {
        return true;
    }
    host_of(page_url).is_some_and(|h| settings.cookie_sites.iter().any(|s| s.trim_start_matches("www.").eq_ignore_ascii_case(&h)))
}

fn strip_cookie(headers: &mut std::collections::BTreeMap<String, String>) {
    headers.retain(|k, _| !k.eq_ignore_ascii_case("cookie"));
}

async fn create_download(
    State(s): State<BridgeState>,
    h: HeaderMap,
    Json(mut req): Json<CaptureRequest>,
) -> Result<Json<CaptureResponse>, ApiError> {
    authorize(&s, &h)?;
    let settings = s.settings.read().unwrap().clone();
    if !settings.bridge_enabled {
        return Err(ApiError(StatusCode::SERVICE_UNAVAILABLE, "browser integration is disabled".into()));
    }
    if !cookie_allowed(&settings, req.kind, &req.page_url) {
        strip_cookie(&mut req.headers);
    }
    // For site pages yt-dlp resolves the page URL itself.
    let url = req.url.clone();
    let file_name = req.filename_hint.clone().or_else(|| {
        (req.kind != MediaKind::File).then(|| req.page_title.clone()).flatten()
    });
    let nd = NewDownload {
        url,
        file_name,
        start: true,
        headers: req.headers,
        kind: req.kind,
        page_url: Some(req.page_url),
        format_id: req.format_id,
        ..Default::default()
    };
    let d = s.engine.add(nd, &settings).await?;
    if let Some(hook) = &s.on_capture {
        hook(&d);
    }
    Ok(Json(CaptureResponse { id: d.id }))
}

async fn get_download(
    State(s): State<BridgeState>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    authorize(&s, &h)?;
    let d = s.engine.get(&id).await?;
    Ok(Json(json!({
        "id": d.id, "status": d.status, "bytesDone": d.bytes_done, "bytesTotal": d.size,
        "speedBps": 0, "error": d.error, "fileName": d.file_name
    })))
}

async fn resolve(
    State(s): State<BridgeState>,
    h: HeaderMap,
    Json(mut req): Json<ResolveRequest>,
) -> Result<Json<ytdlp::ResolveResponse>, ApiError> {
    authorize(&s, &h)?;
    let settings = s.settings.read().unwrap().clone();
    let allow = cookie_allowed(&settings, req.kind, &req.page_url);
    if !allow {
        strip_cookie(&mut req.headers);
    }
    Ok(Json(ytdlp::resolve(&s.engine, &req.url, req.kind, &req.headers, allow).await?))
}

pub struct RunningBridge {
    pub port: u16,
    shutdown: Option<tokio::sync::oneshot::Sender<()>>,
}

impl Drop for RunningBridge {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
    }
}

/// Bind 127.0.0.1 on the preferred port or the next free one in range and serve.
pub async fn start(state: BridgeState, preferred: u16) -> std::io::Result<RunningBridge> {
    let mut last_err = None;
    for port in preferred..preferred.saturating_add(PORT_RANGE) {
        match tokio::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port))).await {
            Ok(listener) => {
                let port = listener.local_addr()?.port();
                let (tx, rx) = tokio::sync::oneshot::channel::<()>();
                let app = router(state);
                tokio::spawn(async move {
                    let _ = axum::serve(listener, app)
                        .with_graceful_shutdown(async {
                            let _ = rx.await;
                        })
                        .await;
                });
                tracing::info!("bridge listening on 127.0.0.1:{port}");
                return Ok(RunningBridge { port, shutdown: Some(tx) });
            }
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| std::io::Error::other("no port available")))
}
