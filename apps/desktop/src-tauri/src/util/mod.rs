pub mod fsx;
pub mod names;

/// Current time as unix milliseconds.
pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Redact a header value for display/logging. Cookies and credentials are never shown.
pub fn redact_header(name: &str, value: &str) -> String {
    let n = name.to_ascii_lowercase();
    if matches!(n.as_str(), "cookie" | "authorization" | "proxy-authorization" | "set-cookie") {
        format!("<redacted, {} bytes>", value.len())
    } else {
        value.to_string()
    }
}
