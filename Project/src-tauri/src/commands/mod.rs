use crate::db::{
    self, AppSettings, CreateTodoPayload, DbState, TodoItem, TodoSummary, UpdateTodoPayload,
};
use tauri::State;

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
) -> Result<TodoItem, String> {
    let conn = db
        .0
        .lock()
        .map_err(|_| "数据库锁获取失败".to_string())?;
    db::create_todo(&conn, payload)
}

#[tauri::command]
pub fn todo_toggle(id: i64, db: State<'_, DbState>) -> Result<TodoItem, String> {
    let conn = db
        .0
        .lock()
        .map_err(|_| "数据库锁获取失败".to_string())?;
    db::toggle_todo(&conn, id)
}

#[tauri::command]
pub fn todo_update(
    payload: UpdateTodoPayload,
    db: State<'_, DbState>,
) -> Result<TodoItem, String> {
    let conn = db
        .0
        .lock()
        .map_err(|_| "数据库锁获取失败".to_string())?;
    db::update_todo(&conn, payload)
}

#[tauri::command]
pub fn todo_delete(id: i64, db: State<'_, DbState>) -> Result<(), String> {
    let conn = db
        .0
        .lock()
        .map_err(|_| "数据库锁获取失败".to_string())?;
    db::delete_todo(&conn, id)
}

#[tauri::command]
pub fn todo_rollover_overdue(today: String, db: State<'_, DbState>) -> Result<i64, String> {
    let conn = db
        .0
        .lock()
        .map_err(|_| "数据库锁获取失败".to_string())?;
    db::rollover_overdue_todos(&conn, &today)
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
