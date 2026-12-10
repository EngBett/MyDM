//! System tray: show/hide, pause all, resume all, speed-limit toggle, quit.

use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, Wry,
};

use crate::{events, state::AppState};

const TRAY_ID: &str = "main";

pub fn toggle_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false) {
            let _ = w.hide();
        } else {
            show_main(app);
        }
    }
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let limited = app.try_state::<AppState>().map(|s| s.settings().speed_limit_enabled).unwrap_or(false);
    let show = MenuItem::with_id(app, "show", "Show / hide MyDM", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause_all", "Pause all", true, None::<&str>)?;
    let resume = MenuItem::with_id(app, "resume_all", "Resume all", true, None::<&str>)?;
    let limit = CheckMenuItem::with_id(app, "limit", "Speed limit", true, limited, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit MyDM", true, None::<&str>)?;
    Menu::with_items(
        app,
        &[&show, &PredefinedMenuItem::separator(app)?, &pause, &resume, &limit, &PredefinedMenuItem::separator(app)?, &quit],
    )
}

pub fn refresh(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), build_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_menu(app)?;
    let mut b = TrayIconBuilder::with_id(TRAY_ID).tooltip("MyDM").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.on_menu_event(|app, ev| {
        let app = app.clone();
        match ev.id().as_ref() {
            "show" => toggle_main(&app),
            "pause_all" => {
                tauri::async_runtime::spawn(async move {
                    if let Some(s) = app.try_state::<AppState>() {
                        s.engine.pause_all().await;
                    }
                });
            }
            "resume_all" => {
                tauri::async_runtime::spawn(async move {
                    if let Some(s) = app.try_state::<AppState>() {
                        if let Ok(list) = s.engine.list().await {
                            for d in list.into_iter().filter(|d| d.status == crate::model::Status::Paused) {
                                let _ = s.engine.resume(&d.id).await;
                            }
                        }
                    }
                });
            }
            "limit" => {
                tauri::async_runtime::spawn(async move {
                    if let Some(s) = app.try_state::<AppState>() {
                        let new = {
                            let mut st = s.settings.write().unwrap();
                            st.speed_limit_enabled = !st.speed_limit_enabled;
                            st.clone()
                        };
                        s.engine.set_global_limit(new.global_limit());
                        let _ = s.engine.db.save_settings(&new).await;
                        let _ = app.emit(events::SETTINGS_CHANGED, &new);
                    }
                    refresh(&app);
                });
            }
            "quit" => crate::quit(&app),
            _ => {}
        }
    })
    .on_tray_icon_event(|tray, ev| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
            toggle_main(tray.app_handle());
        }
    })
    .build(app)?;
    Ok(())
}
