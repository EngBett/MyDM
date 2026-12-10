//! HTTP client construction, request headers, retry classification.

use std::{collections::BTreeMap, time::Duration};

use reqwest::header::{HeaderMap, HeaderName, HeaderValue, RETRY_AFTER};

pub const DEFAULT_UA: &str = concat!("MyDM/", env!("CARGO_PKG_VERSION"));

pub fn build_client(connect_timeout: Duration) -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(connect_timeout)
        .redirect(reqwest::redirect::Policy::limited(10))
        .user_agent(DEFAULT_UA)
        .pool_max_idle_per_host(32)
        .build()
        .expect("http client")
}

/// Turn captured headers into a request `HeaderMap`, dropping anything that would
/// break range requests or connection handling.
pub fn header_map(headers: &BTreeMap<String, String>) -> HeaderMap {
    const SKIP: &[&str] = &[
        "host", "content-length", "range", "connection", "accept-encoding", "transfer-encoding", "te", "upgrade",
        "keep-alive", "if-range", "if-none-match", "if-modified-since",
    ];
    let mut m = HeaderMap::new();
    for (k, v) in headers {
        let lk = k.to_ascii_lowercase();
        if SKIP.contains(&lk.as_str()) || lk.starts_with(':') || lk.starts_with("sec-") {
            continue;
        }
        if let (Ok(n), Ok(v)) = (HeaderName::from_bytes(lk.as_bytes()), HeaderValue::from_str(v)) {
            m.insert(n, v);
        }
    }
    m.insert(reqwest::header::ACCEPT_ENCODING, HeaderValue::from_static("identity"));
    m
}

/// Whether an HTTP status is worth retrying.
pub fn retryable_status(status: u16) -> bool {
    matches!(status, 408 | 425 | 429 | 500 | 502 | 503 | 504) || status >= 520
}

/// Parse `Retry-After` (seconds form only; HTTP-date treated as 5 s).
pub fn retry_after(h: &HeaderMap) -> Option<Duration> {
    let v = h.get(RETRY_AFTER)?.to_str().ok()?;
    Some(match v.trim().parse::<u64>() {
        Ok(s) => Duration::from_secs(s.min(300)),
        Err(_) => Duration::from_secs(5),
    })
}

/// Exponential backoff with ±50 % jitter: 0.5 s, 1 s, 2 s … capped at 30 s.
pub fn backoff(attempt: u32) -> Duration {
    let base = 500u64.saturating_mul(1 << attempt.min(6)).min(30_000);
    let jitter = rand::random_range(0.5..1.5);
    Duration::from_millis((base as f64 * jitter) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_headers() {
        let mut h = BTreeMap::new();
        h.insert("Referer".into(), "https://a.test/".into());
        h.insert("Cookie".into(), "a=b".into());
        h.insert("Range".into(), "bytes=0-".into());
        h.insert("Sec-Fetch-Mode".into(), "cors".into());
        let m = header_map(&h);
        assert_eq!(m.get("referer").unwrap(), "https://a.test/");
        assert_eq!(m.get("cookie").unwrap(), "a=b");
        assert!(m.get("range").is_none());
        assert!(m.get("sec-fetch-mode").is_none());
    }

    #[test]
    fn backoff_grows() {
        assert!(backoff(0) <= Duration::from_millis(750));
        assert!(backoff(10) <= Duration::from_secs(45));
        assert!(retryable_status(503) && retryable_status(429) && !retryable_status(404) && !retryable_status(403));
    }
}
