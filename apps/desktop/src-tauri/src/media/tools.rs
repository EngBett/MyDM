//! Locating the yt-dlp and ffmpeg sidecars.
//!
//! Order: explicit path from settings → updated yt-dlp in the app-data dir → sidecar
//! bundled next to the app executable (Tauri `externalBin`) → `PATH`.

use std::path::{Path, PathBuf};

use serde::Serialize;
use specta::Type;

#[derive(Debug, Clone, Default)]
pub struct MediaTools {
    pub ytdlp: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub ytdlp_path: Option<String>,
    pub ytdlp_version: Option<String>,
    pub ffmpeg_path: Option<String>,
    pub ffmpeg_version: Option<String>,
}

pub fn exe_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

/// Directory where an updated yt-dlp is stored (never the install directory).
pub fn updated_bin_dir(app_data: &Path) -> PathBuf {
    app_data.join("bin")
}

fn existing(p: PathBuf) -> Option<PathBuf> {
    p.is_file().then_some(p)
}

fn on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    // GUI apps on macOS don't inherit the shell PATH; check Homebrew too.
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    dirs.into_iter().find_map(|d| existing(d.join(exe_name(name))))
}

pub fn resolve(ytdlp_setting: Option<&str>, ffmpeg_setting: Option<&str>, app_data: Option<&Path>) -> MediaTools {
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let ytdlp = ytdlp_setting
        .filter(|s| !s.is_empty())
        .and_then(|s| existing(PathBuf::from(s)))
        .or_else(|| app_data.and_then(|d| existing(updated_bin_dir(d).join(exe_name("yt-dlp")))))
        .or_else(|| exe_dir.as_ref().and_then(|d| existing(d.join(exe_name("yt-dlp")))))
        .or_else(|| on_path("yt-dlp"));
    let ffmpeg = ffmpeg_setting
        .filter(|s| !s.is_empty())
        .and_then(|s| existing(PathBuf::from(s)))
        .or_else(|| exe_dir.as_ref().and_then(|d| existing(d.join(exe_name("ffmpeg")))))
        .or_else(|| on_path("ffmpeg"));
    MediaTools { ytdlp, ffmpeg }
}

pub async fn version_of(bin: &Path, arg: &str) -> Option<String> {
    let out = tokio::process::Command::new(bin).arg(arg).kill_on_drop(true).output().await.ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    s.lines().next().map(|l| l.trim().to_string())
}

pub async fn info(tools: &MediaTools) -> ToolInfo {
    let ytdlp_version = match &tools.ytdlp {
        Some(p) => version_of(p, "--version").await,
        None => None,
    };
    let ffmpeg_version = match &tools.ffmpeg {
        Some(p) => version_of(p, "-version").await.map(|l| {
            l.split_whitespace().nth(2).map(str::to_string).unwrap_or(l)
        }),
        None => None,
    };
    ToolInfo {
        ytdlp_path: tools.ytdlp.as_ref().map(|p| p.display().to_string()),
        ytdlp_version,
        ffmpeg_path: tools.ffmpeg.as_ref().map(|p| p.display().to_string()),
        ffmpeg_version,
    }
}
