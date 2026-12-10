//! Running a plain HTTP(S) file download.

use std::{
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use bytes::Bytes;
use futures_util::StreamExt;
use reqwest::{header::RANGE, StatusCode};
use sha2::{Digest, Sha256};
use tokio::{io::AsyncWriteExt, task::JoinSet};
use tokio_util::sync::CancellationToken;

use super::{
    http::{backoff, header_map, retry_after, retryable_status},
    segments::SegTable,
    speed::SpeedMeter,
    Engine, JobCtl,
};
use crate::{
    error::{Error, Result},
    model::{Download, Status},
    util::{fsx, now_ms},
};

const PIECE: usize = 64 * 1024;

/// A failed attempt, with whether it's worth retrying.
struct Attempt {
    err: Error,
    retryable: bool,
    wait: Option<Duration>,
}

impl Attempt {
    fn retry(err: Error) -> Self {
        Self { err, retryable: true, wait: None }
    }
    fn fatal(err: Error) -> Self {
        Self { err, retryable: false, wait: None }
    }
}

enum Source {
    Table(Arc<Mutex<SegTable>>),
    Counter(Arc<AtomicU64>),
}

impl Source {
    fn bytes(&self) -> u64 {
        match self {
            Source::Table(t) => t.lock().unwrap().bytes_done(),
            Source::Counter(c) => c.load(Ordering::Relaxed),
        }
    }
    fn segments(&self) -> Option<Vec<crate::model::Segment>> {
        match self {
            Source::Table(t) => Some(t.lock().unwrap().snapshot()),
            Source::Counter(_) => None,
        }
    }
}

impl Engine {
    pub(crate) async fn run_file(self: &Arc<Self>, d: &mut Download, ctl: &JobCtl) -> Result<()> {
        self.set_status(d, Status::Probing).await?;
        let headers = self.headers_of(&d.id);
        if d.had_headers && headers.is_empty() {
            self.log(&d.id, "captured browser headers are not available after restart; trying without them");
        }
        let client = self.client();
        let p = tokio::select! {
            r = super::probe::probe(&client, &d.url, &headers) => r?,
            _ = ctl.cancel.cancelled() => return Err(Error::Cancelled),
        };
        self.log(
            &d.id,
            format!(
                "probe: size={} ranges={} type={}",
                p.size.map_or("unknown".into(), |s| s.to_string()),
                p.resumable,
                p.mime.as_deref().unwrap_or("?")
            ),
        );

        let dir = PathBuf::from(&d.save_dir);
        tokio::fs::create_dir_all(&dir).await?;
        let part = fsx::part_path(&dir, &d.file_name);
        let mut saved = self.db.load_segments(&d.id).await?;
        let part_exists = part.exists();
        if !part_exists {
            saved.clear();
            d.bytes_done = 0;
        }
        let resuming = part_exists && (d.bytes_done > 0 || !saved.is_empty());
        if resuming {
            let differs = |a: &Option<String>, b: &Option<String>| a.is_some() && b.is_some() && a != b;
            let changed = differs(&d.etag, &p.etag)
                || differs(&d.last_modified, &p.last_modified)
                || (d.size.is_some() && p.size.is_some() && d.size != p.size);
            if changed {
                self.log(&d.id, "remote file changed since last attempt (ETag/Last-Modified/size)");
                return Err(Error::RemoteChanged);
            }
            self.log(&d.id, format!("resuming at {} bytes", d.bytes_done));
        }
        d.final_url = Some(p.final_url.clone());
        d.size = p.size;
        d.resumable = p.resumable;
        d.etag = p.etag.clone();
        d.last_modified = p.last_modified.clone();
        d.mime = p.mime.clone().or(d.mime.take());
        self.set_status(d, Status::Downloading).await?;

        match (d.resumable, d.size) {
            (true, Some(size)) => self.run_segmented(d, size, saved, &part, ctl).await?,
            _ => self.run_stream(d, &part, ctl).await?,
        }
        self.finalize(d, &part).await
    }

    async fn run_segmented(
        self: &Arc<Self>,
        d: &mut Download,
        size: u64,
        saved: Vec<crate::model::Segment>,
        part: &Path,
        ctl: &JobCtl,
    ) -> Result<()> {
        let cfg = self.config();
        let table = {
            let t = SegTable::from_saved(saved, cfg.min_segment);
            if !t.segs.is_empty() && t.covers(size) {
                t
            } else {
                SegTable::plan(size, d.connections, cfg.min_segment)
            }
        };
        self.log(&d.id, format!("segmented: {} connection(s), {} segment(s)", d.connections, table.segs.len()));
        let table = Arc::new(Mutex::new(table));
        let file = {
            let f = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(part)?;
            if f.metadata()?.len() != size {
                f.set_len(size)?; // pre-allocate
            }
            Arc::new(f)
        };

        let workers_token = ctl.cancel.child_token();
        let ticker_token = CancellationToken::new();
        let ticker = tokio::spawn(progress_loop(
            self.clone(),
            d.clone(),
            Source::Table(table.clone()),
            ticker_token.clone(),
        ));

        let mut set = JoinSet::new();
        for _ in 0..d.connections.max(1) {
            let w = Worker {
                engine: self.clone(),
                id: d.id.clone(),
                url: d.url.clone(),
                headers: header_map(&self.headers_of(&d.id)),
                table: table.clone(),
                file: file.clone(),
                cancel: workers_token.clone(),
                dl_limiter: ctl.limiter.get(),
                max_retries: cfg.max_retries,
                read_timeout: cfg.read_timeout,
            };
            set.spawn(async move { w.run().await });
        }
        let mut first_err: Option<Error> = None;
        while let Some(r) = set.join_next().await {
            let r = r.unwrap_or_else(|e| Err(Error::Other(format!("worker panicked: {e}"))));
            if let Err(e) = r {
                if first_err.is_none() {
                    if !matches!(e, Error::Cancelled) {
                        self.log(&d.id, format!("connection failed permanently: {e}"));
                    }
                    first_err = Some(e);
                    workers_token.cancel();
                }
            }
        }
        ticker_token.cancel();
        let _ = ticker.await;
        file.sync_all().ok();
        let snapshot = table.lock().unwrap().snapshot();
        d.bytes_done = table.lock().unwrap().bytes_done();
        // Workers count retries directly in the DB; don't overwrite that with our stale copy.
        if let Ok(cur) = self.db.get_download(&d.id).await {
            d.retries = d.retries.max(cur.retries);
        }
        self.db.save_segments(&d.id, &snapshot).await?;
        self.record_live(&d.id, Some(&snapshot), None);

        if ctl.cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        if let Some(e) = first_err {
            return Err(e);
        }
        if !table.lock().unwrap().all_complete() {
            return Err(Error::Other("download incomplete".into()));
        }
        Ok(())
    }

    /// Single connection, no ranges (or unknown size): always restarts from byte 0.
    async fn run_stream(self: &Arc<Self>, d: &mut Download, part: &Path, ctl: &JobCtl) -> Result<()> {
        let cfg = self.config();
        self.log(&d.id, "single connection (server doesn't support ranges or size unknown)");
        let counter = Arc::new(AtomicU64::new(0));
        let ticker_token = CancellationToken::new();
        let ticker =
            tokio::spawn(progress_loop(self.clone(), d.clone(), Source::Counter(counter.clone()), ticker_token.clone()));
        let hm = header_map(&self.headers_of(&d.id));
        let mut attempt = 0u32;
        let res = loop {
            counter.store(0, Ordering::Relaxed);
            match self.stream_once(&d.url, &hm, part, &counter, ctl, cfg.read_timeout).await {
                Ok(()) => break Ok(()),
                Err(a) if !a.retryable || matches!(a.err, Error::Cancelled) => break Err(a.err),
                Err(a) => {
                    attempt += 1;
                    if attempt > cfg.max_retries {
                        break Err(a.err);
                    }
                    d.retries += 1;
                    self.log(&d.id, format!("retry {attempt}/{}: {}", cfg.max_retries, a.err));
                    let wait = a.wait.unwrap_or_else(|| backoff(attempt - 1));
                    tokio::select! {
                        _ = tokio::time::sleep(wait) => {}
                        _ = ctl.cancel.cancelled() => break Err(Error::Cancelled),
                    }
                }
            }
        };
        ticker_token.cancel();
        let _ = ticker.await;
        res?;
        let n = counter.load(Ordering::Relaxed);
        d.bytes_done = n;
        d.size = Some(n);
        Ok(())
    }

    async fn stream_once(
        &self,
        url: &str,
        hm: &reqwest::header::HeaderMap,
        part: &Path,
        counter: &AtomicU64,
        ctl: &JobCtl,
        read_timeout: Duration,
    ) -> std::result::Result<(), Attempt> {
        let resp = tokio::select! {
            r = self.client().get(url).headers(hm.clone()).send() => r.map_err(|e| Attempt::retry(e.into()))?,
            _ = ctl.cancel.cancelled() => return Err(Attempt::fatal(Error::Cancelled)),
        };
        check_status(&resp)?;
        let mut file = tokio::fs::File::create(part).await.map_err(|e| Attempt::fatal(e.into()))?;
        let mut stream = resp.bytes_stream();
        let dl_limiter = ctl.limiter.get();
        loop {
            let next = tokio::select! {
                n = tokio::time::timeout(read_timeout, stream.next()) => n,
                _ = ctl.cancel.cancelled() => return Err(Attempt::fatal(Error::Cancelled)),
            };
            let chunk = match next {
                Err(_) => return Err(Attempt::retry(Error::Network("read timed out".into()))),
                Ok(None) => break,
                Ok(Some(Err(e))) => return Err(Attempt::retry(e.into())),
                Ok(Some(Ok(b))) => b,
            };
            for piece in chunk.chunks(PIECE) {
                tokio::select! {
                    _ = take_limits(self.global_limiter(), dl_limiter.clone(), piece.len()) => {}
                    _ = ctl.cancel.cancelled() => return Err(Attempt::fatal(Error::Cancelled)),
                }
                file.write_all(piece).await.map_err(|e| Attempt::fatal(e.into()))?;
                counter.fetch_add(piece.len() as u64, Ordering::Relaxed);
            }
        }
        file.flush().await.map_err(|e| Attempt::fatal(e.into()))?;
        file.sync_all().await.ok();
        Ok(())
    }

    async fn finalize(&self, d: &mut Download, part: &Path) -> Result<()> {
        let dir = PathBuf::from(&d.save_dir);
        let target = fsx::unique_path(&dir, &d.file_name);
        tokio::fs::rename(part, &target).await?;
        d.file_name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if self.config().verify_sha256 {
            let t = target.clone();
            d.sha256 = tokio::task::spawn_blocking(move || sha256_file(&t)).await.ok().and_then(|r| r.ok());
        }
        let len = tokio::fs::metadata(&target).await.map(|m| m.len()).unwrap_or(d.bytes_done);
        d.bytes_done = len;
        d.size = Some(len);
        d.status = Status::Completed;
        d.completed_at = Some(now_ms());
        d.error = None;
        self.db.update_download(d).await?;
        self.db.clear_segments(&d.id).await?;
        self.log(&d.id, format!("saved as {}", target.display()));
        Ok(())
    }
}

pub fn sha256_file(p: &Path) -> std::io::Result<String> {
    let mut f = File::open(p)?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(hex::encode(h.finalize()))
}

fn check_status(resp: &reqwest::Response) -> std::result::Result<(), Attempt> {
    let s = resp.status();
    if s.is_success() {
        return Ok(());
    }
    let err = Error::Http { status: s.as_u16(), message: s.canonical_reason().unwrap_or("").into() };
    Err(Attempt { err, retryable: retryable_status(s.as_u16()), wait: retry_after(resp.headers()) })
}

async fn take_limits(
    global: Option<Arc<super::limiter::Limiter>>,
    local: Option<Arc<super::limiter::Limiter>>,
    n: usize,
) {
    if let Some(g) = global {
        g.take(n).await;
    }
    if let Some(l) = local {
        l.take(n).await;
    }
}

async fn progress_loop(engine: Arc<Engine>, mut d: Download, src: Source, stop: CancellationToken) {
    let mut meter = SpeedMeter::new(src.bytes());
    let mut tick = tokio::time::interval(Duration::from_millis(250));
    let mut n: u64 = 0;
    loop {
        tokio::select! {
            _ = tick.tick() => {}
            _ = stop.cancelled() => break,
        }
        n += 1;
        d.bytes_done = src.bytes();
        let speed = meter.sample(d.bytes_done);
        let segs = src.segments();
        let every_second = n.is_multiple_of(4);
        engine.record_live(&d.id, segs.as_deref(), every_second.then_some(speed));
        engine.emit_progress(&d, speed, segs.clone());
        if every_second {
            // Persist offsets at most once per second.
            if let Some(s) = &segs {
                if let Err(e) = engine.db.save_segments(&d.id, s).await {
                    tracing::warn!("save segments: {e}");
                }
            }
        }
    }
}

struct Worker {
    engine: Arc<Engine>,
    id: String,
    url: String,
    headers: reqwest::header::HeaderMap,
    table: Arc<Mutex<SegTable>>,
    file: Arc<File>,
    cancel: CancellationToken,
    dl_limiter: Option<Arc<super::limiter::Limiter>>,
    max_retries: u32,
    read_timeout: Duration,
}

impl Worker {
    async fn run(self) -> Result<()> {
        loop {
            let Some(idx) = self.table.lock().unwrap().claim() else { return Ok(()) };
            let r = self.segment(idx).await;
            self.table.lock().unwrap().release(idx);
            r?;
        }
    }

    fn remaining(&self, idx: usize) -> u64 {
        self.table.lock().unwrap().segs[idx].seg.remaining()
    }

    async fn segment(&self, idx: usize) -> Result<()> {
        let mut attempt = 0u32;
        loop {
            if self.cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let before = self.remaining(idx);
            if before == 0 {
                return Ok(());
            }
            let res = self.fetch(idx).await;
            let after = self.remaining(idx);
            let err = match res {
                Ok(()) if after == 0 => return Ok(()),
                Ok(()) => Attempt::retry(Error::Network("connection closed early".into())),
                Err(a) => a,
            };
            if matches!(err.err, Error::Cancelled) {
                return Err(Error::Cancelled);
            }
            if !err.retryable {
                return Err(err.err);
            }
            if after < before {
                attempt = 0; // made progress: the budget is per stall, not per segment lifetime
            }
            attempt += 1;
            if attempt > self.max_retries {
                return Err(err.err);
            }
            self.engine.log(&self.id, format!("segment {idx}: retry {attempt}/{} after: {}", self.max_retries, err.err));
            let _ = self.bump_retries().await;
            let wait = err.wait.unwrap_or_else(|| backoff(attempt - 1));
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = self.cancel.cancelled() => return Err(Error::Cancelled),
            }
        }
    }

    async fn bump_retries(&self) -> Result<()> {
        let mut d = self.engine.db.get_download(&self.id).await?;
        d.retries += 1;
        self.engine.db.update_download(&d).await
    }

    async fn fetch(&self, idx: usize) -> std::result::Result<(), Attempt> {
        let (pos, rem) = self.table.lock().unwrap().writable(idx, u64::MAX);
        if rem == 0 {
            return Ok(());
        }
        let end = pos + rem - 1;
        let req = self.engine.client().get(&self.url).headers(self.headers.clone()).header(RANGE, format!("bytes={pos}-{end}"));
        let resp = tokio::select! {
            r = req.send() => r.map_err(|e| Attempt::retry(e.into()))?,
            _ = self.cancel.cancelled() => return Err(Attempt::fatal(Error::Cancelled)),
        };
        check_status(&resp)?;
        if resp.status() != StatusCode::PARTIAL_CONTENT && pos > 0 {
            return Err(Attempt::fatal(Error::Other("server stopped honouring byte ranges".into())));
        }
        let mut stream = resp.bytes_stream();
        loop {
            let next = tokio::select! {
                n = tokio::time::timeout(self.read_timeout, stream.next()) => n,
                _ = self.cancel.cancelled() => return Err(Attempt::fatal(Error::Cancelled)),
            };
            let chunk: Bytes = match next {
                Err(_) => return Err(Attempt::retry(Error::Network("read timed out".into()))),
                Ok(None) => return Ok(()),
                Ok(Some(Err(e))) => return Err(Attempt::retry(e.into())),
                Ok(Some(Ok(b))) => b,
            };
            let mut off = 0;
            while off < chunk.len() {
                let piece = chunk.slice(off..(off + PIECE).min(chunk.len()));
                tokio::select! {
                    _ = take_limits(self.engine.global_limiter(), self.dl_limiter.clone(), piece.len()) => {}
                    _ = self.cancel.cancelled() => return Err(Attempt::fatal(Error::Cancelled)),
                }
                let (wpos, n) = self.table.lock().unwrap().writable(idx, piece.len() as u64);
                if n == 0 {
                    return Ok(()); // segment was shortened by a split, or is finished
                }
                let file = self.file.clone();
                let data = piece.slice(..n as usize);
                tokio::task::spawn_blocking(move || fsx::write_all_at(&file, &data, wpos))
                    .await
                    .map_err(|e| Attempt::fatal(Error::Other(e.to_string())))?
                    .map_err(|e| Attempt::fatal(e.into()))?;
                self.table.lock().unwrap().advance(idx, n);
                if (n as usize) < piece.len() {
                    return Ok(());
                }
                off += piece.len();
            }
        }
    }
}
