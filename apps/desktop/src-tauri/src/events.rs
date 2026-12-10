//! Event names + the Tauri implementation of the engine's EventSink.

use std::sync::{Arc, RwLock};

use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

use crate::{
    engine::EventSink,
    model::{Download, ProgressEvent, Status},
    settings::Settings,
};

pub const PROGRESS: &str = "download://progress";
pub const CHANGED: &str = "download://changed";
pub const REMOVED: &str = "download://removed";
pub const QUEUE_FINISHED: &str = "queue://finished";
pub const CAPTURED: &str = "bridge://captured";
pub const CLIPBOARD_URL: &str = "clipboard://url";
pub const OPEN_URL: &str = "app://open-url";
pub const SETTINGS_CHANGED: &str = "settings://changed";

pub struct TauriSink {
    pub app: AppHandle,
    pub settings: Arc<RwLock<Settings>>,
}

impl EventSink for TauriSink {
    fn progress(&self, ev: &ProgressEvent) {
        let _ = self.app.emit(PROGRESS, ev);
    }

    fn changed(&self, d: &Download) {
        let _ = self.app.emit(CHANGED, d);
    }

    fn removed(&self, id: &str) {
        let _ = self.app.emit(REMOVED, id);
    }

    fn finished(&self, d: &Download) {
        let s = self.settings.read().unwrap().clone();
        let (show, title, body) = match d.status {
            Status::Completed => (s.notify_on_complete, "Download complete", d.file_name.clone()),
            _ => (
                s.notify_on_error,
                "Download failed",
                format!("{}: {}", d.file_name, d.error.as_deref().unwrap_or("error")),
            ),
        };
        if show {
            let _ = self.app.notification().builder().title(title).body(body).show();
        }
    }
}
