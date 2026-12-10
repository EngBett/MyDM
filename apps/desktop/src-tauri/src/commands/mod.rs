//! `#[tauri::command]` handlers (typed for the frontend via tauri-specta).

use std::path::Path;

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    engine::EngineConfig,
    error::{CommandError, Error},
    events,
    media::{self, tools::ToolInfo, ytdlp::ResolveResponse},
    model::{Download, DownloadDetails, MediaKind, NewDownload, ProbeResult, Status},
    queue::Queue,
    settings::Settings,
    state::AppState,
};

type CmdResult<T> = Result<T, CommandError>;

fn ok<T>(r: crate::error::Result<T>) -> CmdResult<T> {
    r.map_err(CommandError::from)
}

#[tauri::command]
pub async fn probe_url(state: State<'_, AppState>, url: String) -> CmdResult<ProbeResult> {
    ok(state.engine.probe(url.trim(), &Default::default()).await)
}

#[tauri::command]
pub async fn add_download(state: State<'_, AppState>, req: NewDownload) -> CmdResult<Download> {
    let settings = state.settings();
    let d = ok(state.engine.add(req, &settings).await)?;
    state.queues.poke();
    Ok(d)
}

#[tauri::command]
pub async fn pause(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    ok(state.engine.pause(&id).await)
}

#[tauri::command]
pub async fn resume(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    ok(state.engine.resume(&id).await)
}

#[tauri::command]
pub async fn cancel(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    ok(state.engine.cancel(&id).await)
}

#[tauri::command]
pub async fn restart_download(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    ok(state.engine.restart(&id).await)
}

#[tauri::command]
pub async fn remove(state: State<'_, AppState>, id: String, delete_file: bool) -> CmdResult<()> {
    ok(state.engine.remove(&id, delete_file).await)
}

#[tauri::command]
pub async fn list_downloads(state: State<'_, AppState>) -> CmdResult<Vec<Download>> {
    ok(state.engine.list().await)
}

#[tauri::command]
pub async fn get_download(state: State<'_, AppState>, id: String) -> CmdResult<Download> {
    ok(state.engine.get(&id).await)
}

#[tauri::command]
pub async fn get_download_details(state: State<'_, AppState>, id: String) -> CmdResult<DownloadDetails> {
    ok(state.engine.details(&id).await)
}

#[tauri::command]
pub async fn open_file(app: AppHandle, state: State<'_, AppState>, id: String) -> CmdResult<()> {
    let d = ok(state.engine.get(&id).await)?;
    if d.status != Status::Completed {
        return Err(Error::Invalid("the download hasn't finished yet".into()).into());
    }
    let p = Path::new(&d.save_dir).join(&d.file_name);
    app.opener().open_path(p.to_string_lossy(), None::<&str>).map_err(|e| Error::Other(e.to_string()).into())
}

#[tauri::command]
pub async fn open_folder(app: AppHandle, state: State<'_, AppState>, id: String) -> CmdResult<()> {
    let d = ok(state.engine.get(&id).await)?;
    let p = Path::new(&d.save_dir).join(&d.file_name);
    let r = if p.exists() {
        app.opener().reveal_item_in_dir(&p)
    } else {
        app.opener().open_path(d.save_dir.clone(), None::<&str>)
    };
    r.map_err(|e| Error::Other(e.to_string()).into())
}

/// Per-download limit when `id` is given, otherwise the global limit. `None` = unlimited.
#[tauri::command]
pub async fn set_speed_limit(
    app: AppHandle,
    state: State<'_, AppState>,
    id: Option<String>,
    bytes_per_sec: Option<u64>,
) -> CmdResult<()> {
    match id {
        Some(id) => ok(state.engine.set_download_limit(&id, bytes_per_sec).await),
        None => {
            let s = {
                let mut s = state.settings.write().unwrap();
                s.speed_limit_enabled = bytes_per_sec.is_some();
                if let Some(b) = bytes_per_sec {
                    s.speed_limit_bps = b.max(1024);
                }
                s.clone()
            };
            state.engine.set_global_limit(s.global_limit());
            ok(state.engine.db.save_settings(&s).await)?;
            let _ = app.emit(events::SETTINGS_CHANGED, &s);
            crate::tray::refresh(&app);
            Ok(())
        }
    }
}

#[tauri::command]
pub async fn pause_all(state: State<'_, AppState>) -> CmdResult<()> {
    for q in ok(state.engine.db.list_queues().await)? {
        if q.running {
            ok(state.engine.db.set_queue_running(&q.id, false).await)?;
        }
    }
    state.engine.pause_all().await;
    Ok(())
}

#[tauri::command]
pub async fn resume_all(state: State<'_, AppState>) -> CmdResult<()> {
    for d in ok(state.engine.list().await)? {
        if d.status == Status::Paused {
            ok(state.engine.resume(&d.id).await)?;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> CmdResult<Settings> {
    Ok(state.settings())
}

#[tauri::command]
pub async fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> CmdResult<Settings> {
    let new = settings.clamp();
    let old = state.settings();
    ok(state.engine.db.save_settings(&new).await)?;
    *state.settings.write().unwrap() = new.clone();
    state.engine.configure(EngineConfig::from_settings(&new, state.app_data.join("tmp")));
    state.engine.set_global_limit(new.global_limit());
    *state.engine.media.write().unwrap() =
        media::tools::resolve(new.ytdlp_path.as_deref(), new.ffmpeg_path.as_deref(), Some(&state.app_data));
    if old.launch_at_startup != new.launch_at_startup {
        use tauri_plugin_autostart::ManagerExt;
        let al = app.autolaunch();
        let _ = if new.launch_at_startup { al.enable() } else { al.disable() };
    }
    if old.bridge_port != new.bridge_port || old.bridge_enabled != new.bridge_enabled {
        crate::restart_bridge(&app).await;
    }
    let _ = app.emit(events::SETTINGS_CHANGED, &new);
    crate::tray::refresh(&app);
    Ok(new)
}

#[tauri::command]
pub async fn list_queues(state: State<'_, AppState>) -> CmdResult<Vec<Queue>> {
    ok(state.engine.db.list_queues().await)
}

#[tauri::command]
pub async fn save_queue(state: State<'_, AppState>, queue: Queue) -> CmdResult<Queue> {
    let mut q = queue;
    if q.id.is_empty() {
        q.id = uuid::Uuid::new_v4().to_string();
        q.position = ok(state.engine.db.list_queues().await)?.len() as u32;
    }
    q.max_concurrent = q.max_concurrent.clamp(1, 32);
    if q.name.trim().is_empty() {
        return Err(Error::Invalid("queue name is required".into()).into());
    }
    ok(state.engine.db.upsert_queue(&q).await)?;
    state.queues.poke();
    Ok(q)
}

#[tauri::command]
pub async fn delete_queue(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    ok(state.engine.db.delete_queue(&id).await)
}

#[tauri::command]
pub async fn reorder_queue(state: State<'_, AppState>, id: String, items: Vec<String>) -> CmdResult<()> {
    ok(state.engine.db.reorder_queue(&id, &items).await)?;
    state.queues.poke();
    Ok(())
}

#[tauri::command]
pub async fn move_to_queue(state: State<'_, AppState>, download_id: String, queue_id: Option<String>) -> CmdResult<()> {
    ok(state.engine.db.set_download_queue(&download_id, queue_id.as_deref()).await)?;
    let mut d = ok(state.engine.get(&download_id).await)?;
    if queue_id.is_some() && matches!(d.status, Status::Paused | Status::Failed) && !state.engine.is_running(&d.id) {
        d.status = Status::Queued;
        d.error = None;
        ok(state.engine.db.update_download(&d).await)?;
    }
    state.engine.emit_changed(&d);
    state.queues.poke();
    Ok(())
}

#[tauri::command]
pub async fn start_queue(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    ok(state.queues.start_queue(&id).await)
}

#[tauri::command]
pub async fn stop_queue(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    ok(state.queues.stop_queue(&id).await)
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BridgeStatus {
    pub running: bool,
    pub port: Option<u16>,
    pub error: Option<String>,
    pub paired_count: u32,
    pub code: Option<String>,
}

#[tauri::command]
pub async fn bridge_status(state: State<'_, AppState>) -> CmdResult<BridgeStatus> {
    let port = state.bridge.lock().unwrap().as_ref().map(|b| b.port);
    Ok(BridgeStatus {
        running: port.is_some(),
        port,
        error: state.bridge_error.lock().unwrap().clone(),
        paired_count: state.pairing.count() as u32,
        code: state.pairing.current_code(),
    })
}

#[tauri::command]
pub async fn new_pairing_code(state: State<'_, AppState>) -> CmdResult<String> {
    Ok(state.pairing.new_code())
}

#[tauri::command]
pub async fn revoke_pairings(state: State<'_, AppState>) -> CmdResult<()> {
    ok(state.pairing.revoke_all().await)
}

#[tauri::command]
pub async fn media_tools_info(state: State<'_, AppState>) -> CmdResult<ToolInfo> {
    let tools = state.engine.media.read().unwrap().clone();
    Ok(media::tools::info(&tools).await)
}

#[tauri::command]
pub async fn update_ytdlp(state: State<'_, AppState>) -> CmdResult<ToolInfo> {
    ok(media::update::update_ytdlp(&state.engine.client(), &state.app_data).await)?;
    let s = state.settings();
    let tools = media::tools::resolve(s.ytdlp_path.as_deref(), s.ffmpeg_path.as_deref(), Some(&state.app_data));
    *state.engine.media.write().unwrap() = tools.clone();
    Ok(media::tools::info(&tools).await)
}

/// Resolve a page/manifest URL pasted into the app (no browser headers available).
#[tauri::command]
pub async fn resolve_media(state: State<'_, AppState>, url: String) -> CmdResult<ResolveResponse> {
    let kind = if url.contains(".m3u8") {
        MediaKind::Hls
    } else if url.contains(".mpd") {
        MediaKind::Dash
    } else {
        MediaKind::Page
    };
    ok(media::ytdlp::resolve(&state.engine, &url, kind, &Default::default(), false).await)
}

/// "Shut down / sleep when done". Only honoured when enabled in Settings, and the
/// UI shows a cancellable countdown before calling this.
#[tauri::command]
pub async fn power_action(state: State<'_, AppState>, action: String) -> CmdResult<()> {
    if !state.settings().allow_power_actions {
        return Err(Error::Invalid("power actions are disabled in Settings".into()).into());
    }
    let (prog, args): (&str, Vec<&str>) = match (action.as_str(), std::env::consts::OS) {
        ("shutdown", "windows") => ("shutdown", vec!["/s", "/t", "0"]),
        ("sleep", "windows") => ("rundll32.exe", vec!["powrprof.dll,SetSuspendState", "0,1,0"]),
        ("shutdown", "macos") => ("osascript", vec!["-e", "tell app \"System Events\" to shut down"]),
        ("sleep", "macos") => ("pmset", vec!["sleepnow"]),
        ("shutdown", _) => ("systemctl", vec!["poweroff"]),
        ("sleep", _) => ("systemctl", vec!["suspend"]),
        _ => return Err(Error::Invalid("unknown action".into()).into()),
    };
    state.engine.shutdown().await;
    std::process::Command::new(prog).args(args).spawn().map_err(|e| CommandError::from(Error::Io(e)))?;
    Ok(())
}
