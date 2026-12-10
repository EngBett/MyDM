//! yt-dlp integration: list formats (`-J`) and download with JSON progress parsed
//! into the same progress events as the native engine.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;
use tokio::io::{AsyncBufReadExt, BufReader};

use super::drm;
use crate::{
    engine::{Engine, JobCtl},
    error::{Error, Result},
    model::{Download, MediaKind, Status},
    util::now_ms,
};

#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaFormat {
    pub id: String,
    pub label: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub ext: String,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub filesize: Option<u64>,
    pub audio_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveResponse {
    pub title: String,
    pub drm: bool,
    pub formats: Vec<MediaFormat>,
}

/// Synthetic format ids understood by [`format_args`].
pub const FMT_BEST: &str = "best";
pub const FMT_AUDIO_M4A: &str = "audio-m4a";
pub const FMT_AUDIO_MP3: &str = "audio-mp3";

/// yt-dlp `-f`/post-processing arguments for a chosen format id.
pub fn format_args(format_id: Option<&str>, container: &str) -> Vec<String> {
    let merge = if container == "mkv" { "mkv/mp4" } else { "mp4/mkv" };
    match format_id.unwrap_or(FMT_BEST) {
        FMT_BEST => vec!["-f".into(), "bv*+ba/b".into(), "--merge-output-format".into(), merge.into()],
        FMT_AUDIO_M4A => vec!["-f".into(), "ba[ext=m4a]/ba".into(), "-x".into(), "--audio-format".into(), "m4a".into()],
        FMT_AUDIO_MP3 => vec!["-f".into(), "ba".into(), "-x".into(), "--audio-format".into(), "mp3".into()],
        // A video-only rendition gets the best audio merged in when there is one.
        id => vec!["-f".into(), format!("{id}+ba/{id}"), "--merge-output-format".into(), merge.into()],
    }
}

fn str_field(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).filter(|s| !s.is_empty() && *s != "none").map(str::to_string)
}

/// Turn `yt-dlp -J` output into the quality menu.
pub fn parse_info(info: &Value) -> ResolveResponse {
    let title = str_field(info, "title").unwrap_or_else(|| "video".into());
    let mut drm = info.get("_has_drm").and_then(Value::as_bool).unwrap_or(false);
    let mut formats: Vec<MediaFormat> = Vec::new();
    let empty = vec![];
    let list = info.get("formats").and_then(Value::as_array).unwrap_or(&empty);
    for f in list {
        if f.get("has_drm").and_then(Value::as_bool).unwrap_or(false) {
            drm = true;
            continue;
        }
        let Some(id) = str_field(f, "format_id") else { continue };
        let vcodec = str_field(f, "vcodec");
        let acodec = str_field(f, "acodec");
        let ext = str_field(f, "ext").unwrap_or_else(|| "mp4".into());
        if ext == "mhtml" {
            continue; // storyboards
        }
        let height = f.get("height").and_then(Value::as_u64).map(|h| h as u32);
        let width = f.get("width").and_then(Value::as_u64).map(|w| w as u32);
        let audio_only = vcodec.is_none() && height.is_none() && (acodec.is_some() || f.get("abr").is_some());
        let filesize = f
            .get("filesize")
            .and_then(Value::as_u64)
            .or_else(|| f.get("filesize_approx").and_then(Value::as_u64));
        let label = if audio_only {
            format!("Audio only · {}", ext.to_uppercase())
        } else if let Some(h) = height {
            format!("{h}p {}", ext.to_uppercase())
        } else {
            str_field(f, "format_note").unwrap_or_else(|| id.clone())
        };
        formats.push(MediaFormat { id, label, width, height, ext, vcodec, acodec, filesize, audio_only });
    }
    // One entry per label: keep the largest (best bitrate) rendition.
    formats.sort_by(|a, b| {
        b.height.unwrap_or(0).cmp(&a.height.unwrap_or(0)).then(b.filesize.unwrap_or(0).cmp(&a.filesize.unwrap_or(0)))
    });
    let mut seen = std::collections::HashSet::new();
    formats.retain(|f| !f.audio_only && seen.insert(f.label.clone()));
    let mut out = vec![MediaFormat {
        id: FMT_BEST.into(),
        label: "Best quality".into(),
        width: None,
        height: None,
        ext: "mp4".into(),
        vcodec: None,
        acodec: None,
        filesize: None,
        audio_only: false,
    }];
    out.extend(formats);
    for (id, label, ext) in [(FMT_AUDIO_M4A, "Audio only · M4A", "m4a"), (FMT_AUDIO_MP3, "Audio only · MP3", "mp3")] {
        out.push(MediaFormat {
            id: id.into(),
            label: label.into(),
            width: None,
            height: None,
            ext: ext.into(),
            vcodec: None,
            acodec: None,
            filesize: None,
            audio_only: true,
        });
    }
    if drm {
        out.clear();
    }
    ResolveResponse { title, drm, formats: out }
}

/// One line of `--progress-template "download:MYDM %(progress)j"` output.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct YtProgress {
    pub status: String,
    pub downloaded_bytes: Option<f64>,
    pub total_bytes: Option<f64>,
    pub total_bytes_estimate: Option<f64>,
    pub speed: Option<f64>,
    pub eta: Option<f64>,
    pub filename: Option<String>,
}

pub fn parse_progress_line(line: &str) -> Option<YtProgress> {
    let json = line.trim().strip_prefix("MYDM ")?;
    serde_json::from_str(json).ok()
}

pub fn parse_final_path(line: &str) -> Option<PathBuf> {
    line.trim().strip_prefix("MYDMFILE ").map(PathBuf::from)
}

/// Accumulates per-stream progress into one download-wide figure (yt-dlp downloads
/// the video and audio streams one after another).
#[derive(Default)]
pub struct ProgressAcc {
    base_done: u64,
    base_total: u64,
    current: Option<String>,
    cur_done: u64,
    cur_total: u64,
}

impl ProgressAcc {
    /// Returns (bytes_done, bytes_total, speed, eta, finished_stream).
    pub fn feed(&mut self, p: &YtProgress) -> (u64, Option<u64>, u64, Option<u64>) {
        let name = p.filename.clone().unwrap_or_default();
        if self.current.as_deref() != Some(&name) {
            if self.current.is_some() {
                self.base_done += self.cur_done;
                self.base_total += self.cur_total.max(self.cur_done);
            }
            self.current = Some(name);
            self.cur_done = 0;
            self.cur_total = 0;
        }
        self.cur_done = p.downloaded_bytes.unwrap_or(0.0) as u64;
        self.cur_total = p.total_bytes.or(p.total_bytes_estimate).unwrap_or(0.0) as u64;
        let done = self.base_done + self.cur_done;
        let total = self.base_total + self.cur_total;
        (done, (total > 0).then_some(total.max(done)), p.speed.unwrap_or(0.0) as u64, p.eta.map(|e| e as u64))
    }
}

/// Netscape cookie file built from a `Cookie` header, deleted on drop.
pub struct CookieFile(pub PathBuf);

impl CookieFile {
    pub fn write(dir: &Path, url: &str, cookie_header: &str) -> Result<Self> {
        let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
        let mut s = String::from("# Netscape HTTP Cookie File\n");
        for kv in cookie_header.split(';') {
            if let Some((k, v)) = kv.trim().split_once('=') {
                s.push_str(&format!(".{host}\tTRUE\t/\tFALSE\t0\t{}\t{}\n", k.trim(), v.trim()));
            }
        }
        std::fs::create_dir_all(dir)?;
        let p = dir.join(format!("cookies-{}.txt", uuid::Uuid::new_v4()));
        std::fs::write(&p, s)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(Self(p))
    }
}

impl Drop for CookieFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Header-related yt-dlp args. Cookies go into a temp file (never on the command line).
fn header_args(
    headers: &BTreeMap<String, String>,
    url: &str,
    temp: &Path,
    allow_cookies: bool,
) -> Result<(Vec<String>, Option<CookieFile>)> {
    let mut args = vec![];
    let mut cookie = None;
    for (k, v) in headers {
        match k.to_ascii_lowercase().as_str() {
            "cookie" if allow_cookies => cookie = Some(CookieFile::write(temp, url, v)?),
            "cookie" | "authorization" => {}
            "referer" => args.extend(["--referer".into(), v.clone()]),
            "user-agent" => args.extend(["--user-agent".into(), v.clone()]),
            "origin" | "accept-language" => args.extend(["--add-header".into(), format!("{k}:{v}")]),
            _ => {}
        }
    }
    if let Some(c) = &cookie {
        args.extend(["--cookies".into(), c.0.display().to_string()]);
    }
    Ok((args, cookie))
}

fn ytdlp_path(engine: &Engine) -> Result<PathBuf> {
    engine
        .media
        .read()
        .unwrap()
        .ytdlp
        .clone()
        .ok_or_else(|| Error::Media("yt-dlp was not found. Install it or set its path in Settings → Media.".into()))
}

/// LGPL ffmpeg builds without libmp3lame (e.g. the bundled macOS one) can't produce MP3;
/// the MP3 option is hidden then. Cached per ffmpeg path.
pub async fn ffmpeg_can_encode_mp3(ffmpeg: Option<&Path>) -> bool {
    static CACHE: std::sync::Mutex<Option<(Option<PathBuf>, bool)>> = std::sync::Mutex::new(None);
    let key = ffmpeg.map(Path::to_path_buf);
    if let Some((k, v)) = CACHE.lock().unwrap().as_ref() {
        if *k == key {
            return *v;
        }
    }
    let bin = key.clone().unwrap_or_else(|| PathBuf::from(super::tools::exe_name("ffmpeg")));
    let out = tokio::process::Command::new(bin)
        .args(["-hide_banner", "-encoders"])
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await;
    let ok = out.map(|o| String::from_utf8_lossy(&o.stdout).contains("libmp3lame")).unwrap_or(false);
    *CACHE.lock().unwrap() = Some((key, ok));
    ok
}

/// Fetch a manifest and refuse DRM-protected ones before handing anything to yt-dlp.
pub async fn manifest_drm_check(engine: &Engine, url: &str, headers: &BTreeMap<String, String>) -> Result<bool> {
    let resp = engine.client().get(url).headers(crate::engine::http::header_map(headers)).send().await?;
    if !resp.status().is_success() {
        return Ok(false);
    }
    let text = resp.text().await.unwrap_or_default();
    Ok(drm::manifest_is_drm(&text))
}

pub async fn resolve(
    engine: &Engine,
    url: &str,
    kind: MediaKind,
    headers: &BTreeMap<String, String>,
    allow_cookies: bool,
) -> Result<ResolveResponse> {
    if matches!(kind, MediaKind::Hls | MediaKind::Dash) && manifest_drm_check(engine, url, headers).await? {
        return Ok(ResolveResponse { title: String::new(), drm: true, formats: vec![] });
    }
    let bin = ytdlp_path(engine)?;
    let temp = engine.config().temp_dir;
    let (hargs, _cookie) = header_args(headers, url, &temp, allow_cookies)?;
    let mut cmd = tokio::process::Command::new(bin);
    cmd.args(["-J", "--no-playlist", "--no-warnings"]).args(&hargs).arg("--").arg(url);
    cmd.kill_on_drop(true).stdin(Stdio::null());
    let out = tokio::time::timeout(Duration::from_secs(60), cmd.output())
        .await
        .map_err(|_| Error::Media("yt-dlp timed out while reading formats".into()))??;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let msg = err.lines().rev().find(|l| l.contains("ERROR")).unwrap_or("extraction failed").trim();
        if msg.to_ascii_lowercase().contains("drm") {
            return Ok(ResolveResponse { title: String::new(), drm: true, formats: vec![] });
        }
        return Err(Error::Media(format!(
            "{msg}. Updating yt-dlp (Settings → Media) fixes most extraction failures."
        )));
    }
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|e| Error::Media(format!("bad yt-dlp output: {e}")))?;
    let mut r = parse_info(&v);
    let ffmpeg = engine.media.read().unwrap().ffmpeg.clone();
    if !ffmpeg_can_encode_mp3(ffmpeg.as_deref()).await {
        r.formats.retain(|f| f.id != FMT_AUDIO_MP3);
    }
    Ok(r)
}

/// Run (or resume) a yt-dlp download job. Pause = kill the process; resume = rerun
/// (yt-dlp continues `.part` files and fragments from its temp dir).
pub async fn run_media_job(engine: &Arc<Engine>, d: &mut Download, ctl: &JobCtl) -> Result<()> {
    engine.set_status(d, Status::Probing).await?;
    let headers = engine.headers_of(&d.id);
    if matches!(d.kind, MediaKind::Hls | MediaKind::Dash) && manifest_drm_check(engine, &d.url, &headers).await? {
        engine.log(&d.id, "manifest is DRM-protected; refusing");
        return Err(Error::Drm);
    }
    let bin = ytdlp_path(engine)?;
    let ffmpeg = engine.media.read().unwrap().ffmpeg.clone();
    let cfg = engine.config();
    let job_tmp = cfg.temp_dir.join(&d.id);
    tokio::fs::create_dir_all(&job_tmp).await?;
    let allow_cookies = true; // headers only contain Cookie when the user allowed it for this site
    let (hargs, _cookie) = header_args(&headers, &d.url, &cfg.temp_dir, allow_cookies)?;
    let container = if d.file_name.ends_with(".mkv") { "mkv" } else { "mp4" };

    let mut cmd = tokio::process::Command::new(&bin);
    cmd.args(["--newline", "--no-playlist", "--no-colors", "--no-warnings", "--windows-filenames", "--no-mtime"])
        .args(["--no-simulate", "--progress", "--quiet"])
        .args(["--progress-template", "download:MYDM %(progress)j"])
        .args(["--print", "after_move:MYDMFILE %(filepath)s"])
        .args(["-P", &format!("home:{}", d.save_dir)])
        .args(["-P", &format!("temp:{}", job_tmp.display())])
        .args(["-o", &output_template(&d.file_name)])
        .args(format_args(d.format_id.as_deref(), container))
        .args(&hargs);
    if let Some(f) = &ffmpeg {
        cmd.arg("--ffmpeg-location").arg(f);
    }
    if let Some(limit) = d.speed_limit {
        cmd.args(["--limit-rate", &limit.to_string()]);
    }
    cmd.arg("--").arg(&d.url);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null()).kill_on_drop(true);
    engine.log(&d.id, format!("yt-dlp: format {}", d.format_id.as_deref().unwrap_or(FMT_BEST)));
    let mut child = cmd.spawn().map_err(|e| Error::Media(format!("failed to start yt-dlp: {e}")))?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let err_tail = tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        let mut tail = Vec::new();
        while let Ok(Some(l)) = lines.next_line().await {
            tail.push(l);
            if tail.len() > 20 {
                tail.remove(0);
            }
        }
        tail
    });

    engine.set_status(d, Status::Downloading).await?;
    let mut lines = BufReader::new(stdout).lines();
    let mut acc = ProgressAcc::default();
    let mut final_path: Option<PathBuf> = None;
    let mut last_emit = Instant::now() - Duration::from_secs(1);
    let mut merging = false;
    loop {
        let line = tokio::select! {
            l = lines.next_line() => l,
            _ = ctl.cancel.cancelled() => {
                let _ = child.kill().await;
                return Err(Error::Cancelled);
            }
        };
        let Ok(Some(line)) = line else { break };
        if let Some(p) = parse_progress_line(&line) {
            let (done, total, speed, _eta) = acc.feed(&p);
            d.bytes_done = done;
            if total.is_some() {
                d.size = total;
            }
            if p.status == "finished" && !merging {
                merging = true;
            }
            if last_emit.elapsed() >= Duration::from_millis(250) {
                last_emit = Instant::now();
                engine.record_live(&d.id, None, Some(speed));
                engine.emit_progress(d, speed, None);
            }
        } else if let Some(p) = parse_final_path(&line) {
            final_path = Some(p);
        }
    }
    if merging {
        d.status = Status::Merging;
        engine.emit_progress(d, 0, None);
        engine.sink().changed(d);
    }
    let status = tokio::select! {
        s = child.wait() => s?,
        _ = ctl.cancel.cancelled() => {
            let _ = child.kill().await;
            return Err(Error::Cancelled);
        }
    };
    let tail = err_tail.await.unwrap_or_default();
    for l in &tail {
        engine.log(&d.id, format!("yt-dlp: {l}"));
    }
    if !status.success() {
        let msg = tail.iter().rev().find(|l| l.contains("ERROR")).cloned().unwrap_or_else(|| "yt-dlp failed".into());
        if msg.to_ascii_lowercase().contains("drm") {
            return Err(Error::Drm);
        }
        return Err(Error::Media(format!("{msg}. Try Settings → Media → Update yt-dlp.")));
    }
    let path = final_path.ok_or_else(|| Error::Media("yt-dlp did not report the output file".into()))?;
    let len = tokio::fs::metadata(&path).await.map(|m| m.len()).unwrap_or(d.bytes_done);
    d.file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(dir) = path.parent() {
        d.save_dir = dir.display().to_string();
    }
    d.bytes_done = len;
    d.size = Some(len);
    d.status = Status::Completed;
    d.completed_at = Some(now_ms());
    engine.db.update_download(d).await?;
    let _ = tokio::fs::remove_dir_all(&job_tmp).await;
    engine.log(&d.id, format!("saved as {}", path.display()));
    Ok(())
}

/// Output template: the user's chosen name (sans extension) or the video title.
fn output_template(file_name: &str) -> String {
    let stem = crate::util::fsx::split_ext(file_name).0;
    let stem = stem.trim();
    if stem.is_empty() || stem == "download" || stem.starts_with("master") || stem.starts_with("manifest") {
        "%(title).150B [%(id)s].%(ext)s".into()
    } else {
        format!("{}.%(ext)s", stem.replace('%', "%%"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real output of `yt-dlp --newline --progress-template "download:MYDM %(progress)j"` downloading the
    /// fixture DASH stream (video + audio, fragmented, `--limit-rate 300K`); paths rewritten to /tmp/mydm.
    const RECORDED: &str = include_str!("../../tests/data/ytdlp-progress.txt");

    #[test]
    fn parses_recorded_progress() {
        let mut acc = ProgressAcc::default();
        let mut last = (0, None, 0, None);
        let mut n = 0;
        let mut path = None;
        for line in RECORDED.lines() {
            if let Some(p) = parse_progress_line(line) {
                last = acc.feed(&p);
                n += 1;
            } else if let Some(p) = parse_final_path(line) {
                path = Some(p);
            }
        }
        assert!(n >= 5, "parsed {n} lines");
        // two streams (video then audio) are accumulated
        assert_eq!(last.0, 1_056_373 + 147_600);
        assert_eq!(last.1, Some(1_056_373 + 147_600));
        assert_eq!(path.unwrap(), PathBuf::from("/tmp/mydm/clip.mp4"));
        assert!(parse_progress_line("[download] 10% of 1MiB").is_none());
    }

    #[test]
    fn parses_info_json() {
        let v: Value = serde_json::json!({
            "title": "Test",
            "formats": [
                {"format_id": "hls-240", "ext": "mp4", "height": 240, "width": 426, "vcodec": "avc1", "acodec": "none"},
                {"format_id": "hls-720", "ext": "mp4", "height": 720, "width": 1280, "vcodec": "avc1", "acodec": "mp4a", "filesize_approx": 1000},
                {"format_id": "hls-480", "ext": "mp4", "height": 480, "vcodec": "avc1"},
                {"format_id": "a1", "ext": "m4a", "vcodec": "none", "acodec": "mp4a", "abr": 128},
                {"format_id": "sb0", "ext": "mhtml"}
            ]
        });
        let r = parse_info(&v);
        assert!(!r.drm);
        let labels: Vec<_> = r.formats.iter().map(|f| f.label.as_str()).collect();
        assert_eq!(labels, ["Best quality", "720p MP4", "480p MP4", "240p MP4", "Audio only · M4A", "Audio only · MP3"]);
        let drm = parse_info(&serde_json::json!({"title": "x", "_has_drm": true, "formats": []}));
        assert!(drm.drm && drm.formats.is_empty());
    }

    #[test]
    fn format_arg_mapping() {
        assert_eq!(format_args(None, "mp4")[1], "bv*+ba/b");
        assert_eq!(format_args(Some("hls-720"), "mp4")[1], "hls-720+ba/hls-720");
        assert!(format_args(Some(FMT_AUDIO_MP3), "mp4").contains(&"mp3".to_string()));
    }

    #[test]
    fn cookie_file_is_deleted() {
        let d = tempfile::tempdir().unwrap();
        let p = {
            let c = CookieFile::write(d.path(), "https://a.test/x", "a=1; b=2").unwrap();
            let s = std::fs::read_to_string(&c.0).unwrap();
            assert!(s.contains(".a.test\tTRUE\t/\tFALSE\t0\ta\t1"));
            c.0.clone()
        };
        assert!(!p.exists());
    }
}
