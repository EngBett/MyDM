//! Engine integration tests against the local fixture server (BUILD_SPEC §2 phase 2).

use std::{collections::BTreeMap, path::Path, sync::Arc, time::Duration};

use mydm_fixtures::{BIG, SMALL};
use mydm_lib::{
    db::Db,
    engine::{Engine, EngineConfig, NullSink},
    model::{Download, NewDownload, Status},
    settings::Settings,
};

struct Ctx {
    _dir: tempfile::TempDir,
    root: std::path::PathBuf,
    settings: Settings,
}

impl Ctx {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let settings = Settings { default_dir: root.join("dl").display().to_string(), ..Default::default() };
        Self { _dir: dir, root, settings }
    }

    async fn engine(&self, tweak: impl FnOnce(&mut EngineConfig)) -> Arc<Engine> {
        let db = Db::open(&self.root.join("mydm.db")).await.unwrap();
        let mut cfg = EngineConfig::from_settings(&self.settings, self.root.join("tmp"));
        cfg.min_segment = 256 * 1024;
        cfg.read_timeout = Duration::from_secs(5);
        tweak(&mut cfg);
        Engine::new(db, cfg, None, Arc::new(NullSink))
    }
}

fn req(url: String) -> NewDownload {
    NewDownload { url, start: true, ..Default::default() }
}

async fn wait_done(engine: &Arc<Engine>, id: &str, secs: u64) -> Download {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(secs);
    loop {
        let d = engine.get(id).await.unwrap();
        if matches!(d.status, Status::Completed | Status::Failed) && !engine.is_running(id) {
            return d;
        }
        if tokio::time::Instant::now() > deadline {
            panic!("timed out; status {:?} bytes {}", d.status, d.bytes_done);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn read_out(d: &Download) -> Vec<u8> {
    std::fs::read(Path::new(&d.save_dir).join(&d.file_name)).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn multi_segment_download_is_byte_identical() {
    let srv = mydm_fixtures::start().await;
    let ctx = Ctx::new();
    let engine = ctx.engine(|_| {}).await;
    let d = engine.add(req(srv.url("/file/big.bin")), &ctx.settings).await.unwrap();
    assert_eq!(d.connections, 8);
    let d = wait_done(&engine, &d.id, 30).await;
    assert_eq!(d.status, Status::Completed, "{:?}", d.error);
    assert_eq!(d.file_name, "big.bin");
    let out = read_out(&d);
    assert_eq!(out.len(), BIG.len());
    assert!(out == BIG.as_ref(), "content differs");
    let details = engine.details(&d.id).await.unwrap();
    assert!(details.log.iter().any(|l| l.contains("segmented: 8 connection(s)")), "{:?}", details.log);
    assert!(!Path::new(&d.save_dir).join("big.bin.mydm-part").exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pause_and_resume_after_restart() {
    let srv = mydm_fixtures::start().await;
    let ctx = Ctx::new();
    let id;
    {
        let engine = ctx.engine(|_| {}).await;
        let mut r = req(srv.url("/file/slow.bin"));
        r.connections = Some(4);
        let d = engine.add(r, &ctx.settings).await.unwrap();
        id = d.id.clone();
        // wait for some progress (slow.bin ≈ 256 KiB/s per connection)
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        loop {
            let det = engine.details(&id).await.unwrap();
            let done: u64 = det.segments.iter().map(|s| s.done).sum();
            if done > 300 * 1024 {
                break;
            }
            assert!(tokio::time::Instant::now() < deadline, "no progress");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        engine.pause(&id).await.unwrap();
        let d = engine.get(&id).await.unwrap();
        assert_eq!(d.status, Status::Paused);
        assert!(d.bytes_done > 0 && d.bytes_done < SMALL.len() as u64);
        // "App restart": the engine (and its in-memory state) is dropped here.
    }
    let engine = ctx.engine(|_| {}).await;
    engine.db.recover_interrupted().await.unwrap();
    let before = engine.get(&id).await.unwrap().bytes_done;
    let requests_before = srv.request_count();
    engine.resume(&id).await.unwrap();
    let d = wait_done(&engine, &id, 30).await;
    assert_eq!(d.status, Status::Completed, "{:?}", d.error);
    assert!(read_out(&d) == SMALL.as_ref());
    assert!(before > 0);
    assert!(srv.request_count() > requests_before);
    let log = engine.details(&id).await.unwrap().log;
    assert!(log.iter().any(|l| l.contains("resuming at")), "{log:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn server_without_ranges_still_downloads() {
    let srv = mydm_fixtures::start().await;
    let ctx = Ctx::new();
    let engine = ctx.engine(|_| {}).await;
    for path in ["/file/norange.bin", "/file/nolength.bin"] {
        let d = engine.add(req(srv.url(path)), &ctx.settings).await.unwrap();
        let d = wait_done(&engine, &d.id, 30).await;
        assert_eq!(d.status, Status::Completed, "{path}: {:?}", d.error);
        assert!(!d.resumable);
        assert!(read_out(&d) == SMALL.as_ref(), "{path}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn flaky_server_recovers_via_retry() {
    let srv = mydm_fixtures::start().await;
    let ctx = Ctx::new();
    let engine = ctx
        .engine(|c| {
            c.max_retries = 8;
        })
        .await;
    let d = engine.add(req(srv.url("/file/flaky.bin")), &ctx.settings).await.unwrap();
    let d = wait_done(&engine, &d.id, 60).await;
    assert_eq!(d.status, Status::Completed, "{:?}", d.error);
    assert!(read_out(&d) == BIG.as_ref());
    assert!(d.retries > 0, "expected the flaky server to force retries");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn global_speed_limit_is_within_ten_percent() {
    let srv = mydm_fixtures::start().await;
    let ctx = Ctx::new();
    let engine = ctx.engine(|_| {}).await;
    let limit = 4 * 1024 * 1024u64;
    engine.set_global_limit(Some(limit));
    let t = std::time::Instant::now();
    let d = engine.add(req(srv.url("/file/big.bin")), &ctx.settings).await.unwrap();
    let d = wait_done(&engine, &d.id, 30).await;
    let secs = t.elapsed().as_secs_f64();
    assert_eq!(d.status, Status::Completed);
    let observed = BIG.len() as f64 / secs;
    let ratio = observed / limit as f64;
    assert!((0.9..=1.1).contains(&ratio), "observed {observed:.0} B/s vs limit {limit} (ratio {ratio:.3}, {secs:.2}s)");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn per_download_speed_limit() {
    let srv = mydm_fixtures::start().await;
    let ctx = Ctx::new();
    let engine = ctx.engine(|_| {}).await;
    let mut r = req(srv.url("/file/big.bin"));
    r.start = false;
    let d = engine.add(r, &ctx.settings).await.unwrap();
    engine.set_download_limit(&d.id, Some(1024 * 1024)).await.unwrap();
    let t = std::time::Instant::now();
    engine.start(&d.id).await.unwrap();
    tokio::time::sleep(Duration::from_secs(2)).await;
    engine.pause(&d.id).await.unwrap();
    let done = engine.get(&d.id).await.unwrap().bytes_done as f64;
    let rate = done / t.elapsed().as_secs_f64();
    assert!(rate < 1.25 * 1024.0 * 1024.0, "rate {rate}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cookie_required_uses_captured_headers() {
    let srv = mydm_fixtures::start().await;
    let ctx = Ctx::new();
    let engine = ctx.engine(|c| c.max_retries = 1).await;
    let d = engine.add(req(srv.url("/file/cookie-required.bin")), &ctx.settings).await.unwrap();
    let d = wait_done(&engine, &d.id, 20).await;
    assert_eq!(d.status, Status::Failed);
    assert!(d.error.unwrap().contains("403"));

    let mut r = req(srv.url("/file/cookie-required.bin"));
    r.headers = BTreeMap::from([("Cookie".into(), "other=1; session=letmein".into())]);
    let d = engine.add(r, &ctx.settings).await.unwrap();
    assert!(d.had_headers);
    let d = wait_done(&engine, &d.id, 20).await;
    assert_eq!(d.status, Status::Completed, "{:?}", d.error);
    assert!(read_out(&d) == SMALL.as_ref());
    // headers are never persisted
    let details = engine.details(&d.id).await.unwrap();
    assert!(details.headers.iter().all(|(k, v)| !k.eq_ignore_ascii_case("cookie") || v.starts_with("<redacted")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn resume_detects_changed_remote_file() {
    let srv = mydm_fixtures::start().await;
    let ctx = Ctx::new();
    let engine = ctx.engine(|_| {}).await;
    let mut r = req(srv.url("/file/changes.bin"));
    r.start = false;
    let d = engine.add(r, &ctx.settings).await.unwrap();
    assert_eq!(d.etag.as_deref(), Some("\"changes-v1\""));
    // Simulate an interrupted download: part file + saved progress.
    let part = Path::new(&d.save_dir).join(format!("{}.mydm-part", d.file_name));
    std::fs::write(&part, vec![0u8; SMALL.len()]).unwrap();
    let seg = mydm_lib::model::Segment { start: 0, end: SMALL.len() as u64 - 1, done: 4096 };
    engine.db.save_segments(&d.id, &[seg]).await.unwrap();
    // The server's file changes.
    reqwest::Client::new().post(srv.url("/control/changes/bump")).send().await.unwrap();
    engine.resume(&d.id).await.unwrap();
    let done = wait_done(&engine, &d.id, 20).await;
    assert_eq!(done.status, Status::Failed);
    assert!(done.error.unwrap().contains("changed on the server"));
    // Restart downloads the new version.
    engine.restart(&d.id).await.unwrap();
    let done = wait_done(&engine, &d.id, 20).await;
    assert_eq!(done.status, Status::Completed, "{:?}", done.error);
    assert_eq!(read_out(&done), mydm_fixtures::make_data(SMALL.len(), 2));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn retry_after_503_and_misc_servers() {
    let srv = mydm_fixtures::start().await;
    let ctx = Ctx::new();
    let engine = ctx.engine(|_| {}).await;

    let d = engine.add(req(srv.url("/file/busy.bin")), &ctx.settings).await.unwrap();
    let d = wait_done(&engine, &d.id, 30).await;
    assert_eq!(d.status, Status::Completed, "{:?}", d.error);
    assert!(d.retries >= 1);

    let d = engine.add(req(srv.url("/file/disposition")), &ctx.settings).await.unwrap();
    assert_eq!(d.file_name, "report final.pdf");
    let d = wait_done(&engine, &d.id, 30).await;
    assert_eq!(d.status, Status::Completed);

    let d = engine.add(req(srv.url("/file/redirect")), &ctx.settings).await.unwrap();
    let d = wait_done(&engine, &d.id, 30).await;
    assert_eq!(d.file_name, "big.bin");
    assert!(read_out(&d) == BIG.as_ref());

    let d = engine.add(req(srv.url("/file/head-refused.bin")), &ctx.settings).await.unwrap();
    let d = wait_done(&engine, &d.id, 30).await;
    assert_eq!(d.status, Status::Completed);
    assert!(d.resumable);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn name_collisions_and_cancel() {
    let srv = mydm_fixtures::start().await;
    let ctx = Ctx::new();
    let engine = ctx.engine(|_| {}).await;
    let a = engine.add(req(srv.url("/file/big.bin")), &ctx.settings).await.unwrap();
    let a = wait_done(&engine, &a.id, 30).await;
    let b = engine.add(req(srv.url("/file/big.bin")), &ctx.settings).await.unwrap();
    let b = wait_done(&engine, &b.id, 30).await;
    assert_eq!(a.file_name, "big.bin");
    assert_eq!(b.file_name, "big (1).bin");

    let mut r = req(srv.url("/file/slow.bin"));
    r.connections = Some(2);
    let c = engine.add(r, &ctx.settings).await.unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    engine.cancel(&c.id).await.unwrap();
    let c = engine.get(&c.id).await.unwrap();
    assert_eq!(c.status, Status::Failed);
    assert_eq!(c.error.as_deref(), Some("Cancelled"));
    assert!(!Path::new(&c.save_dir).join(format!("{}.mydm-part", c.file_name)).exists());

    engine.remove(&b.id, true).await.unwrap();
    assert!(!Path::new(&b.save_dir).join(&b.file_name).exists());
    assert!(engine.get(&b.id).await.is_err());
}
