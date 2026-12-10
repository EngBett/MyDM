use std::{
    path::PathBuf,
    sync::{Arc, Mutex, RwLock},
};

use crate::{
    bridge::{pairing::Pairing, RunningBridge},
    engine::Engine,
    queue::QueueManager,
    settings::Settings,
};

pub struct AppState {
    pub engine: Arc<Engine>,
    pub queues: Arc<QueueManager>,
    pub settings: Arc<RwLock<Settings>>,
    pub pairing: Arc<Pairing>,
    pub bridge: Mutex<Option<RunningBridge>>,
    pub bridge_error: Mutex<Option<String>>,
    pub app_data: PathBuf,
}

impl AppState {
    pub fn settings(&self) -> Settings {
        self.settings.read().unwrap().clone()
    }
}
