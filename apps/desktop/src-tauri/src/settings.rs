//! App settings, stored as one JSON document in the `settings` table (key `app`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    // General
    pub launch_at_startup: bool,
    /// "system" | "light" | "dark"
    pub theme: String,
    pub close_to_tray: bool,
    pub default_dir: String,
    /// Per-category override folders (keys: video, music, documents, compressed, programs, other).
    pub category_dirs: BTreeMap<String, String>,
    pub clipboard_watch: bool,
    pub verify_sha256: bool,

    // Connections
    pub connections: u32,
    pub max_retries: u32,
    pub connect_timeout_sec: u32,
    pub read_timeout_sec: u32,
    /// Global speed limit in bytes/s (used when `speed_limit_enabled`).
    pub speed_limit_bps: u64,
    pub speed_limit_enabled: bool,
    pub min_segment_kib: u32,

    // Browser integration
    pub bridge_enabled: bool,
    pub bridge_port: u16,
    pub capture_extensions: Vec<String>,
    pub capture_min_size_kib: u64,

    // Media
    pub ytdlp_path: Option<String>,
    pub ffmpeg_path: Option<String>,
    /// "best" | "1080" | "720" | "480" | "audio"
    pub preferred_quality: String,
    /// "mp4" | "mkv"
    pub preferred_container: String,
    /// Sites (hostnames) where the user allowed passing browser cookies to yt-dlp.
    pub cookie_sites: Vec<String>,

    // Notifications
    pub notify_on_complete: bool,
    pub notify_on_error: bool,

    // Power
    /// Must be true before queue "shut down / sleep when done" is honoured.
    pub allow_power_actions: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let default_dir = dirs::download_dir()
            .or_else(dirs::home_dir)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| ".".into());
        Self {
            launch_at_startup: false,
            theme: "system".into(),
            close_to_tray: true,
            default_dir,
            category_dirs: BTreeMap::new(),
            clipboard_watch: false,
            verify_sha256: false,
            connections: 8,
            max_retries: 5,
            connect_timeout_sec: 15,
            read_timeout_sec: 30,
            speed_limit_bps: 1024 * 1024,
            speed_limit_enabled: false,
            min_segment_kib: 1024,
            bridge_enabled: true,
            bridge_port: 47821,
            capture_extensions: [
                "zip", "rar", "7z", "gz", "tar", "iso", "exe", "msi", "dmg", "pkg", "deb", "rpm", "apk", "mp4", "mkv",
                "webm", "avi", "mov", "mp3", "m4a", "flac", "wav", "pdf", "bin",
            ]
            .map(String::from)
            .to_vec(),
            capture_min_size_kib: 0,
            ytdlp_path: None,
            ffmpeg_path: None,
            preferred_quality: "best".into(),
            preferred_container: "mp4".into(),
            cookie_sites: vec![],
            notify_on_complete: true,
            notify_on_error: true,
            allow_power_actions: false,
        }
    }
}

impl Settings {
    pub fn clamp(mut self) -> Self {
        self.connections = self.connections.clamp(1, 32);
        self.max_retries = self.max_retries.min(50);
        self.connect_timeout_sec = self.connect_timeout_sec.clamp(1, 300);
        self.read_timeout_sec = self.read_timeout_sec.clamp(1, 600);
        self.min_segment_kib = self.min_segment_kib.clamp(64, 1024 * 64);
        self.speed_limit_bps = self.speed_limit_bps.max(1024);
        self
    }

    pub fn dir_for(&self, category: crate::model::Category) -> String {
        self.category_dirs
            .get(category.as_str())
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| self.default_dir.clone())
    }

    pub fn global_limit(&self) -> Option<u64> {
        self.speed_limit_enabled.then_some(self.speed_limit_bps)
    }
}
