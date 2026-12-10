//! MyDM desktop app: Tauri shell around the download engine.

pub mod bridge;
pub mod clipboard;
pub mod commands;
pub mod db;
pub mod engine;
pub mod error;
pub mod events;
pub mod media;
pub mod model;
pub mod queue;
pub mod settings;
pub mod state;
pub mod tray;
pub mod util;

use std::sync::{Arc, Mutex, RwLock};

use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_specta::{collect_commands, Builder};

use crate::{
    bridge::{pairing::Pairing, BridgeState},
    engine::{Engine, EngineConfig},
    events::TauriSink,
    queue::QueueManager,
    state::AppState,
};

/// The typed command/type registry, shared by the app and the bindings exporter.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            commands::probe_url,
            commands::add_download,
            commands::pause,
            commands::resume,
            commands::cancel,
            commands::restart_download,
            commands::remove,
            commands::list_downloads,
            commands::get_download,
            commands::get_download_details,
            commands::open_file,
            commands::open_folder,
            commands::set_speed_limit,
            commands::pause_all,
            commands::resume_all,
            commands::get_settings,
            commands::save_settings,
            commands::list_queues,
            commands::save_queue,
            commands::delete_queue,
            commands::reorder_queue,
            commands::move_to_queue,
            commands::start_queue,
            commands::stop_queue,
            commands::bridge_status,
            commands::new_pairing_code,
            commands::revoke_pairings,
            commands::media_tools_info,
            commands::update_ytdlp,
            commands::resolve_media,
            commands::power_action,
        ])
        .typ::<model::ProgressEvent>()
        .typ::<model::Download>()
        .dangerously_cast_bigints_to_number()
}

pub fn export_bindings(path: &std::path::Path) {
    specta_builder()
        .export(specta_typescript::Typescript::default().header("/* eslint-disable */\n// @ts-nocheck"), path)
        .expect("failed to export typescript bindings");
}

pub(crate) async fn restart_bridge(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else { return };
    // Drop (stop) the old server first so its port is free.
    state.bridge.lock().unwrap().take();
    let s = state.settings();
    if !s.bridge_enabled {
        *state.bridge_error.lock().unwrap() = None;
        return;
    }
    let handle = app.clone();
    let hook: bridge::CaptureHook = Arc::new(move |d| {
        let _ = handle.emit(events::CAPTURED, d);
        if let Some(st) = handle.try_state::<AppState>() {
            st.queues.poke();
        }
    });
    let bs = BridgeState::new(state.engine.clone(), state.settings.clone(), state.pairing.clone(), Some(hook));
    match bridge::start(bs, s.bridge_port).await {
        Ok(running) => {
            *state.bridge_error.lock().unwrap() = None;
            let port = running.port;
            *state.bridge.lock().unwrap() = Some(running);
            tracing::info!("bridge on port {port}");
        }
        Err(e) => {
            tracing::error!("bridge failed to start: {e}");
            *state.bridge_error.lock().unwrap() = Some(format!(
                "Couldn't open ports {}–{}: {e}",
                s.bridge_port,
                s.bridge_port + bridge::PORT_RANGE - 1
            ));
        }
    }
}

pub(crate) fn quit(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(s) = app.try_state::<AppState>() {
            s.engine.shutdown().await;
        }
        app.exit(0);
    });
}

fn find_url_arg(args: &[String]) -> Option<String> {
    args.iter().skip(1).find(|a| a.starts_with("http://") || a.starts_with("https://")).cloned()
}

async fn init_state(app: &AppHandle) -> anyhow::Result<AppState> {
    let app_data = app.path().app_data_dir()?;
    std::fs::create_dir_all(&app_data)?;
    let db = db::Db::open(&app_data.join("mydm.db")).await?;
    let recovered = db.recover_interrupted().await?;
    if recovered > 0 {
        tracing::info!("{recovered} interrupted download(s) marked paused");
    }
    let s = db.load_settings().await?.clamp();
    let settings = Arc::new(RwLock::new(s.clone()));
    let sink = Arc::new(TauriSink { app: app.clone(), settings: settings.clone() });
    let engine = Engine::new(db.clone(), EngineConfig::from_settings(&s, app_data.join("tmp")), s.global_limit(), sink);
    *engine.media.write().unwrap() =
        media::tools::resolve(s.ytdlp_path.as_deref(), s.ffmpeg_path.as_deref(), Some(&app_data));
    let queues = QueueManager::new(engine.clone());
    let h = app.clone();
    queues.on_finished(Arc::new(move |q| {
        let _ = h.emit(events::QUEUE_FINISHED, q);
    }));
    queues.spawn();
    let pairing = Arc::new(Pairing::load(db).await?);
    Ok(AppState {
        engine,
        queues,
        settings,
        pairing,
        bridge: Mutex::new(None),
        bridge_error: Mutex::new(None),
        app_data,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "mydm_lib=info,warn".into()),
        )
        .init();

    let builder = specta_builder();
    #[cfg(debug_assertions)]
    export_bindings(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../lib/bindings.ts"));

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            tray::show_main(app);
            if let Some(url) = find_url_arg(&argv) {
                let _ = app.emit(events::OPEN_URL, url);
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--minimized"])))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;
            let handle = app.handle().clone();
            let state = tauri::async_runtime::block_on(init_state(&handle))?;
            app.manage(state);
            tray::setup(&handle)?;
            clipboard::spawn(handle.clone());
            tauri::async_runtime::spawn({
                let h = handle.clone();
                async move { restart_bridge(&h).await }
            });
            let args: Vec<String> = std::env::args().collect();
            if args.iter().any(|a| a == "--minimized") {
                if let Some(w) = handle.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            if let Some(url) = find_url_arg(&args) {
                let h = handle.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                    let _ = h.emit(events::OPEN_URL, url);
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let to_tray = app.try_state::<AppState>().map(|s| s.settings().close_to_tray).unwrap_or(false);
                if to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    api.prevent_close();
                    quit(app);
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building MyDM")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                // Keep running in the tray when the last window closes; quit() exits explicitly.
                if code.is_none() {
                    api.prevent_exit();
                }
                let _ = app;
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn export_bindings() {
        super::export_bindings(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../lib/bindings.ts"));
    }
}
