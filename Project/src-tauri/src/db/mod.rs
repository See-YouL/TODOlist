use chrono::Local;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

pub struct DbState(pub Mutex<Connection>);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TodoItem {
    pub id: i64,
    pub title: String,
    pub scheduled_date: String,
    pub remind_at: Option<String>,
    pub is_completed: bool,
    pub completed_at: Option<String>,
    pub priority: i32,
    pub sort_order: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodoSummary {
    pub date: String,
    pub total: i64,
    pub completed: i64,
    pub pending: i64,
    pub next_todo: Option<TodoItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub auto_rollover_overdue: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateTodoPayload {
    pub title: String,
    pub scheduled_date: String,
    pub remind_at: Option<String>,
    pub priority: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateTodoPayload {
    pub id: i64,
    pub title: String,
    pub scheduled_date: String,
    pub remind_at: Option<String>,
    pub priority: i32,
}

pub fn now_iso() -> String {
    Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

pub fn init_db(db_path: &Path) -> Result<DbState, String> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建数据目录失败: {e}"))?;
    }
    let conn = Connection::open(db_path).map_err(|e| format!("打开数据库失败: {e}"))?;
    setup_schema(&conn)?;
    Ok(DbState(Mutex::new(conn)))
}

#[cfg(test)]
pub fn init_in_memory() -> Result<DbState, String> {
    let conn = Connection::open_in_memory().map_err(|e| format!("创建内存数据库失败: {e}"))?;
    setup_schema(&conn)?;
    Ok(DbState(Mutex::new(conn)))
}

fn setup_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS todos (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            scheduled_date TEXT NOT NULL,
            remind_at TEXT,
            is_completed INTEGER NOT NULL DEFAULT 0,
            completed_at TEXT,
            priority INTEGER NOT NULL DEFAULT 0,
            sort_order INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_todos_scheduled_date
            ON todos(scheduled_date);

        CREATE INDEX IF NOT EXISTS idx_todos_completed_date
            ON todos(is_completed, scheduled_date);

        CREATE TABLE IF NOT EXISTS app_settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        ",
    )
    .map_err(|e| format!("初始化数据库表结构失败: {e}"))?;

    let now = now_iso();
    conn.execute(
        "INSERT OR IGNORE INTO app_settings (key, value, updated_at) VALUES (?1, ?2, ?3)",
        params!["auto_rollover_overdue", "true", now],
    )
    .map_err(|e| format!("初始化默认设置失败: {e}"))?;

    Ok(())
}

fn map_todo_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TodoItem> {
    Ok(TodoItem {
        id: row.get(0)?,
        title: row.get(1)?,
        scheduled_date: row.get(2)?,
        remind_at: row.get(3)?,
        is_completed: row.get::<_, i64>(4)? != 0,
        completed_at: row.get(5)?,
        priority: row.get(6)?,
        sort_order: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

pub fn list_todos_by_date(conn: &Connection, date: &str) -> Result<Vec<TodoItem>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, scheduled_date, remind_at, is_completed, completed_at,
                    priority, sort_order, created_at, updated_at
             FROM todos
             WHERE scheduled_date = ?1
             ORDER BY is_completed ASC,
                      priority DESC,
                      CASE WHEN remind_at IS NULL OR remind_at = '' THEN 1 ELSE 0 END ASC,
                      remind_at ASC,
                      sort_order ASC,
                      id DESC",
        )
        .map_err(|e| format!("准备按日期查询语句失败: {e}"))?;

    let rows = stmt
        .query_map(params![date], map_todo_row)
        .map_err(|e| format!("查询待办失败: {e}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("解析待办记录失败: {e}"))
}

pub fn list_future_todos(conn: &Connection, from_date: &str) -> Result<Vec<TodoItem>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, scheduled_date, remind_at, is_completed, completed_at,
                    priority, sort_order, created_at, updated_at
             FROM todos
             WHERE scheduled_date > ?1
             ORDER BY scheduled_date ASC,
                      is_completed ASC,
                      priority DESC,
                      CASE WHEN remind_at IS NULL OR remind_at = '' THEN 1 ELSE 0 END ASC,
                      remind_at ASC,
                      id DESC",
        )
        .map_err(|e| format!("准备未来待办查询语句失败: {e}"))?;

    let rows = stmt
        .query_map(params![from_date], map_todo_row)
        .map_err(|e| format!("查询未来待办失败: {e}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("解析未来待办记录失败: {e}"))
}

pub fn get_todo_summary(conn: &Connection, date: &str) -> Result<TodoSummary, String> {
    let (total, completed): (i64, i64) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(CASE WHEN is_completed = 1 THEN 1 ELSE 0 END), 0)
             FROM todos
             WHERE scheduled_date = ?1",
            params![date],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|e| format!("统计待办摘要失败: {e}"))?;

    let next_todo = conn
        .query_row(
            "SELECT id, title, scheduled_date, remind_at, is_completed, completed_at,
                    priority, sort_order, created_at, updated_at
             FROM todos
             WHERE scheduled_date = ?1 AND is_completed = 0
             ORDER BY CASE WHEN remind_at IS NULL OR remind_at = '' THEN 1 ELSE 0 END ASC,
                      remind_at ASC,
                      priority DESC,
                      sort_order ASC,
                      id ASC
             LIMIT 1",
            params![date],
            map_todo_row,
        )
        .optional()
        .map_err(|e| format!("查询下一条待办失败: {e}"))?;

    Ok(TodoSummary {
        date: date.to_string(),
        total,
        completed,
        pending: (total - completed).max(0),
        next_todo,
    })
}

pub fn get_todo_by_id(conn: &Connection, id: i64) -> Result<TodoItem, String> {
    conn.query_row(
        "SELECT id, title, scheduled_date, remind_at, is_completed, completed_at,
                priority, sort_order, created_at, updated_at
         FROM todos
         WHERE id = ?1",
        params![id],
        map_todo_row,
    )
    .map_err(|e| format!("未找到指定待办 (id={id}): {e}"))
}

pub fn create_todo(conn: &Connection, payload: CreateTodoPayload) -> Result<TodoItem, String> {
    let title = payload.title.trim().to_string();
    if title.is_empty() {
        return Err("待办标题不能为空".to_string());
    }
    let scheduled_date = payload.scheduled_date.trim().to_string();
    if scheduled_date.is_empty() {
        return Err("计划日期不能为空".to_string());
    }

    let remind_at = payload
        .remind_at
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let priority = payload.priority.unwrap_or(0).clamp(0, 2);
    let now = now_iso();

    let next_sort_order: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM todos WHERE scheduled_date = ?1",
            params![&scheduled_date],
            |row| row.get(0),
        )
        .map_err(|e| format!("计算排序值失败: {e}"))?;

    conn.execute(
        "INSERT INTO todos (
            title, scheduled_date, remind_at, is_completed, completed_at,
            priority, sort_order, created_at, updated_at
        ) VALUES (?1, ?2, ?3, 0, NULL, ?4, ?5, ?6, ?7)",
        params![
            title,
            scheduled_date,
            remind_at,
            priority,
            next_sort_order,
            now,
            now
        ],
    )
    .map_err(|e| format!("创建待办失败: {e}"))?;

    let id = conn.last_insert_rowid();
    get_todo_by_id(conn, id)
}

pub fn toggle_todo(conn: &Connection, id: i64) -> Result<TodoItem, String> {
    let existing = get_todo_by_id(conn, id)?;
    let next_completed = !existing.is_completed;
    let now = now_iso();
    let completed_at = if next_completed {
        Some(now.clone())
    } else {
        None
    };

    conn.execute(
        "UPDATE todos
         SET is_completed = ?1, completed_at = ?2, updated_at = ?3
         WHERE id = ?4",
        params![if next_completed { 1 } else { 0 }, completed_at, now, id],
    )
    .map_err(|e| format!("切换待办状态失败: {e}"))?;

    get_todo_by_id(conn, id)
}

pub fn update_todo(conn: &Connection, payload: UpdateTodoPayload) -> Result<TodoItem, String> {
    let title = payload.title.trim().to_string();
    if title.is_empty() {
        return Err("待办标题不能为空".to_string());
    }
    let scheduled_date = payload.scheduled_date.trim().to_string();
    if scheduled_date.is_empty() {
        return Err("计划日期不能为空".to_string());
    }

    let remind_at = payload
        .remind_at
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let priority = payload.priority.clamp(0, 2);
    let now = now_iso();

    let affected = conn
        .execute(
            "UPDATE todos
             SET title = ?1, scheduled_date = ?2, remind_at = ?3, priority = ?4, updated_at = ?5
             WHERE id = ?6",
            params![title, scheduled_date, remind_at, priority, now, payload.id],
        )
        .map_err(|e| format!("更新待办失败: {e}"))?;

    if affected == 0 {
        return Err(format!("未找到指定待办 (id={})", payload.id));
    }

    get_todo_by_id(conn, payload.id)
}

pub fn delete_todo(conn: &Connection, id: i64) -> Result<(), String> {
    let affected = conn
        .execute("DELETE FROM todos WHERE id = ?1", params![id])
        .map_err(|e| format!("删除待办失败: {e}"))?;

    if affected == 0 {
        return Err(format!("未找到指定待办 (id={id})"));
    }
    Ok(())
}

pub fn rollover_overdue_todos(conn: &Connection, today: &str) -> Result<i64, String> {
    let now = now_iso();
    let affected = conn
        .execute(
            "UPDATE todos
             SET scheduled_date = ?1, updated_at = ?2
             WHERE scheduled_date < ?1 AND is_completed = 0",
            params![today, now],
        )
        .map_err(|e| format!("顺延逾期未完成待办失败: {e}"))?;

    Ok(affected as i64)
}

pub fn get_settings(conn: &Connection) -> Result<AppSettings, String> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key = 'auto_rollover_overdue'",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("读取设置失败: {e}"))?;

    let auto_rollover_overdue = match raw.as_deref() {
        Some("false") | Some("0") => false,
        _ => true,
    };

    Ok(AppSettings {
        auto_rollover_overdue,
    })
}

pub fn update_setting(conn: &Connection, key: &str, value: &str) -> Result<AppSettings, String> {
    let now = now_iso();
    conn.execute(
        "INSERT INTO app_settings (key, value, updated_at)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value, now],
    )
    .map_err(|e| format!("保存设置失败: {e}"))?;

    get_settings(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_todo_crud_and_summary() {
        let db = init_in_memory().expect("init in-memory db");
        let conn = db.0.lock().unwrap();

        let t1 = create_todo(
            &conn,
            CreateTodoPayload {
                title: "完成 Phase 1 后端".to_string(),
                scheduled_date: "2026-12-16".to_string(),
                remind_at: Some("2026-12-16T15:00".to_string()),
                priority: Some(2),
            },
        )
        .expect("create t1");

        let t2 = create_todo(
            &conn,
            CreateTodoPayload {
                title: "未来计划任务".to_string(),
                scheduled_date: "2026-12-18".to_string(),
                remind_at: None,
                priority: Some(1),
            },
        )
        .expect("create t2");

        let today_list = list_todos_by_date(&conn, "2026-12-16").expect("list today");
        assert_eq!(today_list.len(), 1);
        assert_eq!(today_list[0].id, t1.id);

        let future_list = list_future_todos(&conn, "2026-12-16").expect("list future");
        assert_eq!(future_list.len(), 1);
        assert_eq!(future_list[0].id, t2.id);

        let summary = get_todo_summary(&conn, "2026-12-16").expect("summary");
        assert_eq!(summary.total, 1);
        assert_eq!(summary.completed, 0);
        assert_eq!(summary.pending, 1);
        assert_eq!(summary.next_todo.as_ref().map(|t| t.id), Some(t1.id));

        let toggled = toggle_todo(&conn, t1.id).expect("toggle");
        assert!(toggled.is_completed);
        assert!(toggled.completed_at.is_some());

        let summary_after = get_todo_summary(&conn, "2026-12-16").expect("summary after");
        assert_eq!(summary_after.completed, 1);
        assert_eq!(summary_after.pending, 0);
        assert!(summary_after.next_todo.is_none());

        let updated = update_todo(
            &conn,
            UpdateTodoPayload {
                id: t1.id,
                title: "完成 Phase 1 全部闭环".to_string(),
                scheduled_date: "2026-12-16".to_string(),
                remind_at: None,
                priority: 1,
            },
        )
        .expect("update");
        assert_eq!(updated.title, "完成 Phase 1 全部闭环");
        assert_eq!(updated.remind_at, None);
        assert_eq!(updated.priority, 1);

        delete_todo(&conn, t2.id).expect("delete");
        assert!(list_future_todos(&conn, "2026-12-16").unwrap().is_empty());
    }

    #[test]
    fn test_rollover_and_settings() {
        let db = init_in_memory().expect("init in-memory db");
        let conn = db.0.lock().unwrap();

        let default_settings = get_settings(&conn).expect("get settings");
        assert!(default_settings.auto_rollover_overdue);

        let updated_settings =
            update_setting(&conn, "auto_rollover_overdue", "false").expect("update setting");
        assert!(!updated_settings.auto_rollover_overdue);

        let overdue_open = create_todo(
            &conn,
            CreateTodoPayload {
                title: "昨日未完成".to_string(),
                scheduled_date: "2026-12-15".to_string(),
                remind_at: None,
                priority: Some(0),
            },
        )
        .expect("create overdue open");

        let overdue_done = create_todo(
            &conn,
            CreateTodoPayload {
                title: "昨日已完成".to_string(),
                scheduled_date: "2026-12-15".to_string(),
                remind_at: None,
                priority: Some(0),
            },
        )
        .expect("create overdue done");
        toggle_todo(&conn, overdue_done.id).expect("complete overdue done");

        let moved = rollover_overdue_todos(&conn, "2026-12-16").expect("rollover");
        assert_eq!(moved, 1);

        let today_list = list_todos_by_date(&conn, "2026-12-16").expect("list today");
        assert_eq!(today_list.len(), 1);
        assert_eq!(today_list[0].id, overdue_open.id);
    }
}
