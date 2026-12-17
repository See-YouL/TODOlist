use crate::db::{
    self, AppSettings, CreateTodoPayload, DbHealthState, DbHealthStatus, DbState, TodoItem,
    TodoSummary, UpdateTodoPayload,
};
use crate::reminder::{self, ReminderState};
use crate::{ShortcutStatus, set_always_on_top_synced, set_autostart_synced, update_global_shortcut};
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub fn todo_list_by_date(date: String, db: State<'_, DbState>) -> Result<Vec<TodoItem>, String> {
    let conn = db
        .0
        .lock()
        .map_err(|_| "数据库锁获取失败".to_string())?;
    db::list_todos_by_date(&conn, &date)
}

#[tauri::command]
pub fn todo_list_future(
    from_date: String,
    db: State<'_, DbState>,
) -> Result<Vec<TodoItem>, String> {
    let conn = db
        .0
        .lock()
        .map_err(|_| "数据库锁获取失败".to_string())?;
    db::list_future_todos(&conn, &from_date)
}

#[tauri::command]
pub fn todo_get_summary(date: String, db: State<'_, DbState>) -> Result<TodoSummary, String> {
    let conn = db
        .0
        .lock()
        .map_err(|_| "数据库锁获取失败".to_string())?;
    db::get_todo_summary(&conn, &date)
}

#[tauri::command]
pub fn todo_create(
    payload: CreateTodoPayload,
    db: State<'_, DbState>,
    reminder: State<'_, ReminderState>,
) -> Result<TodoItem, String> {
    let item = {
        let conn = db
            .0
            .lock()
            .map_err(|_| "数据库锁获取失败".to_string())?;
        db::create_todo(&conn, payload)?
    };
    reminder.reschedule();
    Ok(item)
}

#[tauri::command]
pub fn todo_toggle(
    id: i64,
    db: State<'_, DbState>,
    reminder: State<'_, ReminderState>,
) -> Result<TodoItem, String> {
    let item = {
        let conn = db
            .0
            .lock()
            .map_err(|_| "数据库锁获取失败".to_string())?;
        db::toggle_todo(&conn, id)?
    };
    reminder.reschedule();
    Ok(item)
}

#[tauri::command]
pub fn todo_update(
    payload: UpdateTodoPayload,
    db: State<'_, DbState>,
    reminder: State<'_, ReminderState>,
) -> Result<TodoItem, String> {
    let item = {
        let conn = db
            .0
            .lock()
            .map_err(|_| "数据库锁获取失败".to_string())?;
        db::update_todo(&conn, payload)?
    };
    reminder.reschedule();
    Ok(item)
}

#[tauri::command]
pub fn todo_delete(
    id: i64,
    db: State<'_, DbState>,
    reminder: State<'_, ReminderState>,
) -> Result<(), String> {
    {
        let conn = db
            .0
            .lock()
            .map_err(|_| "数据库锁获取失败".to_string())?;
        db::delete_todo(&conn, id)?;
    }
    reminder.reschedule();
    Ok(())
}

#[tauri::command]
pub fn todo_rollover_overdue(
    today: String,
    db: State<'_, DbState>,
    reminder: State<'_, ReminderState>,
) -> Result<i64, String> {
    let moved = {
        let conn = db
            .0
            .lock()
            .map_err(|_| "数据库锁获取失败".to_string())?;
        db::rollover_overdue_todos(&conn, &today)?
    };
    if moved > 0 {
        reminder.reschedule();
    }
    Ok(moved)
}

#[tauri::command]
pub fn todo_snooze_reminder(
    id: i64,
    minutes: i64,
    db: State<'_, DbState>,
    reminder: State<'_, ReminderState>,
) -> Result<TodoItem, String> {
    let item = {
        let conn = db
            .0
            .lock()
            .map_err(|_| "数据库锁获取失败".to_string())?;
        db::snooze_todo_reminder(&conn, id, minutes)?
    };
    reminder.reschedule();
    Ok(item)
}

#[tauri::command]
pub fn reminder_send_test(app: AppHandle) -> Result<(), String> {
    reminder::send_test_reminder(&app)
}

#[tauri::command]
pub fn settings_get(db: State<'_, DbState>) -> Result<AppSettings, String> {
    let conn = db
        .0
        .lock()
        .map_err(|_| "数据库锁获取失败".to_string())?;
    db::get_settings(&conn)
}

#[tauri::command]
pub fn settings_update(
    key: String,
    value: String,
    db: State<'_, DbState>,
) -> Result<AppSettings, String> {
    let conn = db
        .0
        .lock()
        .map_err(|_| "数据库锁获取失败".to_string())?;
    db::update_setting(&conn, &key, &value)
}

#[tauri::command]
pub fn autostart_get(app: AppHandle) -> Result<bool, String> {
    app.autolaunch()
        .is_enabled()
        .map_err(|e| format!("读取开机自启状态失败: {e}"))
}

#[tauri::command]
pub fn autostart_set(app: AppHandle, enabled: bool) -> Result<bool, String> {
    set_autostart_synced(&app, enabled)
}

#[tauri::command]
pub fn shortcut_get(state: State<'_, crate::ShortcutState>) -> Result<ShortcutStatus, String> {
    let guard = state
        .0
        .lock()
        .map_err(|_| "读取快捷键状态失败".to_string())?;
    Ok(guard.clone())
}

#[tauri::command]
pub fn shortcut_update(
    app: AppHandle,
    shortcut: String,
    db: State<'_, DbState>,
) -> Result<ShortcutStatus, String> {
    let trimmed = shortcut.trim().to_string();
    let status = update_global_shortcut(&app, &trimmed);
    if status.registered || trimmed.is_empty() {
        let conn = db
            .0
            .lock()
            .map_err(|_| "数据库锁获取失败".to_string())?;
        let _ = db::update_setting(&conn, "global_shortcut", &trimmed);
    }
    Ok(status)
}

#[tauri::command]
pub fn window_set_always_on_top(app: AppHandle, always_on_top: bool) -> Result<bool, String> {
    set_always_on_top_synced(&app, always_on_top)
}

#[tauri::command]
pub fn db_health_get(health: State<'_, DbHealthState>) -> Result<DbHealthStatus, String> {
    let mut guard = health
        .status
        .lock()
        .map_err(|_| "读取数据库状态锁失败".to_string())?;
    db::refresh_backup_status(&health.backup_dir, &mut guard);
    Ok(guard.clone())
}

#[tauri::command]
pub fn db_backup_now(
    db: State<'_, DbState>,
    health: State<'_, DbHealthState>,
) -> Result<DbHealthStatus, String> {
    {
        let conn = db
            .0
            .lock()
            .map_err(|_| "数据库锁获取失败".to_string())?;
        db::create_backup(&conn, &health.backup_dir)?;
    }
    let mut guard = health
        .status
        .lock()
        .map_err(|_| "更新备份状态锁失败".to_string())?;
    db::refresh_backup_status(&health.backup_dir, &mut guard);
    Ok(guard.clone())
}

#[tauri::command]
pub fn window_reset_center(app: AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::window::reset_center(&app)
    }
    #[cfg(not(windows))]
    {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.center();
            let _ = window.show();
            let _ = window.set_focus();
        }
        Ok(())
    }
}
