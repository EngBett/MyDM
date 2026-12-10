//! HLS / DASH downloads through the real yt-dlp + ffmpeg sidecars (BUILD_SPEC phase 6).
//!
//! Needs `yt-dlp`, `ffmpeg` and `ffprobe` on PATH. The synthetic media is generated with
//! `test-fixtures/scripts/generate-media.sh` on first run. When the tools are missing the
//! tests print a notice and pass, so `cargo test` still works on minimal machines; CI installs them.

use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::Duration,
};

use mydm_lib::{
    db::Db,
    engine::{Engine, EngineConfig, NullSink},
    media::{tools, ytdlp},
    model::{Download, MediaKind, NewDownload, Status},
    settings::Settings,
};
use serde_json::Value;

fn have(bin: &str) -> bool {
    Command::new(bin).arg("-version").output().is_ok() || Command::new(bin).arg("--version").output().is_ok()
}

/// Generate the fixture media once (guarded by a lock file for parallel tests).
fn ensure_media() -> bool {
    if !(have("yt-dlp") && have("ffmpeg") && have("ffprobe")) {
        eprintln!("SKIP: yt-dlp/ffmpeg/ffprobe not on PATH");
        return false;
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let media = mydm_fixtures::static_dir().join("video/media");
        if media.join("dash/manifest.mpd").exists() && media.join("hls/master.m3u8").exists() {
            return;
        }
        let script = mydm_fixtures::static_dir().join("../scripts/generate-media.sh");
        let st = Command::new("bash").arg(script).arg("6").status().expect("run generate-media.sh");
        assert!(st.success(), "generate-media.sh failed");
    });
    true
}

struct Ctx {
    _dir: tempfile::TempDir,
    root: PathBuf,
    settings: Settings,
}

impl Ctx {
    async fn new() -> (Self, Arc<Engine>) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let settings = Settings { default_dir: root.join("dl").display().to_string(), ..Default::default() };
        let db = Db::open(&root.join("mydm.db")).await.unwrap();
        let cfg = EngineConfig::from_settings(&settings, root.join("tmp"));
        let engine = Engine::new(db, cfg, None, Arc::new(NullSink));
        *engine.media.write().unwrap() = tools::resolve(None, None, None);
        (Self { _dir: dir, root, settings }, engine)
    }
}

async fn wait_done(engine: &Arc<Engine>, id: &str, secs: u64) -> Download {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(secs);
    loop {
        let d = engine.get(id).await.unwrap();
        if matches!(d.status, Status::Completed | Status::Failed) && !engine.is_running(id) {
            return d;
        }
        assert!(tokio::time::Instant::now() < deadline, "timed out; status {:?}", d.status);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn ffprobe(path: &Path) -> Value {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-print_format", "json", "-show_streams", "-show_format"])
        .arg(path)
        .output()
        .unwrap();
    assert!(out.status.success(), "ffprobe failed on {}: {}", path.display(), String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).unwrap()
}

fn stream<'a>(probe: &'a Value, kind: &str) -> Option<&'a Value> {
    probe["streams"].as_array().unwrap().iter().find(|s| s["codec_type"] == kind)
}

async fn media_download(engine: &Arc<Engine>, ctx: &Ctx, url: String, kind: MediaKind, format_id: Option<String>) -> Download {
    let d = engine
        .add(NewDownload { url, kind, format_id, file_name: Some("clip.mp4".into()), start: true, ..Default::default() }, &ctx.settings)
        .await
        .unwrap();
    wait_done(engine, &d.id, 120).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hls_lists_renditions_and_downloads_chosen_one() {
    if !ensure_media() {
        return;
    }
    let srv = mydm_fixtures::start().await;
    let (ctx, engine) = Ctx::new().await;
    let url = srv.url("/video/media/hls/master.m3u8");

    let r = ytdlp::resolve(&engine, &url, MediaKind::Hls, &Default::default(), false).await.unwrap();
    assert!(!r.drm);
    let heights: Vec<u32> = r.formats.iter().filter_map(|f| f.height).collect();
    assert!(heights.contains(&360) && heights.contains(&240), "renditions: {:?}", r.formats);

    let low = r.formats.iter().find(|f| f.height == Some(240)).unwrap().id.clone();
    let d = media_download(&engine, &ctx, url, MediaKind::Hls, Some(low)).await;
    assert_eq!(d.status, Status::Completed, "{:?} {:?}", d.error, engine.details(&d.id).await.unwrap().log);
    let path = Path::new(&d.save_dir).join(&d.file_name);
    let p = ffprobe(&path);
    assert_eq!(stream(&p, "video").unwrap()["height"], 240);
    assert!(stream(&p, "audio").is_some(), "audio missing");
    let dur: f64 = p["format"]["duration"].as_str().unwrap().parse().unwrap();
    assert!(dur > 4.0, "duration {dur}");
    assert!(!ctx.root.join("tmp").join(&d.id).exists(), "temp dir left behind");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn dash_best_merges_video_and_audio() {
    if !ensure_media() {
        return;
    }
    let srv = mydm_fixtures::start().await;
    let (ctx, engine) = Ctx::new().await;
    let url = srv.url("/video/media/dash/manifest.mpd");

    let r = ytdlp::resolve(&engine, &url, MediaKind::Dash, &Default::default(), false).await.unwrap();
    assert!(r.formats.iter().filter(|f| f.height.is_some()).count() >= 2, "{:?}", r.formats);

    let d = media_download(&engine, &ctx, url, MediaKind::Dash, None).await;
    assert_eq!(d.status, Status::Completed, "{:?} {:?}", d.error, engine.details(&d.id).await.unwrap().log);
    let p = ffprobe(&Path::new(&d.save_dir).join(&d.file_name));
    assert_eq!(stream(&p, "video").unwrap()["height"], 360, "best should pick the 360p rendition");
    assert!(stream(&p, "audio").is_some(), "audio not merged");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn drm_manifests_are_refused() {
    if !ensure_media() {
        return;
    }
    let srv = mydm_fixtures::start().await;
    let (ctx, engine) = Ctx::new().await;
    for (path, kind) in [("/video/drm-fake.m3u8", MediaKind::Hls), ("/video/drm-fake.mpd", MediaKind::Dash)] {
        let r = ytdlp::resolve(&engine, &srv.url(path), kind, &Default::default(), false).await.unwrap();
        assert!(r.drm && r.formats.is_empty(), "{path} not flagged as DRM");
        let d = media_download(&engine, &ctx, srv.url(path), kind, None).await;
        assert_eq!(d.status, Status::Failed);
        assert!(d.error.as_deref().unwrap_or("").contains("DRM"), "{:?}", d.error);
    }
}
