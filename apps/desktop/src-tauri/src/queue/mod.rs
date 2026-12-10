//! Download queues with per-queue concurrency and a time-of-day scheduler.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use chrono::{Datelike, Local, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};
use specta::Type;
use tokio::sync::Notify;

use crate::{
    engine::Engine,
    error::Result,
    model::Status,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "lowercase")]
pub enum OnComplete {
    #[default]
    None,
    Shutdown,
    Sleep,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Schedule {
    pub enabled: bool,
    /// "HH:MM" local time
    pub start_time: Option<String>,
    pub stop_time: Option<String>,
    /// 0 = Monday … 6 = Sunday. Empty = every day.
    pub days: Vec<u8>,
    pub on_complete: OnComplete,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Queue {
    pub id: String,
    pub name: String,
    pub max_concurrent: u32,
    pub schedule: Schedule,
    pub running: bool,
    pub position: u32,
    /// Download ids in order.
    pub items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchedAction {
    Start(String),
    Stop(String),
}

fn parse_hm(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M").ok()
}

/// Did `time` (on an allowed day) occur in the half-open window `(from, to]`?
fn crossed(time: NaiveTime, days: &[u8], from: NaiveDateTime, to: NaiveDateTime) -> bool {
    if to <= from {
        return false;
    }
    let mut day = from.date();
    while day <= to.date() {
        let at = day.and_time(time);
        let wd = day.weekday().num_days_from_monday() as u8;
        if at > from && at <= to && (days.is_empty() || days.contains(&wd)) {
            return true;
        }
        day = day.succ_opt().unwrap();
    }
    false
}

/// Scheduler actions due between two checks. Pure, so it's tested with fake clocks.
pub fn due_actions(queues: &[Queue], from: NaiveDateTime, to: NaiveDateTime) -> Vec<SchedAction> {
    let mut out = vec![];
    for q in queues.iter().filter(|q| q.schedule.enabled) {
        if let Some(t) = q.schedule.start_time.as_deref().and_then(parse_hm) {
            if crossed(t, &q.schedule.days, from, to) {
                out.push(SchedAction::Start(q.id.clone()));
            }
        }
        if let Some(t) = q.schedule.stop_time.as_deref().and_then(parse_hm) {
            if crossed(t, &q.schedule.days, from, to) {
                out.push(SchedAction::Stop(q.id.clone()));
            }
        }
    }
    out
}

pub type FinishedHook = Arc<dyn Fn(&Queue) + Send + Sync>;

pub struct QueueManager {
    engine: Arc<Engine>,
    wake: Notify,
    /// Queue ids that started at least one item since they were started.
    worked: Mutex<HashMap<String, bool>>,
    on_finished: Mutex<Option<FinishedHook>>,
}

impl QueueManager {
    pub fn new(engine: Arc<Engine>) -> Arc<Self> {
        Arc::new(Self { engine, wake: Notify::new(), worked: Mutex::new(HashMap::new()), on_finished: Mutex::new(None) })
    }

    pub fn on_finished(&self, f: FinishedHook) {
        *self.on_finished.lock().unwrap() = Some(f);
    }

    pub fn poke(&self) {
        self.wake.notify_one();
    }

    /// Run the pump + scheduler loop forever.
    pub fn spawn(self: &Arc<Self>) {
        let me = self.clone();
        tokio::spawn(async move {
            let mut rx = me.engine.subscribe();
            let mut tick = tokio::time::interval(Duration::from_secs(1));
            let mut last_check = Local::now().naive_local();
            loop {
                tokio::select! {
                    _ = rx.recv() => {}
                    _ = me.wake.notified() => {}
                    _ = tick.tick() => {
                        let now = Local::now().naive_local();
                        if let Err(e) = me.run_schedule(last_check, now).await {
                            tracing::warn!("scheduler: {e}");
                        }
                        last_check = now;
                    }
                }
                if let Err(e) = me.pump().await {
                    tracing::warn!("queue pump: {e}");
                }
            }
        });
    }

    pub async fn run_schedule(&self, from: NaiveDateTime, to: NaiveDateTime) -> Result<()> {
        let queues = self.engine.db.list_queues().await?;
        for a in due_actions(&queues, from, to) {
            match a {
                SchedAction::Start(id) => {
                    tracing::info!("schedule: starting queue {id}");
                    self.start_queue(&id).await?
                }
                SchedAction::Stop(id) => {
                    tracing::info!("schedule: stopping queue {id}");
                    self.stop_queue(&id).await?
                }
            }
        }
        Ok(())
    }

    pub async fn start_queue(&self, id: &str) -> Result<()> {
        let queues = self.engine.db.list_queues().await?;
        if let Some(q) = queues.iter().find(|q| q.id == id) {
            for item in &q.items {
                let mut d = self.engine.db.get_download(item).await?;
                if d.status == Status::Paused {
                    d.status = Status::Queued;
                    self.engine.db.update_download(&d).await?;
                    self.engine.emit_changed(&d);
                }
            }
        }
        self.engine.db.set_queue_running(id, true).await?;
        self.worked.lock().unwrap().insert(id.to_string(), false);
        self.pump().await
    }

    pub async fn stop_queue(&self, id: &str) -> Result<()> {
        self.engine.db.set_queue_running(id, false).await?;
        self.worked.lock().unwrap().remove(id);
        let queues = self.engine.db.list_queues().await?;
        if let Some(q) = queues.iter().find(|q| q.id == id) {
            for item in &q.items {
                if self.engine.is_running(item) {
                    self.engine.pause(item).await?;
                    // Back to "queued" so the next start picks it up again.
                    let mut d = self.engine.db.get_download(item).await?;
                    d.status = Status::Queued;
                    self.engine.db.update_download(&d).await?;
                    self.engine.emit_changed(&d);
                }
            }
        }
        Ok(())
    }

    /// Start queued items in running queues, up to each queue's concurrency.
    pub async fn pump(&self) -> Result<()> {
        let queues = self.engine.db.list_queues().await?;
        let downloads: HashMap<String, crate::model::Download> =
            self.engine.db.list_downloads().await?.into_iter().map(|d| (d.id.clone(), d)).collect();
        for q in queues.iter().filter(|q| q.running) {
            let active = q
                .items
                .iter()
                .filter(|i| self.engine.is_running(i) || downloads.get(*i).is_some_and(|d| d.status.is_active()))
                .count() as u32;
            let waiting: Vec<&String> = q
                .items
                .iter()
                .filter(|i| !self.engine.is_running(i) && downloads.get(*i).is_some_and(|d| d.status == Status::Queued))
                .collect();
            if active == 0 && waiting.is_empty() {
                let worked = self.worked.lock().unwrap().remove(&q.id).unwrap_or(false);
                self.engine.db.set_queue_running(&q.id, false).await?;
                if worked {
                    tracing::info!("queue {} finished", q.name);
                    let hook = self.on_finished.lock().unwrap().clone();
                    if let Some(h) = hook {
                        h(q);
                    }
                }
                continue;
            }
            let slots = q.max_concurrent.saturating_sub(active) as usize;
            for id in waiting.into_iter().take(slots) {
                self.engine.start(id).await?;
                self.worked.lock().unwrap().insert(q.id.clone(), true);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn q(start: &str, stop: Option<&str>, days: Vec<u8>) -> Queue {
        Queue {
            id: "q".into(),
            name: "Q".into(),
            max_concurrent: 1,
            schedule: Schedule {
                enabled: true,
                start_time: Some(start.into()),
                stop_time: stop.map(Into::into),
                days,
                on_complete: OnComplete::None,
            },
            running: false,
            position: 0,
            items: vec![],
        }
    }

    fn at(d: u32, h: u32, m: u32, s: u32) -> NaiveDateTime {
        // 2026-12-07 is a Monday
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap().and_hms_opt(h, m, s).unwrap()
    }

    #[test]
    fn fires_once_when_crossing_start() {
        let qs = [q("10:31", Some("10:32"), vec![])];
        assert!(due_actions(&qs, at(7, 10, 30, 0), at(7, 10, 30, 59)).is_empty());
        assert_eq!(due_actions(&qs, at(7, 10, 30, 59), at(7, 10, 31, 0)), vec![SchedAction::Start("q".into())]);
        assert!(due_actions(&qs, at(7, 10, 31, 0), at(7, 10, 31, 1)).is_empty());
        assert_eq!(due_actions(&qs, at(7, 10, 31, 59), at(7, 10, 32, 0)), vec![SchedAction::Stop("q".into())]);
    }

    #[test]
    fn respects_days_and_midnight() {
        let qs = [q("00:00", None, vec![1])]; // Tuesday only
        assert!(due_actions(&qs, at(7, 23, 59, 59), at(8, 0, 0, 1)).len() == 1);
        assert!(due_actions(&qs, at(8, 23, 59, 59), at(9, 0, 0, 1)).is_empty());
        let mut off = q("10:00", None, vec![]);
        off.schedule.enabled = false;
        assert!(due_actions(&[off], at(7, 9, 0, 0), at(7, 11, 0, 0)).is_empty());
    }

    #[test]
    fn time_parse() {
        assert!(parse_hm("7:05").is_some());
        assert!(parse_hm("25:00").is_none());
    }
}
