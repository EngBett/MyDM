//! Data types shared by the engine, database, commands and bridge.
//! Serialized camelCase to match `packages/protocol`.

use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Queued,
    Probing,
    Downloading,
    Merging,
    Paused,
    Completed,
    Failed,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Queued => "queued",
            Status::Probing => "probing",
            Status::Downloading => "downloading",
            Status::Merging => "merging",
            Status::Paused => "paused",
            Status::Completed => "completed",
            Status::Failed => "failed",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "queued" => Status::Queued,
            "probing" => Status::Probing,
            "downloading" => Status::Downloading,
            "merging" => Status::Merging,
            "paused" => Status::Paused,
            "completed" => Status::Completed,
            _ => Status::Failed,
        }
    }
    pub fn is_active(self) -> bool {
        matches!(self, Status::Probing | Status::Downloading | Status::Merging)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Video,
    Music,
    Documents,
    Compressed,
    Programs,
    Other,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Video => "video",
            Category::Music => "music",
            Category::Documents => "documents",
            Category::Compressed => "compressed",
            Category::Programs => "programs",
            Category::Other => "other",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "video" => Category::Video,
            "music" => Category::Music,
            "documents" => Category::Documents,
            "compressed" => Category::Compressed,
            "programs" => Category::Programs,
            _ => Category::Other,
        }
    }
    /// Classify by extension first, then MIME type.
    pub fn classify(name: &str, mime: Option<&str>) -> Self {
        let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        let by_ext = match ext.as_str() {
            "mp4" | "mkv" | "webm" | "avi" | "mov" | "wmv" | "flv" | "m4v" | "ts" | "3gp" | "m3u8" | "mpd" => {
                Some(Category::Video)
            }
            "mp3" | "m4a" | "aac" | "flac" | "wav" | "ogg" | "opus" | "wma" => Some(Category::Music),
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "rtf" | "odt" | "epub" | "csv" => {
                Some(Category::Documents)
            }
            "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "tgz" | "zst" => Some(Category::Compressed),
            "exe" | "msi" | "dmg" | "pkg" | "deb" | "rpm" | "appimage" | "apk" => Some(Category::Programs),
            _ => None,
        };
        if let Some(c) = by_ext {
            return c;
        }
        let m = mime.unwrap_or("").to_ascii_lowercase();
        if m.starts_with("video/") || m.contains("mpegurl") || m.contains("dash+xml") {
            Category::Video
        } else if m.starts_with("audio/") {
            Category::Music
        } else if m.contains("pdf") || m.starts_with("text/") || m.contains("document") {
            Category::Documents
        } else if m.contains("zip") || m.contains("compressed") || m.contains("x-tar") {
            Category::Compressed
        } else {
            Category::Other
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    #[default]
    File,
    Hls,
    Dash,
    Page,
}

impl MediaKind {
    pub fn as_str(self) -> &'static str {
        match self {
            MediaKind::File => "file",
            MediaKind::Hls => "hls",
            MediaKind::Dash => "dash",
            MediaKind::Page => "page",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "hls" => MediaKind::Hls,
            "dash" => MediaKind::Dash,
            "page" => MediaKind::Page,
            _ => MediaKind::File,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub id: String,
    pub url: String,
    pub final_url: Option<String>,
    pub file_name: String,
    pub save_dir: String,
    pub size: Option<u64>,
    pub bytes_done: u64,
    pub status: Status,
    pub category: Category,
    pub kind: MediaKind,
    pub resumable: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub mime: Option<String>,
    pub connections: u32,
    pub queue_id: Option<String>,
    pub speed_limit: Option<u64>,
    pub error: Option<String>,
    pub page_url: Option<String>,
    pub format_id: Option<String>,
    pub sha256: Option<String>,
    pub retries: u32,
    /// True when the job was captured with request headers (cookies etc.). Headers are
    /// kept in memory only; after a restart they must be re-captured from the browser.
    pub had_headers: bool,
    pub created_at: i64,
    pub completed_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub start: u64,
    /// inclusive
    pub end: u64,
    pub done: u64,
}

impl Segment {
    pub fn len(&self) -> u64 {
        self.end + 1 - self.start
    }
    pub fn is_empty(&self) -> bool {
        self.end < self.start
    }
    pub fn remaining(&self) -> u64 {
        self.len().saturating_sub(self.done)
    }
    pub fn is_complete(&self) -> bool {
        self.done >= self.len()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub id: String,
    pub status: Status,
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    pub speed_bps: u64,
    pub eta_sec: Option<u64>,
    pub segments: Option<Vec<Segment>>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    pub url: String,
    pub final_url: String,
    pub file_name: String,
    pub size: Option<u64>,
    pub resumable: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub mime: Option<String>,
    pub category: Category,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct NewDownload {
    pub url: String,
    pub file_name: Option<String>,
    pub save_dir: Option<String>,
    pub category: Option<Category>,
    pub connections: Option<u32>,
    /// true: start now; false: add to queue (`queue_id` or main queue)
    pub start: bool,
    pub queue_id: Option<String>,
    #[serde(default)]
    pub headers: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub kind: MediaKind,
    pub page_url: Option<String>,
    pub format_id: Option<String>,
    pub size_hint: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DownloadDetails {
    pub download: Download,
    pub segments: Vec<Segment>,
    /// Header names with sensitive values redacted.
    pub headers: Vec<(String, String)>,
    pub log: Vec<String>,
    pub speed_history: Vec<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies() {
        assert_eq!(Category::classify("a.MP4", None), Category::Video);
        assert_eq!(Category::classify("a.zip", None), Category::Compressed);
        assert_eq!(Category::classify("a", Some("audio/mpeg")), Category::Music);
        assert_eq!(Category::classify("a.bin", None), Category::Other);
        assert_eq!(Category::classify("setup.exe", None), Category::Programs);
    }

    #[test]
    fn segment_math() {
        let s = Segment { start: 10, end: 19, done: 4 };
        assert_eq!(s.len(), 10);
        assert_eq!(s.remaining(), 6);
        assert!(!s.is_complete());
    }
}
