use crate::services;
use crate::state::AppState;
use crate::tools;
use tauri::{
    AppHandle, Manager,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Open DevDock", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let start_all = MenuItem::with_id(app, "start_all", "Start All Services", true, None::<&str>)?;
    let stop_all = MenuItem::with_id(app, "stop_all", "Stop All Services", true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let terminal = MenuItem::with_id(app, "terminal", "Open Dev Terminal", true, None::<&str>)?;
    let www = MenuItem::with_id(app, "open_www", "Open Projects Folder", true, None::<&str>)?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit DevDock", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[&show, &sep1, &start_all, &stop_all, &sep2, &terminal, &www, &sep3, &quit],
    )?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("DevDock — Local Dev Environment")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref().to_string();
            let app_handle = app.clone();
            match id.as_str() {
                "show" => {
                    if let Some(win) = app_handle.get_webview_window("main") {
                        let _ = win.show();
                        let _ = win.unminimize();
                        let _ = win.set_focus();
                    }
                }
                "start_all" => {
                    tauri::async_runtime::spawn(async move {
                        let state = app_handle.state::<AppState>();
                        let _ = services::start_all(&state).await;
                    });
                }
                "stop_all" => {
                    tauri::async_runtime::spawn(async move {
                        let state = app_handle.state::<AppState>();
                        let _ = services::stop_all(&state).await;
                    });
                }
                "terminal" => {
                    tauri::async_runtime::spawn(async move {
                        let state = app_handle.state::<AppState>();
                        let cfg = state.config.read().await.clone();
                        let _ = tools::open_dev_terminal(&cfg, None);
                    });
                }
                "open_www" => {
                    tauri::async_runtime::spawn(async move {
                        let state = app_handle.state::<AppState>();
                        let cfg = state.config.read().await.clone();
                        let _ = tools::open_path_or_url(&cfg.projects_dir);
                    });
                }
                "quit" => {
                    tauri::async_runtime::spawn(async move {
                        let state = app_handle.state::<AppState>();
                        let _ = services::stop_all(&state).await;
                        app_handle.exit(0);
                    });
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}
