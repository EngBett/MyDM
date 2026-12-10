//! Probe a URL: HEAD, falling back to `GET Range: bytes=0-0`.

use std::collections::BTreeMap;

use reqwest::{
    header::{ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, ETAG, LAST_MODIFIED, RANGE},
    Client, Response, StatusCode,
};

use super::http::header_map;
use crate::{
    error::{Error, Result},
    model::{Category, ProbeResult},
    util::names::choose_filename,
};

fn hstr(r: &Response, h: reqwest::header::HeaderName) -> Option<String> {
    r.headers().get(h).and_then(|v| v.to_str().ok()).map(|s| s.to_string())
}

fn total_from_content_range(v: &str) -> Option<u64> {
    // "bytes 0-0/12345" or "bytes */12345"
    v.rsplit_once('/').and_then(|(_, t)| t.trim().parse().ok())
}

pub async fn probe(client: &Client, url: &str, headers: &BTreeMap<String, String>) -> Result<ProbeResult> {
    let parsed = url::Url::parse(url).map_err(|e| Error::Invalid(format!("invalid URL: {e}")))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(Error::Invalid("only http(s) URLs are supported".into()));
    }
    let hm = header_map(headers);

    let head = client.head(url).headers(hm.clone()).send().await;
    let mut result = match head {
        Ok(r) if r.status().is_success() => {
            let accept = hstr(&r, ACCEPT_RANGES).is_some_and(|v| v.to_ascii_lowercase().contains("bytes"));
            let size = hstr(&r, CONTENT_LENGTH).and_then(|v| v.parse::<u64>().ok()).filter(|n| *n > 0);
            let mut p = from_response(url, &r, size, accept);
            if !accept && size.is_some() {
                // Some servers support ranges without advertising them.
                if let Ok(g) = range_probe(client, url, &hm).await {
                    if g.status() == StatusCode::PARTIAL_CONTENT {
                        p.resumable = true;
                    }
                }
            }
            p
        }
        // HEAD refused/failed (405, 403 from some CDNs, network quirks): try a 1-byte GET.
        _ => {
            let r = range_probe(client, url, &hm).await?;
            let status = r.status();
            if !status.is_success() {
                return Err(Error::Http {
                    status: status.as_u16(),
                    message: status.canonical_reason().unwrap_or("request failed").into(),
                });
            }
            if status == StatusCode::PARTIAL_CONTENT {
                let size = hstr(&r, CONTENT_RANGE).and_then(|v| total_from_content_range(&v));
                from_response(url, &r, size, true)
            } else {
                let size = hstr(&r, CONTENT_LENGTH).and_then(|v| v.parse::<u64>().ok()).filter(|n| *n > 0);
                from_response(url, &r, size, false)
            }
        }
    };
    if result.size.is_none() {
        result.resumable = false;
    }
    Ok(result)
}

async fn range_probe(client: &Client, url: &str, hm: &reqwest::header::HeaderMap) -> Result<Response> {
    Ok(client.get(url).headers(hm.clone()).header(RANGE, "bytes=0-0").send().await?)
}

fn from_response(url: &str, r: &Response, size: Option<u64>, resumable: bool) -> ProbeResult {
    let mime = hstr(r, CONTENT_TYPE).map(|m| m.split(';').next().unwrap_or("").trim().to_string());
    let disposition = hstr(r, CONTENT_DISPOSITION);
    let file_name = choose_filename(disposition.as_deref(), r.url(), mime.as_deref());
    let category = Category::classify(&file_name, mime.as_deref());
    ProbeResult {
        url: url.to_string(),
        final_url: r.url().to_string(),
        file_name,
        size,
        resumable,
        etag: hstr(r, ETAG),
        last_modified: hstr(r, LAST_MODIFIED),
        mime,
        category,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_content_range() {
        assert_eq!(total_from_content_range("bytes 0-0/12345"), Some(12345));
        assert_eq!(total_from_content_range("bytes 0-0/*"), None);
    }
}
