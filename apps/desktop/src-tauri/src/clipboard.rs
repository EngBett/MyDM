//! Opt-in clipboard watcher: when a copied URL points at an enabled file type,
//! the UI shows a "Download <file>?" toast.

use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::{events, settings::Settings, state::AppState, util::names::filename_from_url};

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ClipboardUrl {
    url: String,
    file_name: String,
}

/// Returns the file name if `text` is an http(s) URL whose path has an enabled extension.
pub fn matches(text: &str, s: &Settings) -> Option<String> {
    let t = text.trim();
    if t.len() > 4096 || t.contains(char::is_whitespace) {
        return None;
    }
    let u = url::Url::parse(t).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let name = filename_from_url(&u)?;
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    s.capture_extensions.iter().any(|e| e.eq_ignore_ascii_case(&ext)).then_some(name)
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last = String::new();
        let mut primed = false;
        loop {
            tokio::time::sleep(Duration::from_millis(1000)).await;
            let Some(state) = app.try_state::<AppState>() else { continue };
            let settings = state.settings();
            if !settings.clipboard_watch {
                primed = false;
                continue;
            }
            let Ok(text) = app.clipboard().read_text() else { continue };
            if text == last {
                continue;
            }
            last = text.clone();
            if !primed {
                // Don't react to whatever was already on the clipboard when enabled.
                primed = true;
                continue;
            }
            if let Some(file_name) = matches(&text, &settings) {
                let _ = app.emit(events::CLIPBOARD_URL, ClipboardUrl { url: text.trim().to_string(), file_name });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_file_urls() {
        let s = Settings::default();
        assert_eq!(matches("https://x.test/a/b.zip", &s).as_deref(), Some("b.zip"));
        assert!(matches("https://x.test/page.html", &s).is_none());
        assert!(matches("hello https://x.test/b.zip", &s).is_none());
        assert!(matches("ftp://x.test/b.zip", &s).is_none());
    }
}
