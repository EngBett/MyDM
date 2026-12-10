//! Queue concurrency, scheduler start and persistence across restart (BUILD_SPEC phase 3).

use std::{sync::Arc, time::Duration};

use chrono::{Duration as ChronoDuration, Local, Timelike};
use mydm_lib::{
    db::Db,
    engine::{Engine, EngineConfig, NullSink},
    model::{NewDownload, Status},
    queue::{QueueManager, Schedule},
    settings::Settings,
};

async fn setup(root: &std::path::Path) -> (Arc<Engine>, Settings) {
    let settings = Settings { default_dir: root.join("dl").display().to_string(), ..Default::default() };
    let db = Db::open(&root.join("mydm.db")).await.unwrap();
    let mut cfg = EngineConfig::from_settings(&settings, root.join("tmp"));
    cfg.min_segment = 256 * 1024;
    (Engine::new(db, cfg, None, Arc::new(NullSink)), settings)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn queue_respects_concurrency_and_survives_restart() {
    let srv = mydm_fixtures::start().await;
    let dir = tempfile::tempdir().unwrap();
    let ids: Vec<String>;
    {
        let (engine, settings) = setup(dir.path()).await;
        let mut queues = engine.db.list_queues().await.unwrap();
        let mut main = queues.remove(0);
        main.max_concurrent = 2;
        engine.db.upsert_queue(&main).await.unwrap();
        let mut v = vec![];
        for _ in 0..4 {
            let r = NewDownload { url: srv.url("/file/slow.bin"), connections: Some(2), start: false, ..Default::default() };
            v.push(engine.add(r, &settings).await.unwrap().id);
        }
        ids = v;
        let qm = QueueManager::new(engine.clone());
        qm.start_queue("main").await.unwrap();
        for _ in 0..10 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            qm.pump().await.unwrap();
            assert!(engine.running_ids().len() <= 2, "more than max_concurrent running");
        }
        assert_eq!(engine.running_ids().len(), 2);
        // Persisted queue membership + order survive restart.
        qm.stop_queue("main").await.unwrap();
        assert!(engine.running_ids().is_empty());
    }
    let (engine, _settings) = setup(dir.path()).await;
    engine.db.recover_interrupted().await.unwrap();
    let q = engine.db.list_queues().await.unwrap().into_iter().find(|q| q.id == "main").unwrap();
    assert_eq!(q.items, ids);
    assert_eq!(q.max_concurrent, 2);
    for id in &ids {
        assert_eq!(engine.get(id).await.unwrap().status, Status::Queued);
    }
    // Resume the queue and let everything finish two at a time.
    let qm = QueueManager::new(engine.clone());
    qm.start_queue("main").await.unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        qm.pump().await.unwrap();
        assert!(engine.running_ids().len() <= 2);
        let list = engine.list().await.unwrap();
        if list.iter().all(|d| d.status == Status::Completed) {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "queue did not finish");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert!(!engine.db.list_queues().await.unwrap()[0].running, "queue stops itself when done");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn scheduler_starts_queue_at_scheduled_minute() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, _) = setup(dir.path()).await;
    let now = Local::now().naive_local();
    let start_at = now + ChronoDuration::minutes(1);
    let mut q = engine.db.list_queues().await.unwrap().remove(0);
    q.schedule = Schedule { enabled: true, start_time: Some(start_at.format("%H:%M").to_string()), ..Default::default() };
    engine.db.upsert_queue(&q).await.unwrap();
    let minute = start_at.with_second(0).unwrap().with_nanosecond(0).unwrap();
    let qm = QueueManager::new(engine.clone());
    let srv = mydm_fixtures::start().await;
    let settings = Settings { default_dir: dir.path().join("dl").display().to_string(), ..Default::default() };
    engine
        .add(NewDownload { url: srv.url("/file/slow.bin"), start: false, ..Default::default() }, &settings)
        .await
        .unwrap();
    // A tick before the start minute does nothing…
    qm.run_schedule(minute - ChronoDuration::seconds(30), minute - ChronoDuration::seconds(1)).await.unwrap();
    assert!(!engine.db.list_queues().await.unwrap()[0].running);
    // …the tick that crosses it starts the queue.
    qm.run_schedule(minute - ChronoDuration::seconds(1), minute).await.unwrap();
    assert!(engine.db.list_queues().await.unwrap()[0].running);
    assert_eq!(engine.running_ids().len(), 1);
    qm.stop_queue("main").await.unwrap();
}
