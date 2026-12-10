//! File name derivation and sanitisation.

use percent_encoding::percent_decode_str;

const MAX_NAME_BYTES: usize = 200;
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1",
    "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Make an arbitrary string safe to use as a single file name on Windows, macOS and Linux:
/// no path separators / traversal, no control or reserved characters, no reserved Windows
/// device names, no trailing dots/spaces, and at most ~200 bytes (extension preserved).
pub fn sanitize_filename(raw: &str) -> String {
    let mut s: String = raw
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    s = s.trim().trim_end_matches(['.', ' ']).trim_start_matches('.').to_string();
    if s.is_empty() || s.chars().all(|c| c == '_' || c == '.') {
        s = "download".into();
    }
    let (stem, ext) = super::fsx::split_ext(&s);
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(stem)) {
        s = match ext {
            Some(e) => format!("{stem}_.{e}"),
            None => format!("{stem}_"),
        };
    }
    truncate_name(&s, MAX_NAME_BYTES)
}

fn truncate_name(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let (stem, ext) = super::fsx::split_ext(s);
    let ext = ext.filter(|e| e.len() <= 16);
    let budget = max - ext.map_or(0, |e| e.len() + 1);
    let mut cut = budget.min(stem.len());
    while !stem.is_char_boundary(cut) {
        cut -= 1;
    }
    match ext {
        Some(e) => format!("{}.{e}", &stem[..cut]),
        None => stem[..cut].to_string(),
    }
}

/// Parse a `Content-Disposition` header for a filename (RFC 6266 / 5987).
pub fn filename_from_disposition(v: &str) -> Option<String> {
    let mut plain = None;
    for part in v.split(';').map(str::trim) {
        let lower = part.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("filename*=").map(|_| &part[10..]) {
            // filename*=UTF-8''name%20here
            let value = rest.trim_matches('"');
            let encoded = value.split_once("''").map_or(value, |(_, e)| e);
            if let Ok(s) = percent_decode_str(encoded).decode_utf8() {
                if !s.is_empty() {
                    return Some(s.into_owned());
                }
            }
        } else if lower.starts_with("filename=") {
            let value = part[9..].trim().trim_matches('"');
            if !value.is_empty() {
                plain = Some(value.to_string());
            }
        }
    }
    plain
}

/// Last non-empty path segment of a URL, percent-decoded.
pub fn filename_from_url(u: &url::Url) -> Option<String> {
    let seg = u.path_segments()?.rev().find(|s| !s.is_empty())?;
    let decoded = percent_decode_str(seg).decode_utf8_lossy().into_owned();
    (!decoded.is_empty()).then_some(decoded)
}

/// Choose a file name: Content-Disposition → URL path → "download", and add an extension
/// from the MIME type when the name has none.
pub fn choose_filename(disposition: Option<&str>, url: &url::Url, mime: Option<&str>) -> String {
    let base = disposition
        .and_then(filename_from_disposition)
        .or_else(|| filename_from_url(url))
        .unwrap_or_else(|| "download".into());
    let mut name = sanitize_filename(&base);
    if super::fsx::split_ext(&name).1.is_none() {
        if let Some(ext) = mime.and_then(ext_for_mime) {
            name = format!("{name}.{ext}");
        }
    }
    name
}

fn ext_for_mime(mime: &str) -> Option<&'static str> {
    let m = mime.split(';').next()?.trim();
    if m == "application/octet-stream" {
        return None;
    }
    let preferred = match m {
        "video/mp4" => Some("mp4"),
        "audio/mpeg" => Some("mp3"),
        "application/zip" => Some("zip"),
        "application/pdf" => Some("pdf"),
        "text/html" => Some("html"),
        _ => None,
    };
    preferred.or_else(|| mime_guess::get_mime_extensions_str(m).and_then(|e| e.first().copied()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_traversal_and_reserved() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "_.._etc_passwd");
        assert_eq!(sanitize_filename("..\\..\\win.ini"), "_.._win.ini");
        assert_eq!(sanitize_filename("CON.txt"), "CON_.txt");
        assert_eq!(sanitize_filename("nul"), "nul_");
        assert_eq!(sanitize_filename("a:b*c?.zip"), "a_b_c_.zip");
        assert_eq!(sanitize_filename("trailing. . "), "trailing");
        assert_eq!(sanitize_filename(""), "download");
        assert_eq!(sanitize_filename("..."), "download");
        let long = format!("{}.mp4", "x".repeat(500));
        let s = sanitize_filename(&long);
        assert!(s.len() <= 200 && s.ends_with(".mp4"));
        let uni = "é".repeat(300);
        assert!(sanitize_filename(&uni).len() <= 200);
    }

    #[test]
    fn parses_disposition() {
        assert_eq!(filename_from_disposition(r#"attachment; filename="report final.pdf""#).unwrap(), "report final.pdf");
        assert_eq!(
            filename_from_disposition("attachment; filename=\"a.txt\"; filename*=UTF-8''caf%C3%A9.txt").unwrap(),
            "café.txt"
        );
        assert_eq!(filename_from_disposition("inline").as_deref(), None);
    }

    #[test]
    fn chooses_names() {
        let u = url::Url::parse("https://x.test/files/My%20File.zip?x=1").unwrap();
        assert_eq!(choose_filename(None, &u, None), "My File.zip");
        let u = url::Url::parse("https://x.test/").unwrap();
        assert_eq!(choose_filename(None, &u, Some("application/pdf")), "download.pdf");
        let u = url::Url::parse("https://x.test/watch").unwrap();
        assert_eq!(choose_filename(None, &u, Some("video/mp4")), "watch.mp4");
    }
}
