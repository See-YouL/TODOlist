mod commands;
mod db;
mod reminder;
#[cfg(windows)]
mod window;

use chrono::Local;
use serde::Serialize;
use std::sync::Mutex;
use tauri::{
    AppHandle, Emitter, Manager,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState as PluginShortcutState};

pub struct TrayMenuState {
    pub always_on_top: CheckMenuItem<tauri::Wry>,
    pub autostart: CheckMenuItem<tauri::Wry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShortcutStatus {
    pub shortcut: String,
    pub registered: bool,
    pub error: Option<String>,
}

pub struct ShortcutState(pub Mutex<ShortcutStatus>);

fn show_and_focus_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn toggle_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
        } else {
            show_and_focus_main(app);
        }
    }
}

fn trigger_quick_focus(app: &AppHandle) {
    #[cfg(windows)]
    let _ = window::expand_for_focus(app);
    show_and_focus_main(app);
    let _ = app.emit("app:quick-add", ());
}

pub fn set_always_on_top_synced(app: &AppHandle, enabled: bool) -> Result<bool, String> {
    if let Some(window) = app.get_webview_window("main") {
        window
            .set_always_on_top(enabled)
            .map_err(|e| format!("设置置顶状态失败: {e}"))?;
    }
    if let Some(tray_state) = app.try_state::<TrayMenuState>() {
        let _ = tray_state.always_on_top.set_checked(enabled);
    }
    let _ = app.emit("app:always-on-top-changed", enabled);
    Ok(enabled)
}

pub fn set_autostart_synced(app: &AppHandle, enabled: bool) -> Result<bool, String> {
    let autolaunch = app.autolaunch();
    if enabled {
        autolaunch
            .enable()
            .map_err(|e| format!("开启开机自启失败: {e}"))?;
    } else {
        autolaunch
            .disable()
            .map_err(|e| format!("关闭开机自启失败: {e}"))?;
    }
    let actual = autolaunch.is_enabled().unwrap_or(enabled);
    if let Some(tray_state) = app.try_state::<TrayMenuState>() {
        let _ = tray_state.autostart.set_checked(actual);
    }
    let _ = app.emit("app:autostart-changed", actual);
    Ok(actual)
}

fn register_shortcut_inner(app: &AppHandle, shortcut_str: &str) -> ShortcutStatus {
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();

    let trimmed = shortcut_str.trim();
    if trimmed.is_empty() {
        return ShortcutStatus {
            shortcut: String::new(),
            registered: false,
            error: None,
        };
    }

    match manager.on_shortcut(trimmed, |app_handle, _shortcut, event| {
        if event.state == PluginShortcutState::Pressed {
            trigger_quick_focus(app_handle);
        }
    }) {
        Ok(()) => ShortcutStatus {
            shortcut: trimmed.to_string(),
            registered: true,
            error: None,
        },
        Err(err) => ShortcutStatus {
            shortcut: trimmed.to_string(),
            registered: false,
            error: Some(format!("快捷键注册失败（可能与其他软件冲突）: {err}")),
        },
    }
}

pub fn update_global_shortcut(app: &AppHandle, shortcut_str: &str) -> ShortcutStatus {
    let status = register_shortcut_inner(app, shortcut_str);
    if let Some(state) = app.try_state::<ShortcutState>() {
        if let Ok(mut guard) = state.0.lock() {
            *guard = status.clone();
        }
    }
    status
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_and_focus_main(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            let db_path = app_data_dir.join("todolist.db");
            let (db_state, db_health, backup_dir) =
                db::init_db_with_protection(&db_path).map_err(std::io::Error::other)?;

            let mut configured_shortcut = db::DEFAULT_GLOBAL_SHORTCUT.to_string();
            {
                if let Ok(conn) = db_state.0.lock() {
                    if let Ok(settings) = db::get_settings(&conn) {
                        configured_shortcut = settings.global_shortcut;
                        if settings.auto_rollover_overdue {
                            let today = Local::now().format("%Y-%m-%d").to_string();
                            let _ = db::rollover_overdue_todos(&conn, &today);
                        }
                    }
                }
            }

            app.manage(db_state);
            app.manage(db::DbHealthState {
                backup_dir,
                status: Mutex::new(db_health),
            });

            let reminder_state = reminder::start(app.handle().clone());
            app.manage(reminder_state);

            #[cfg(windows)]
            window::install(app.handle())?;

            let shortcut_status = register_shortcut_inner(app.handle(), &configured_shortcut);
            app.manage(ShortcutState(Mutex::new(shortcut_status)));

            let initial_top = app
                .get_webview_window("main")
                .and_then(|w| w.is_always_on_top().ok())
                .unwrap_or(true);
            let initial_autostart = app.autolaunch().is_enabled().unwrap_or(false);

            let toggle_item =
                MenuItem::with_id(app, "toggle", "显示 / 隐藏窗口", true, None::<&str>)?;
            let top_item = CheckMenuItem::with_id(
                app,
                "always_on_top",
                "窗口置顶",
                true,
                initial_top,
                None::<&str>,
            )?;
            let reset_center_item =
                MenuItem::with_id(app, "reset_center", "恢复居中位置", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let autostart_item = CheckMenuItem::with_id(
                app,
                "autostart",
                "开机自启",
                true,
                initial_autostart,
                None::<&str>,
            )?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;

            app.manage(TrayMenuState {
                always_on_top: top_item.clone(),
                autostart: autostart_item.clone(),
            });

            let menu = Menu::with_items(
                app,
                &[
                    &toggle_item,
                    &top_item,
                    &reset_center_item,
                    &sep1,
                    &autostart_item,
                    &sep2,
                    &quit_item,
                ],
            )?;

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .tooltip("TODOlist")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle" => toggle_main_window(app),
                    "always_on_top" => {
                        let current = app
                            .get_webview_window("main")
                            .and_then(|w| w.is_always_on_top().ok())
                            .unwrap_or(true);
                        let _ = set_always_on_top_synced(app, !current);
                    }
                    "reset_center" => {
                        #[cfg(windows)]
                        let _ = window::reset_center(app);
                        #[cfg(not(windows))]
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.center();
                            show_and_focus_main(app);
                        }
                    }
                    "autostart" => {
                        let current = app.autolaunch().is_enabled().unwrap_or(false);
                        let _ = set_autostart_synced(app, !current);
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            tray_builder.build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            quit_app,
            #[cfg(windows)]
            window::window_dock,
            #[cfg(windows)]
            window::window_set_lock_expanded,
            commands::todo_list_by_date,
            commands::todo_list_future,
            commands::todo_get_summary,
            commands::todo_create,
            commands::todo_toggle,
            commands::todo_update,
            commands::todo_delete,
            commands::todo_rollover_overdue,
            commands::todo_snooze_reminder,
            commands::reminder_send_test,
            commands::settings_get,
            commands::settings_update,
            commands::autostart_get,
            commands::autostart_set,
            commands::shortcut_get,
            commands::shortcut_update,
            commands::window_set_always_on_top,
            commands::window_reset_center,
            commands::db_health_get,
            commands::db_backup_now,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
