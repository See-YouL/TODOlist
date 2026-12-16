mod commands;
mod db;
#[cfg(windows)]
mod window;

use chrono::Local;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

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
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            let db_path = app_data_dir.join("todolist.db");
            let db_state = db::init_db(&db_path).map_err(std::io::Error::other)?;

            {
                if let Ok(conn) = db_state.0.lock() {
                    if let Ok(settings) = db::get_settings(&conn) {
                        if settings.auto_rollover_overdue {
                            let today = Local::now().format("%Y-%m-%d").to_string();
                            let _ = db::rollover_overdue_todos(&conn, &today);
                        }
                    }
                }
            }

            app.manage(db_state);
            #[cfg(windows)]
            window::install(app.handle())?;

            let toggle_item =
                MenuItem::with_id(app, "toggle", "显示 / 隐藏窗口", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&toggle_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .tooltip("TODOlist")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle" => toggle_main_window(app),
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
            commands::settings_get,
            commands::settings_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
