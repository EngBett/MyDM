//! The download engine: probing, segmented HTTP downloads, pause/resume/cancel,
//! retries, speed limits and progress events. Independent of Tauri so it can be
//! tested headless against the fixture server.
//!
//! Request headers captured from the browser (Cookie, Authorization, Referer, UA) are
//! kept **in memory only** (`Engine::headers`). They are never written to SQLite or
//! logs. After an app restart a download that needed them must be re-captured from the
//! browser (the extension re-sends headers when the user clicks it again).

pub mod http;
pub mod job;
pub mod limiter;
pub mod probe;
pub mod segments;
pub mod speed;

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc, Mutex, RwLock,
    },
    time::Duration,
};

use tokio::sync::{broadcast, watch};
use tokio_util::sync::CancellationToken;

use crate::{
    db::Db,
    error::{Error, Result},
    media::tools::MediaTools,
    model::{Category, Download, DownloadDetails, MediaKind, NewDownload, ProbeResult, ProgressEvent, Segment, Status},
    settings::Settings,
    util::{fsx, names::sanitize_filename, now_ms, redact_header},
};
use limiter::LimiterSlot;

/// Receives engine output (the Tauri app forwards it to the UI; tests collect it).
pub trait EventSink: Send + Sync + 'static {
    fn progress(&self, ev: &ProgressEvent);
    fn changed(&self, d: &Download);
    fn removed(&self, _id: &str) {}
    /// Called once when a job reaches Completed or Failed (not on pause/cancel).
    fn finished(&self, _d: &Download) {}
}

pub struct NullSink;
impl EventSink for NullSink {
    fn progress(&self, _: &ProgressEvent) {}
    fn changed(&self, _: &Download) {}
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub connections: u32,
    pub max_retries: u32,
    pub connect_timeout: Duration,
    pub read_timeout: Duration,
    pub min_segment: u64,
    pub verify_sha256: bool,
    /// Scratch space for media jobs (yt-dlp temp files, cookie files).
    pub temp_dir: PathBuf,
}

impl EngineConfig {
    pub fn from_settings(s: &Settings, temp_dir: PathBuf) -> Self {
        Self {
            connections: s.connections.clamp(1, 32),
            max_retries: s.max_retries,
            connect_timeout: Duration::from_secs(s.connect_timeout_sec as u64),
            read_timeout: Duration::from_secs(s.read_timeout_sec as u64),
            min_segment: s.min_segment_kib as u64 * 1024,
            verify_sha256: s.verify_sha256,
            temp_dir,
        }
    }
}

const STOP_NONE: u8 = 0;
const STOP_PAUSE: u8 = 1;
const STOP_CANCEL: u8 = 2;

/// Control block shared between the engine and a running job.
pub struct JobCtl {
    pub cancel: CancellationToken,
    reason: AtomicU8,
    pub limiter: LimiterSlot,
    done: watch::Receiver<bool>,
}

#[derive(Default)]
struct LiveInfo {
    segments: Vec<Segment>,
    speed_history: VecDeque<u64>,
}

pub struct Engine {
    pub db: Db,
    sink: Arc<dyn EventSink>,
    client: RwLock<reqwest::Client>,
    cfg: RwLock<EngineConfig>,
    global: LimiterSlot,
    jobs: Mutex<HashMap<String, Arc<JobCtl>>>,
    headers: Mutex<HashMap<String, BTreeMap<String, String>>>,
    logs: Mutex<HashMap<String, VecDeque<String>>>,
    live: Mutex<HashMap<String, LiveInfo>>,
    notices: broadcast::Sender<Download>,
    pub media: RwLock<MediaTools>,
}

impl Engine {
    pub fn new(db: Db, cfg: EngineConfig, global_limit: Option<u64>, sink: Arc<dyn EventSink>) -> Arc<Self> {
        let (notices, _) = broadcast::channel(256);
        Arc::new(Self {
            db,
            sink,
            client: RwLock::new(http::build_client(cfg.connect_timeout)),
            cfg: RwLock::new(cfg),
            global: LimiterSlot::new(global_limit),
            jobs: Mutex::new(HashMap::new()),
            headers: Mutex::new(HashMap::new()),
            logs: Mutex::new(HashMap::new()),
            live: Mutex::new(HashMap::new()),
            notices,
            media: RwLock::new(MediaTools::default()),
        })
    }

    pub fn config(&self) -> EngineConfig {
        self.cfg.read().unwrap().clone()
    }

    pub fn configure(&self, cfg: EngineConfig) {
        let rebuild = cfg.connect_timeout != self.cfg.read().unwrap().connect_timeout;
        *self.cfg.write().unwrap() = cfg.clone();
        if rebuild {
            *self.client.write().unwrap() = http::build_client(cfg.connect_timeout);
        }
    }

    pub fn client(&self) -> reqwest::Client {
        self.client.read().unwrap().clone()
    }

    pub fn set_global_limit(&self, bps: Option<u64>) {
        self.global.set(bps);
    }

    pub(crate) fn global_limiter(&self) -> Option<Arc<limiter::Limiter>> {
        self.global.get()
    }

    pub async fn set_download_limit(&self, id: &str, bps: Option<u64>) -> Result<()> {
        let mut d = self.db.get_download(id).await?;
        d.speed_limit = bps;
        self.db.update_download(&d).await?;
        if let Some(ctl) = self.jobs.lock().unwrap().get(id) {
            ctl.limiter.set(bps);
        }
        self.sink.changed(&d);
        Ok(())
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Download> {
        self.notices.subscribe()
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.jobs.lock().unwrap().contains_key(id)
    }

    pub fn running_ids(&self) -> Vec<String> {
        self.jobs.lock().unwrap().keys().cloned().collect()
    }

    // ---------- headers / logs ----------

    pub fn set_headers(&self, id: &str, headers: BTreeMap<String, String>) {
        if headers.is_empty() {
            return;
        }
        self.headers.lock().unwrap().insert(id.to_string(), headers);
    }

    pub fn headers_of(&self, id: &str) -> BTreeMap<String, String> {
        self.headers.lock().unwrap().get(id).cloned().unwrap_or_default()
    }

    /// Append a line to a download's log tail. Never pass header values here.
    pub fn log(&self, id: &str, msg: impl Into<String>) {
        let msg = msg.into();
        tracing::info!(download = id, "{msg}");
        let mut logs = self.logs.lock().unwrap();
        let q = logs.entry(id.to_string()).or_default();
        q.push_back(format!("{} {msg}", chrono::Local::now().format("%H:%M:%S")));
        while q.len() > 200 {
            q.pop_front();
        }
    }

    // ---------- queries ----------

    pub async fn list(&self) -> Result<Vec<Download>> {
        self.db.list_downloads().await
    }

    pub async fn get(&self, id: &str) -> Result<Download> {
        self.db.get_download(id).await
    }

    pub async fn details(&self, id: &str) -> Result<DownloadDetails> {
        let download = self.db.get_download(id).await?;
        let (live_segs, speed_history) = {
            let live = self.live.lock().unwrap();
            live.get(id)
                .map(|l| (l.segments.clone(), l.speed_history.iter().copied().collect()))
                .unwrap_or_default()
        };
        let segments = if live_segs.is_empty() { self.db.load_segments(id).await? } else { live_segs };
        let headers = self.headers_of(id).iter().map(|(k, v)| (k.clone(), redact_header(k, v))).collect();
        let log = self.logs.lock().unwrap().get(id).map(|q| q.iter().cloned().collect()).unwrap_or_default();
        Ok(DownloadDetails { download, segments, headers, log, speed_history })
    }

    pub async fn probe(&self, url: &str, headers: &BTreeMap<String, String>) -> Result<ProbeResult> {
        probe::probe(&self.client(), url, headers).await
    }

    // ---------- lifecycle ----------

    /// Create a download record (and start it, or put it in a queue).
    pub async fn add(self: &Arc<Self>, req: NewDownload, settings: &Settings) -> Result<Download> {
        let parsed = url::Url::parse(&req.url).map_err(|e| Error::Invalid(format!("invalid URL: {e}")))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(Error::Invalid("only http(s) URLs are supported".into()));
        }
        let mut probe_res = None;
        if req.kind == MediaKind::File && (req.file_name.is_none() || req.size_hint.is_none()) {
            match tokio::time::timeout(Duration::from_secs(10), self.probe(&req.url, &req.headers)).await {
                Ok(Ok(p)) => probe_res = Some(p),
                Ok(Err(e)) => tracing::warn!("probe on add failed: {e}"),
                Err(_) => tracing::warn!("probe on add timed out"),
            }
        }
        let fallback_name = || {
            crate::util::names::filename_from_url(&parsed).unwrap_or_else(|| "download".into())
        };
        let raw_name = req
            .file_name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| probe_res.as_ref().map(|p| p.file_name.clone()))
            .unwrap_or_else(fallback_name);
        let mut file_name = sanitize_filename(&raw_name);
        if matches!(req.kind, MediaKind::Hls | MediaKind::Dash | MediaKind::Page) {
            file_name = file_name
                .trim_end_matches(".m3u8")
                .trim_end_matches(".mpd")
                .to_string();
        }
        let mime = probe_res.as_ref().and_then(|p| p.mime.clone());
        let category = req.category.unwrap_or_else(|| {
            if req.kind != MediaKind::File {
                Category::Video
            } else {
                Category::classify(&file_name, mime.as_deref())
            }
        });
        let save_dir = req.save_dir.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| settings.dir_for(category));
        std::fs::create_dir_all(&save_dir)?;
        if req.kind == MediaKind::File {
            file_name = self.unique_name(Path::new(&save_dir), &file_name).await?;
        }
        let d = Download {
            id: uuid::Uuid::new_v4().to_string(),
            url: req.url.clone(),
            final_url: probe_res.as_ref().map(|p| p.final_url.clone()),
            file_name,
            save_dir,
            size: probe_res.as_ref().and_then(|p| p.size).or(req.size_hint),
            bytes_done: 0,
            status: Status::Queued,
            category,
            kind: req.kind,
            resumable: probe_res.as_ref().is_some_and(|p| p.resumable),
            etag: probe_res.as_ref().and_then(|p| p.etag.clone()),
            last_modified: probe_res.as_ref().and_then(|p| p.last_modified.clone()),
            mime,
            connections: req.connections.unwrap_or(settings.connections).clamp(1, 32),
            queue_id: None,
            speed_limit: None,
            error: None,
            page_url: req.page_url.clone(),
            format_id: req.format_id.clone(),
            sha256: None,
            retries: 0,
            had_headers: !req.headers.is_empty(),
            created_at: now_ms(),
            completed_at: None,
        };
        self.db.insert_download(&d).await?;
        self.set_headers(&d.id, req.headers.clone());
        self.db.add_history(Some(&d.id), "added", Some(&d.file_name)).await?;
        self.log(&d.id, format!("added {} ({})", d.file_name, d.kind.as_str()));
        if req.start {
            self.sink.changed(&d);
            self.start(&d.id).await?;
        } else {
            let q = req.queue_id.clone().unwrap_or_else(|| "main".into());
            self.db.set_download_queue(&d.id, Some(&q)).await?;
            let d = self.db.get_download(&d.id).await?;
            self.emit_changed(&d);
        }
        self.db.get_download(&d.id).await
    }

    /// A name that collides with neither an existing file/part file nor another
    /// unfinished download in the same folder.
    async fn unique_name(&self, dir: &Path, name: &str) -> Result<String> {
        let taken: Vec<String> = self
            .db
            .list_downloads()
            .await?
            .into_iter()
            .filter(|d| d.status != Status::Completed && Path::new(&d.save_dir) == dir)
            .map(|d| d.file_name)
            .collect();
        let (stem, ext) = fsx::split_ext(name);
        for i in 0.. {
            let n = match (i, ext) {
                (0, _) => name.to_string(),
                (i, Some(e)) => format!("{stem} ({i}).{e}"),
                (i, None) => format!("{stem} ({i})"),
            };
            if !taken.contains(&n) && !dir.join(&n).exists() && !fsx::part_path(dir, &n).exists() {
                return Ok(n);
            }
        }
        unreachable!()
    }

    /// Start (or resume) a download. No-op if it is already running or complete.
    pub async fn start(self: &Arc<Self>, id: &str) -> Result<()> {
        let d = self.db.get_download(id).await?;
        if d.status == Status::Completed {
            return Ok(());
        }
        let (done_tx, done_rx) = watch::channel(false);
        let ctl = Arc::new(JobCtl {
            cancel: CancellationToken::new(),
            reason: AtomicU8::new(STOP_NONE),
            limiter: LimiterSlot::new(d.speed_limit),
            done: done_rx,
        });
        {
            let mut jobs = self.jobs.lock().unwrap();
            if jobs.contains_key(id) {
                return Ok(());
            }
            jobs.insert(id.to_string(), ctl.clone());
        }
        let engine = self.clone();
        let id = id.to_string();
        tokio::spawn(async move {
            let mut d = d;
            d.error = None;
            let res = match d.kind {
                MediaKind::File => engine.run_file(&mut d, &ctl).await,
                _ => crate::media::ytdlp::run_media_job(&engine, &mut d, &ctl).await,
            };
            engine.jobs.lock().unwrap().remove(&id);
            engine.conclude(d, res, &ctl).await;
            let _ = done_tx.send(true);
        });
        Ok(())
    }

    async fn conclude(&self, mut d: Download, res: Result<()>, ctl: &JobCtl) {
        let reason = ctl.reason.load(Ordering::SeqCst);
        match res {
            Ok(()) => {
                self.log(&d.id, "completed");
                let _ = self.db.add_history(Some(&d.id), "completed", None).await;
            }
            Err(Error::Cancelled) if reason == STOP_PAUSE => {
                d.status = Status::Paused;
                self.log(&d.id, "paused");
            }
            Err(Error::Cancelled) if reason == STOP_CANCEL => {
                self.discard_partial(&d).await;
                d.bytes_done = 0;
                d.status = Status::Failed;
                d.error = Some("Cancelled".into());
                self.log(&d.id, "cancelled");
            }
            Err(e) => {
                d.status = Status::Failed;
                d.error = Some(e.to_string());
                self.log(&d.id, format!("failed: {e}"));
                let _ = self.db.add_history(Some(&d.id), "failed", Some(&e.to_string())).await;
            }
        }
        if let Err(e) = self.db.update_download(&d).await {
            tracing::error!("persist final state: {e}");
        }
        self.emit_progress(&d, 0, None);
        self.emit_changed(&d);
        if matches!(d.status, Status::Completed) || (d.status == Status::Failed && reason == STOP_NONE) {
            self.sink.finished(&d);
        }
    }

    async fn discard_partial(&self, d: &Download) {
        let part = fsx::part_path(Path::new(&d.save_dir), &d.file_name);
        let _ = tokio::fs::remove_file(&part).await;
        let _ = self.db.clear_segments(&d.id).await;
        if d.kind != MediaKind::File {
            let tmp = self.config().temp_dir.join(&d.id);
            let _ = tokio::fs::remove_dir_all(tmp).await;
        }
    }

    fn stop(&self, id: &str, reason: u8) -> Option<Arc<JobCtl>> {
        let ctl = self.jobs.lock().unwrap().get(id).cloned()?;
        ctl.reason.store(reason, Ordering::SeqCst);
        ctl.cancel.cancel();
        Some(ctl)
    }

    async fn wait(ctl: Arc<JobCtl>) {
        let mut rx = ctl.done.clone();
        let _ = rx.wait_for(|d| *d).await;
    }

    pub async fn pause(&self, id: &str) -> Result<()> {
        if let Some(ctl) = self.stop(id, STOP_PAUSE) {
            Self::wait(ctl).await;
            return Ok(());
        }
        let mut d = self.db.get_download(id).await?;
        if matches!(d.status, Status::Queued) {
            d.status = Status::Paused;
            self.db.update_download(&d).await?;
            self.emit_changed(&d);
        }
        Ok(())
    }

    pub async fn resume(self: &Arc<Self>, id: &str) -> Result<()> {
        self.start(id).await
    }

    /// Stop and discard partial data. The entry stays in the list (status failed: Cancelled).
    pub async fn cancel(&self, id: &str) -> Result<()> {
        if let Some(ctl) = self.stop(id, STOP_CANCEL) {
            Self::wait(ctl).await;
            return Ok(());
        }
        let mut d = self.db.get_download(id).await?;
        if d.status != Status::Completed {
            self.discard_partial(&d).await;
            d.bytes_done = 0;
            d.status = Status::Failed;
            d.error = Some("Cancelled".into());
            self.db.update_download(&d).await?;
            self.emit_changed(&d);
        }
        Ok(())
    }

    /// Throw away partial data and start again (used after "file changed on server").
    pub async fn restart(self: &Arc<Self>, id: &str) -> Result<()> {
        if let Some(ctl) = self.stop(id, STOP_CANCEL) {
            Self::wait(ctl).await;
        }
        let mut d = self.db.get_download(id).await?;
        self.discard_partial(&d).await;
        d.bytes_done = 0;
        d.etag = None;
        d.last_modified = None;
        d.size = None;
        d.error = None;
        d.retries = 0;
        d.status = Status::Queued;
        self.db.update_download(&d).await?;
        self.start(id).await
    }

    pub async fn remove(&self, id: &str, delete_file: bool) -> Result<()> {
        if let Some(ctl) = self.stop(id, STOP_CANCEL) {
            Self::wait(ctl).await;
        }
        let d = self.db.get_download(id).await?;
        self.discard_partial(&d).await;
        if delete_file && d.status == Status::Completed {
            let p = Path::new(&d.save_dir).join(&d.file_name);
            let _ = tokio::fs::remove_file(p).await;
        }
        self.db.delete_download(id).await?;
        self.headers.lock().unwrap().remove(id);
        self.logs.lock().unwrap().remove(id);
        self.live.lock().unwrap().remove(id);
        self.sink.removed(id);
        Ok(())
    }

    pub async fn pause_all(&self) {
        let ids = self.running_ids();
        for id in ids {
            let _ = self.pause(&id).await;
        }
    }

    /// Persist state of everything running (used on app exit).
    pub async fn shutdown(&self) {
        self.pause_all().await;
    }

    // ---------- helpers used by jobs ----------

    pub(crate) async fn set_status(&self, d: &mut Download, status: Status) -> Result<()> {
        d.status = status;
        self.db.update_download(d).await?;
        self.emit_changed(d);
        Ok(())
    }

    pub(crate) fn emit_changed(&self, d: &Download) {
        self.sink.changed(d);
        let _ = self.notices.send(d.clone());
    }

    pub(crate) fn emit_progress(&self, d: &Download, speed: u64, segments: Option<Vec<Segment>>) {
        self.sink.progress(&ProgressEvent {
            id: d.id.clone(),
            status: d.status,
            bytes_done: d.bytes_done,
            bytes_total: d.size,
            speed_bps: speed,
            eta_sec: speed::eta(d.bytes_done, d.size, speed),
            segments,
            error: d.error.clone(),
        });
    }

    pub(crate) fn record_live(&self, id: &str, segments: Option<&[Segment]>, speed: Option<u64>) {
        let mut live = self.live.lock().unwrap();
        let l = live.entry(id.to_string()).or_default();
        if let Some(s) = segments {
            l.segments = s.to_vec();
        }
        if let Some(sp) = speed {
            l.speed_history.push_back(sp);
            while l.speed_history.len() > 120 {
                l.speed_history.pop_front();
            }
        }
    }

    pub(crate) fn sink(&self) -> &Arc<dyn EventSink> {
        &self.sink
    }
}
