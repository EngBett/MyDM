//! Local HTTP fixture server for MyDM tests and manual extension testing.
//!
//! Routes (see BUILD_SPEC §4):
//! - `/file/big.bin`             16 MiB deterministic data, range support, ETag
//! - `/file/norange.bin`         same bytes, ignores `Range`, no `Accept-Ranges`
//! - `/file/nolength.bin`        chunked, unknown size
//! - `/file/flaky.bin`           range support, drops the connection mid-stream
//! - `/file/slow.bin`            throttled to ~256 KiB/s per connection
//! - `/file/cookie-required.bin` 403 unless `Cookie: session=letmein`
//! - `/file/changes.bin`         ETag changes after `POST /control/changes/bump`
//! - `/file/busy.bin`            first request per 2 s window answers 503 + `Retry-After: 1`
//! - `/file/disposition`         `Content-Disposition: attachment; filename="report final.pdf"`
//! - `/file/redirect`            302 → `/file/big.bin`
//! - `/file/head-refused.bin`    405 on HEAD
//! - `/video/*`                  manifests + generated media (`static/video`, see scripts/generate-media.sh)
//! - `/pages/*`                  manual test pages for the extension widget (`/` redirects here)

use std::{
    convert::Infallible,
    net::SocketAddr,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, LazyLock, Mutex,
    },
    time::{Duration, Instant},
};

use axum::{
    body::Body,
    extract::State,
    http::{header, HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{any, get, post},
    Router,
};
use bytes::Bytes;
use futures_util::Stream;
use tower_http::services::ServeDir;

pub const BIG_LEN: usize = 16 * 1024 * 1024;
pub const SMALL_LEN: usize = 2 * 1024 * 1024;

/// Deterministic pseudo-random content (xorshift64*), so tests can compare bytes.
pub fn make_data(len: usize, seed: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(len + 8);
    let mut x = seed | 1;
    while out.len() < len {
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        out.extend_from_slice(&x.wrapping_mul(0x2545_F491_4F6C_DD1D).to_le_bytes());
    }
    out.truncate(len);
    out
}

pub static BIG: LazyLock<Bytes> = LazyLock::new(|| Bytes::from(make_data(BIG_LEN, 0xC0FFEE)));
pub static SMALL: LazyLock<Bytes> = LazyLock::new(|| Bytes::from(make_data(SMALL_LEN, 0xBEEF)));

#[derive(Clone)]
struct AppState {
    changes_version: Arc<AtomicU64>,
    busy_last_ok: Arc<Mutex<Option<Instant>>>,
    requests: Arc<AtomicU64>,
}

pub struct FixtureServer {
    pub addr: SocketAddr,
    requests: Arc<AtomicU64>,
    _shutdown: tokio::sync::oneshot::Sender<()>,
}

impl FixtureServer {
    pub fn url(&self, path: &str) -> String {
        format!("http://{}{}", self.addr, path)
    }
    pub fn request_count(&self) -> u64 {
        self.requests.load(Ordering::SeqCst)
    }
}

pub fn static_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("static")
}

pub fn router() -> Router {
    let requests = Arc::new(AtomicU64::new(0));
    router_with(AppState {
        changes_version: Arc::new(AtomicU64::new(1)),
        busy_last_ok: Arc::new(Mutex::new(None)),
        requests,
    })
}

fn router_with(state: AppState) -> Router {
    Router::new()
        .route("/file/big.bin", any(big))
        .route("/file/norange.bin", any(norange))
        .route("/file/nolength.bin", any(nolength))
        .route("/file/flaky.bin", any(flaky))
        .route("/file/slow.bin", any(slow))
        .route("/file/cookie-required.bin", any(cookie_required))
        .route("/file/changes.bin", any(changes))
        .route("/file/busy.bin", any(busy))
        .route("/file/disposition", any(disposition))
        .route("/file/redirect", any(redirect))
        .route("/file/head-refused.bin", any(head_refused))
        .route("/control/changes/bump", post(bump))
        .nest_service("/video", ServeDir::new(static_dir().join("video")))
        .nest_service("/pages", ServeDir::new(static_dir().join("pages")))
        .route("/", get(|| async { axum::response::Redirect::temporary("/pages/index.html") }))
        .layer(axum::middleware::from_fn_with_state(state.clone(), count))
        .with_state(state)
}

async fn count(
    State(s): State<AppState>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    s.requests.fetch_add(1, Ordering::SeqCst);
    next.run(req).await
}

/// Start on an ephemeral port (for tests).
pub async fn start() -> FixtureServer {
    start_on("127.0.0.1:0").await
}

pub async fn start_on(addr: &str) -> FixtureServer {
    let state = AppState {
        changes_version: Arc::new(AtomicU64::new(1)),
        busy_last_ok: Arc::new(Mutex::new(None)),
        requests: Arc::new(AtomicU64::new(0)),
    };
    let requests = state.requests.clone();
    let app = router_with(state);
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind fixture server");
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = rx.await;
            })
            .await
            .ok();
    });
    FixtureServer { addr, requests, _shutdown: tx }
}

// ---------- range helpers ----------

fn parse_range(headers: &HeaderMap, len: usize) -> Option<(usize, usize)> {
    let v = headers.get(header::RANGE)?.to_str().ok()?;
    let spec = v.strip_prefix("bytes=")?;
    let (a, b) = spec.split_once('-')?;
    if a.is_empty() {
        let n: usize = b.parse().ok()?;
        return Some((len.saturating_sub(n), len - 1));
    }
    let start: usize = a.parse().ok()?;
    let end: usize = if b.is_empty() { len - 1 } else { b.parse::<usize>().ok()?.min(len - 1) };
    (start <= end && start < len).then_some((start, end))
}

struct ServeOpts {
    ranges: bool,
    etag: String,
    last_modified: &'static str,
    content_type: &'static str,
    disposition: Option<&'static str>,
}

impl Default for ServeOpts {
    fn default() -> Self {
        Self {
            ranges: true,
            etag: "\"big-v1\"".into(),
            last_modified: "Wed, 01 Jan 2025 00:00:00 GMT",
            content_type: "application/octet-stream",
            disposition: None,
        }
    }
}

fn serve_bytes<F>(method: &Method, headers: &HeaderMap, data: Bytes, opts: ServeOpts, body: F) -> Response
where
    F: FnOnce(Bytes) -> Body,
{
    let len = data.len();
    let range = if opts.ranges { parse_range(headers, len) } else { None };
    let mut b = Response::builder()
        .header(header::CONTENT_TYPE, opts.content_type)
        .header(header::ETAG, opts.etag.as_str())
        .header(header::LAST_MODIFIED, opts.last_modified);
    if opts.ranges {
        b = b.header(header::ACCEPT_RANGES, "bytes");
    }
    if let Some(d) = opts.disposition {
        b = b.header(header::CONTENT_DISPOSITION, d);
    }
    let (status, slice) = match range {
        Some((s, e)) => {
            b = b.header(header::CONTENT_RANGE, format!("bytes {s}-{e}/{len}"));
            (StatusCode::PARTIAL_CONTENT, data.slice(s..=e))
        }
        None => (StatusCode::OK, data),
    };
    b = b.header(header::CONTENT_LENGTH, slice.len());
    let body = if method == Method::HEAD { Body::empty() } else { body(slice) };
    b.status(status).body(body).unwrap()
}

fn chunked(data: Bytes, chunk: usize) -> impl Stream<Item = Result<Bytes, Infallible>> {
    async_stream::stream! {
        let mut off = 0;
        while off < data.len() {
            let end = (off + chunk).min(data.len());
            yield Ok(data.slice(off..end));
            off = end;
        }
    }
}

// ---------- handlers ----------

async fn big(method: Method, headers: HeaderMap) -> Response {
    serve_bytes(&method, &headers, BIG.clone(), ServeOpts::default(), Body::from)
}

async fn norange(method: Method, headers: HeaderMap) -> Response {
    let opts = ServeOpts { ranges: false, ..Default::default() };
    serve_bytes(&method, &headers, SMALL.clone(), opts, Body::from)
}

async fn nolength(method: Method) -> Response {
    let mut b = Response::builder().header(header::CONTENT_TYPE, "application/octet-stream");
    if method == Method::HEAD {
        b = b.header(header::TRANSFER_ENCODING, "chunked");
        return b.body(Body::empty()).unwrap();
    }
    b.body(Body::from_stream(chunked(SMALL.clone(), 64 * 1024))).unwrap()
}

async fn flaky(method: Method, headers: HeaderMap) -> Response {
    serve_bytes(&method, &headers, BIG.clone(), ServeOpts::default(), |slice| {
        // Drop after a random amount of bytes (sometimes deliver everything).
        let cut = if rand::random_bool(0.6) && slice.len() > 64 * 1024 {
            rand::random_range(16 * 1024..slice.len())
        } else {
            slice.len()
        };
        let s = async_stream::stream! {
            let mut off = 0;
            while off < cut {
                let end = (off + 32 * 1024).min(cut);
                yield Ok::<_, std::io::Error>(slice.slice(off..end));
                off = end;
            }
            if cut < slice.len() {
                yield Err(std::io::Error::new(std::io::ErrorKind::ConnectionReset, "flaky drop"));
            }
        };
        Body::from_stream(s)
    })
}

async fn slow(method: Method, headers: HeaderMap) -> Response {
    serve_bytes(&method, &headers, SMALL.clone(), ServeOpts::default(), |slice| {
        let s = async_stream::stream! {
            let mut off = 0;
            while off < slice.len() {
                let end = (off + 16 * 1024).min(slice.len());
                yield Ok::<_, Infallible>(slice.slice(off..end));
                off = end;
                tokio::time::sleep(Duration::from_millis(62)).await; // ~256 KiB/s
            }
        };
        Body::from_stream(s)
    })
}

async fn cookie_required(method: Method, headers: HeaderMap) -> Response {
    let ok = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|c| c.split(';').any(|kv| kv.trim() == "session=letmein"));
    if !ok {
        return (StatusCode::FORBIDDEN, "cookie required").into_response();
    }
    serve_bytes(&method, &headers, SMALL.clone(), ServeOpts::default(), Body::from)
}

async fn changes(State(s): State<AppState>, method: Method, headers: HeaderMap) -> Response {
    let v = s.changes_version.load(Ordering::SeqCst);
    let opts = ServeOpts { etag: format!("\"changes-v{v}\""), ..Default::default() };
    let data = Bytes::from(make_data(SMALL_LEN, v));
    serve_bytes(&method, &headers, data, opts, |slice| Body::from_stream(chunked(slice, 64 * 1024)))
}

async fn bump(State(s): State<AppState>) -> impl IntoResponse {
    let v = s.changes_version.fetch_add(1, Ordering::SeqCst) + 1;
    format!("{v}")
}

async fn busy(State(s): State<AppState>, method: Method, headers: HeaderMap) -> Response {
    {
        let mut last = s.busy_last_ok.lock().unwrap();
        let fresh = last.is_none_or(|t| t.elapsed() > Duration::from_secs(2));
        if fresh && method != Method::HEAD {
            // Pretend we're overloaded for this first GET; let retries through.
            *last = Some(Instant::now());
            return Response::builder()
                .status(StatusCode::SERVICE_UNAVAILABLE)
                .header(header::RETRY_AFTER, "1")
                .body(Body::from("busy"))
                .unwrap();
        }
    }
    serve_bytes(&method, &headers, SMALL.clone(), ServeOpts::default(), Body::from)
}

async fn disposition(method: Method, headers: HeaderMap) -> Response {
    let opts = ServeOpts {
        disposition: Some("attachment; filename=\"report final.pdf\""),
        content_type: "application/pdf",
        ..Default::default()
    };
    serve_bytes(&method, &headers, SMALL.clone(), opts, Body::from)
}

async fn redirect() -> Response {
    Response::builder()
        .status(StatusCode::FOUND)
        .header(header::LOCATION, "/file/big.bin")
        .body(Body::empty())
        .unwrap()
}

async fn head_refused(method: Method, headers: HeaderMap) -> Response {
    if method == Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    serve_bytes(&method, &headers, SMALL.clone(), ServeOpts::default(), Body::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_is_deterministic() {
        assert_eq!(make_data(1000, 7), make_data(1000, 7));
        assert_ne!(make_data(1000, 7), make_data(1000, 8));
    }

    #[test]
    fn parses_ranges() {
        let mut h = HeaderMap::new();
        h.insert(header::RANGE, "bytes=10-19".parse().unwrap());
        assert_eq!(parse_range(&h, 100), Some((10, 19)));
        h.insert(header::RANGE, "bytes=90-".parse().unwrap());
        assert_eq!(parse_range(&h, 100), Some((90, 99)));
        h.insert(header::RANGE, "bytes=-5".parse().unwrap());
        assert_eq!(parse_range(&h, 100), Some((95, 99)));
    }
}
