use chrono::{Duration, Local, NaiveDateTime};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const DEFAULT_GLOBAL_SHORTCUT: &str = "Alt+Space";
pub const DEFAULT_BLUR_OPACITY: u8 = 78;
pub const DEFAULT_EXPAND_MODE: &str = "hover";
pub const DEFAULT_THEME: &str = "slate";
const MAX_BACKUPS: usize = 5;

pub struct DbState(pub Mutex<Connection>);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbHealthStatus {
    pub recovered: bool,
    pub recovery_notice: Option<String>,
    pub backup_count: usize,
    pub last_backup_at: Option<String>,
    pub backup_dir: String,
}

pub struct DbHealthState {
    pub backup_dir: PathBuf,
    pub status: Mutex<DbHealthStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TodoItem {
    pub id: i64,
    pub title: String,
    pub scheduled_date: String,
    pub remind_at: Option<String>,
    pub reminded_at: Option<String>,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppSettings {
    pub auto_rollover_overdue: bool,
    pub reminder_sound_enabled: bool,
    pub global_shortcut: String,
    pub blur_opacity: u8,
    pub expand_mode: String,
    pub theme: String,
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

pub fn parse_remind_datetime(raw: &str) -> Option<NaiveDateTime> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    for fmt in [
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
    ] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(trimmed, fmt) {
            return Some(dt);
        }
    }
    None
}

fn verify_integrity(conn: &Connection) -> Result<(), String> {
    let mut stmt = conn
        .prepare("PRAGMA quick_check")
        .map_err(|e| format!("数据库完整性校验准备失败: {e}"))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| format!("数据库完整性校验执行失败: {e}"))?;
    for row in rows {
        let result = row.map_err(|e| format!("解析数据库校验结果失败: {e}"))?;
        if result.to_lowercase() != "ok" {
            return Err(format!("数据库完整性异常: {result}"));
        }
    }
    Ok(())
}

fn open_and_verify(db_path: &Path) -> Result<Connection, String> {
    let conn = Connection::open(db_path).map_err(|e| format!("打开数据库失败: {e}"))?;
    verify_integrity(&conn)?;
    setup_schema(&conn)?;
    Ok(conn)
}

fn list_backup_files(backup_dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(backup_dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|name| name.starts_with("todolist.backup.") && name.ends_with(".db"))
                    .unwrap_or(false)
        })
        .collect();
    files.sort();
    files.reverse();
    files
}

fn prune_old_backups(backup_dir: &Path, max_keep: usize) {
    let files = list_backup_files(backup_dir);
    for stale in files.into_iter().skip(max_keep) {
        let _ = fs::remove_file(stale);
    }
}

fn format_backup_timestamp_from_name(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let stem = name
        .strip_prefix("todolist.backup.")?
        .strip_suffix(".db")?;
    // Expected: YYYYMMDD-HHMMSS or YYYYMMDD-HHMMSS-mmm
    if stem.len() >= 15 {
        let y = &stem[0..4];
        let m = &stem[4..6];
        let d = &stem[6..8];
        let hh = &stem[9..11];
        let mm = &stem[11..13];
        let ss = &stem[13..15];
        return Some(format!("{y}-{m}-{d} {hh}:{mm}:{ss}"));
    }
    Some(stem.to_string())
}

fn backup_summary(backup_dir: &Path) -> (usize, Option<String>) {
    let files = list_backup_files(backup_dir);
    let last = files
        .first()
        .and_then(|p| format_backup_timestamp_from_name(p));
    (files.len(), last)
}

pub fn create_backup(conn: &Connection, backup_dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(backup_dir).map_err(|e| format!("创建备份目录失败: {e}"))?;
    let stamp = Local::now().format("%Y%m%d-%H%M%S-%3f").to_string();
    let mut dest = backup_dir.join(format!("todolist.backup.{stamp}.db"));
    let mut suffix = 1u32;
    while dest.exists() {
        dest = backup_dir.join(format!("todolist.backup.{stamp}-{suffix}.db"));
        suffix += 1;
    }
    let dest_str = dest
        .to_str()
        .ok_or_else(|| "备份路径包含无效编码字符".to_string())?;
    conn.execute("VACUUM INTO ?1", params![dest_str])
        .map_err(|e| format!("创建数据库快照备份失败: {e}"))?;
    prune_old_backups(backup_dir, MAX_BACKUPS);
    Ok(dest)
}

fn maybe_daily_auto_backup(conn: &Connection, backup_dir: &Path) {
    let today_prefix = format!("todolist.backup.{}-", Local::now().format("%Y%m%d"));
    let has_today_backup = list_backup_files(backup_dir).iter().any(|path| {
        path.file_name()
            .and_then(|n| n.to_str())
            .map(|name| name.starts_with(&today_prefix))
            .unwrap_or(false)
    });
    if !has_today_backup {
        let _ = create_backup(conn, backup_dir);
    }
}

fn sidecar_path(db_path: &Path, suffix: &str) -> PathBuf {
    let mut os = db_path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

fn move_file_safe(src: &Path, dst: &Path) {
    if !src.exists() {
        return;
    }
    if fs::rename(src, dst).is_err() {
        if fs::copy(src, dst).is_ok() {
            let _ = fs::remove_file(src);
        }
    }
}

fn quarantine_corrupt_db(db_path: &Path, backup_dir: &Path) -> Option<PathBuf> {
    let _ = fs::create_dir_all(backup_dir);
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let quarantine_main = backup_dir.join(format!("todolist.corrupt.{stamp}.db"));
    if db_path.exists() {
        move_file_safe(db_path, &quarantine_main);
    }
    for ext in ["-wal", "-shm"] {
        let side = sidecar_path(db_path, ext);
        if side.exists() {
            let dst = backup_dir.join(format!("todolist.corrupt.{stamp}.db{ext}"));
            move_file_safe(&side, &dst);
        }
    }
    quarantine_main.exists().then_some(quarantine_main)
}

pub fn init_db_with_protection(db_path: &Path) -> Result<(DbState, DbHealthStatus, PathBuf), String> {
    let parent = db_path
        .parent()
        .ok_or_else(|| "无效的数据库路径".to_string())?;
    fs::create_dir_all(parent).map_err(|e| format!("创建数据目录失败: {e}"))?;
    let backup_dir = parent.join("backups");

    match open_and_verify(db_path) {
        Ok(conn) => {
            maybe_daily_auto_backup(&conn, &backup_dir);
            let (backup_count, last_backup_at) = backup_summary(&backup_dir);
            let status = DbHealthStatus {
                recovered: false,
                recovery_notice: None,
                backup_count,
                last_backup_at,
                backup_dir: backup_dir.to_string_lossy().to_string(),
            };
            Ok((DbState(Mutex::new(conn)), status, backup_dir))
        }
        Err(original_err) => {
            let _ = quarantine_corrupt_db(db_path, &backup_dir);

            let mut restored_conn: Option<Connection> = None;
            let mut restored_from: Option<String> = None;

            for candidate in list_backup_files(&backup_dir) {
                if let Ok(check_conn) = open_and_verify(&candidate) {
                    drop(check_conn);
                    if fs::copy(&candidate, db_path).is_ok() {
                        if let Ok(conn) = open_and_verify(db_path) {
                            restored_from = format_backup_timestamp_from_name(&candidate);
                            restored_conn = Some(conn);
                            break;
                        }
                    }
                }
            }

            let (conn, notice) = match restored_conn {
                Some(conn) => {
                    let from_label = restored_from.unwrap_or_else(|| "最近快照".to_string());
                    (
                        conn,
                        format!(
                            "检测到数据库异常，已隔离损坏文件并自动从 {from_label} 备份恢复"
                        ),
                    )
                }
                None => {
                    let _ = fs::remove_file(db_path);
                    let _ = fs::remove_file(sidecar_path(db_path, "-wal"));
                    let _ = fs::remove_file(sidecar_path(db_path, "-shm"));
                    let conn = open_and_verify(db_path)
                        .map_err(|e| format!("数据库重建失败（原错误: {original_err}）: {e}"))?;
                    (
                        conn,
                        "检测到数据库异常，已隔离损坏文件至 backups 目录并自动重建数据库"
                            .to_string(),
                    )
                }
            };

            let (backup_count, last_backup_at) = backup_summary(&backup_dir);
            let status = DbHealthStatus {
                recovered: true,
                recovery_notice: Some(notice),
                backup_count,
                last_backup_at,
                backup_dir: backup_dir.to_string_lossy().to_string(),
            };
            Ok((DbState(Mutex::new(conn)), status, backup_dir))
        }
    }
}

pub fn refresh_backup_status(backup_dir: &Path, status: &mut DbHealthStatus) {
    let (backup_count, last_backup_at) = backup_summary(backup_dir);
    status.backup_count = backup_count;
    status.last_backup_at = last_backup_at;
    status.backup_dir = backup_dir.to_string_lossy().to_string();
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
            reminded_at TEXT,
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

    ensure_todos_column(conn, "reminded_at", "TEXT")?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_todos_remind_pending
            ON todos(is_completed, reminded_at, remind_at)",
        [],
    )
    .map_err(|e| format!("创建提醒索引失败: {e}"))?;

    let now = now_iso();
    let default_opacity = DEFAULT_BLUR_OPACITY.to_string();
    for (key, value) in [
        ("auto_rollover_overdue", "true"),
        ("reminder_sound_enabled", "true"),
        ("global_shortcut", DEFAULT_GLOBAL_SHORTCUT),
        ("blur_opacity", default_opacity.as_str()),
        ("expand_mode", DEFAULT_EXPAND_MODE),
        ("theme", DEFAULT_THEME),
    ] {
        conn.execute(
            "INSERT OR IGNORE INTO app_settings (key, value, updated_at) VALUES (?1, ?2, ?3)",
            params![key, value, now],
        )
        .map_err(|e| format!("初始化默认设置失败: {e}"))?;
    }

    Ok(())
}

fn ensure_todos_column(conn: &Connection, column: &str, definition: &str) -> Result<(), String> {
    let mut stmt = conn
        .prepare("PRAGMA table_info(todos)")
        .map_err(|e| format!("检查表结构失败: {e}"))?;
    let columns = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| format!("读取表字段失败: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("解析表字段失败: {e}"))?;

    if !columns.iter().any(|name| name == column) {
        conn.execute(
            &format!("ALTER TABLE todos ADD COLUMN {column} {definition}"),
            [],
        )
        .map_err(|e| format!("升级数据库字段 {column} 失败: {e}"))?;
    }
    Ok(())
}

fn map_todo_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TodoItem> {
    Ok(TodoItem {
        id: row.get(0)?,
        title: row.get(1)?,
        scheduled_date: row.get(2)?,
        remind_at: row.get(3)?,
        reminded_at: row.get(4)?,
        is_completed: row.get::<_, i64>(5)? != 0,
        completed_at: row.get(6)?,
        priority: row.get(7)?,
        sort_order: row.get(8)?,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

pub fn list_todos_by_date(conn: &Connection, date: &str) -> Result<Vec<TodoItem>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, scheduled_date, remind_at, reminded_at, is_completed, completed_at,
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
            "SELECT id, title, scheduled_date, remind_at, reminded_at, is_completed, completed_at,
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
            "SELECT id, title, scheduled_date, remind_at, reminded_at, is_completed, completed_at,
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
        "SELECT id, title, scheduled_date, remind_at, reminded_at, is_completed, completed_at,
                priority, sort_order, created_at, updated_at
         FROM todos
         WHERE id = ?1",
        params![id],
        map_todo_row,
    )
    .map_err(|e| format!("未找到指定待办 (id={id}): {e}"))
}

pub fn list_pending_reminder_todos(conn: &Connection) -> Result<Vec<TodoItem>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, scheduled_date, remind_at, reminded_at, is_completed, completed_at,
                    priority, sort_order, created_at, updated_at
             FROM todos
             WHERE is_completed = 0
               AND remind_at IS NOT NULL
               AND TRIM(remind_at) != ''
               AND reminded_at IS NULL
             ORDER BY remind_at ASC, id ASC",
        )
        .map_err(|e| format!("准备待提醒查询语句失败: {e}"))?;

    let rows = stmt
        .query_map([], map_todo_row)
        .map_err(|e| format!("查询待提醒事项失败: {e}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("解析待提醒记录失败: {e}"))
}

pub fn mark_todo_reminded(conn: &Connection, id: i64, reminded_at: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE todos SET reminded_at = ?1 WHERE id = ?2",
        params![reminded_at, id],
    )
    .map_err(|e| format!("更新提醒状态失败: {e}"))?;
    Ok(())
}

pub fn snooze_todo_reminder(conn: &Connection, id: i64, minutes: i64) -> Result<TodoItem, String> {
    let existing = get_todo_by_id(conn, id)?;
    let clamped = minutes.clamp(1, 1440);
    let target = Local::now() + Duration::minutes(clamped);
    let next_date = target.format("%Y-%m-%d").to_string();
    let next_remind = target.format("%Y-%m-%dT%H:%M").to_string();
    let scheduled_date = if existing.scheduled_date < next_date {
        next_date
    } else {
        existing.scheduled_date
    };
    let now = now_iso();

    conn.execute(
        "UPDATE todos
         SET scheduled_date = ?1,
             remind_at = ?2,
             reminded_at = NULL,
             is_completed = 0,
             completed_at = NULL,
             updated_at = ?3
         WHERE id = ?4",
        params![scheduled_date, next_remind, now, id],
    )
    .map_err(|e| format!("延后提醒失败: {e}"))?;

    get_todo_by_id(conn, id)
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
    let existing = get_todo_by_id(conn, payload.id)?;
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
    let reminded_at = if existing.remind_at == remind_at {
        existing.reminded_at
    } else {
        None
    };
    let priority = payload.priority.clamp(0, 2);
    let now = now_iso();

    let affected = conn
        .execute(
            "UPDATE todos
             SET title = ?1, scheduled_date = ?2, remind_at = ?3, reminded_at = ?4, priority = ?5, updated_at = ?6
             WHERE id = ?7",
            params![
                title,
                scheduled_date,
                remind_at,
                reminded_at,
                priority,
                now,
                payload.id
            ],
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
    let mut stmt = conn
        .prepare("SELECT key, value FROM app_settings")
        .map_err(|e| format!("准备读取设置语句失败: {e}"))?;
    let rows = stmt
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .map_err(|e| format!("读取设置失败: {e}"))?;

    let mut map = HashMap::new();
    for pair in rows {
        let (k, v) = pair.map_err(|e| format!("解析设置失败: {e}"))?;
        map.insert(k, v);
    }

    let parse_bool = |key: &str, default: bool| match map.get(key).map(String::as_str) {
        Some("false") | Some("0") => false,
        Some("true") | Some("1") => true,
        _ => default,
    };

    let global_shortcut = map
        .get("global_shortcut")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_GLOBAL_SHORTCUT.to_string());

    let blur_opacity = map
        .get("blur_opacity")
        .and_then(|s| s.trim().parse::<u8>().ok())
        .map(|v| v.clamp(45, 100))
        .unwrap_or(DEFAULT_BLUR_OPACITY);

    let expand_mode = match map.get("expand_mode").map(|s| s.trim()) {
        Some("click") => "click".to_string(),
        _ => DEFAULT_EXPAND_MODE.to_string(),
    };

    let theme = match map.get("theme").map(|s| s.trim()) {
        Some("midnight") => "midnight".to_string(),
        Some("light") => "light".to_string(),
        _ => DEFAULT_THEME.to_string(),
    };

    Ok(AppSettings {
        auto_rollover_overdue: parse_bool("auto_rollover_overdue", true),
        reminder_sound_enabled: parse_bool("reminder_sound_enabled", true),
        global_shortcut,
        blur_opacity,
        expand_mode,
        theme,
    })
}

pub fn update_setting(conn: &Connection, key: &str, value: &str) -> Result<AppSettings, String> {
    let normalized = match key {
        "blur_opacity" => value
            .trim()
            .parse::<u8>()
            .unwrap_or(DEFAULT_BLUR_OPACITY)
            .clamp(45, 100)
            .to_string(),
        "expand_mode" => match value.trim() {
            "click" => "click".to_string(),
            _ => DEFAULT_EXPAND_MODE.to_string(),
        },
        "theme" => match value.trim() {
            "midnight" => "midnight".to_string(),
            "light" => "light".to_string(),
            _ => DEFAULT_THEME.to_string(),
        },
        _ => value.to_string(),
    };
    let now = now_iso();
    conn.execute(
        "INSERT INTO app_settings (key, value, updated_at)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, normalized, now],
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

    #[test]
    fn test_reminder_tracking_and_schema_migration() {
        // Simulate legacy Phase 1 schema without reminded_at column.
        let conn = Connection::open_in_memory().expect("in memory");
        conn.execute_batch(
            "
            CREATE TABLE todos (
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
            CREATE TABLE app_settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            ",
        )
        .expect("legacy schema");

        setup_schema(&conn).expect("migrate schema");

        let settings = get_settings(&conn).expect("settings");
        assert!(settings.reminder_sound_enabled);
        assert_eq!(settings.global_shortcut, DEFAULT_GLOBAL_SHORTCUT);

        let item = create_todo(
            &conn,
            CreateTodoPayload {
                title: "准点开会".to_string(),
                scheduled_date: "2026-12-17".to_string(),
                remind_at: Some("2026-12-17T20:00".to_string()),
                priority: Some(2),
            },
        )
        .expect("create");
        assert!(item.reminded_at.is_none());
        assert_eq!(list_pending_reminder_todos(&conn).unwrap().len(), 1);

        mark_todo_reminded(&conn, item.id, "2026-12-17T20:00:01").expect("mark reminded");
        assert!(list_pending_reminder_todos(&conn).unwrap().is_empty());

        // Editing title without changing remind_at preserves reminded_at.
        let renamed = update_todo(
            &conn,
            UpdateTodoPayload {
                id: item.id,
                title: "准点开会（已改名）".to_string(),
                scheduled_date: "2026-12-17".to_string(),
                remind_at: Some("2026-12-17T20:00".to_string()),
                priority: 2,
            },
        )
        .expect("rename");
        assert!(renamed.reminded_at.is_some());

        // Changing remind_at clears reminded_at so reminder fires again.
        let rescheduled = update_todo(
            &conn,
            UpdateTodoPayload {
                id: item.id,
                title: "准点开会（已改期）".to_string(),
                scheduled_date: "2026-12-17".to_string(),
                remind_at: Some("2026-12-17T21:00".to_string()),
                priority: 2,
            },
        )
        .expect("reschedule");
        assert!(rescheduled.reminded_at.is_none());
        assert_eq!(list_pending_reminder_todos(&conn).unwrap().len(), 1);

        // Snooze clears reminded_at and sets a future remind_at.
        mark_todo_reminded(&conn, item.id, "2026-12-17T21:00:01").expect("mark again");
        let snoozed = snooze_todo_reminder(&conn, item.id, 10).expect("snooze");
        assert!(snoozed.reminded_at.is_none());
        assert!(snoozed.remind_at.is_some());
        assert_eq!(list_pending_reminder_todos(&conn).unwrap().len(), 1);
    }

    #[test]
    fn test_phase4_settings_normalization_and_persistence() {
        let db = init_in_memory().expect("init");
        let conn = db.0.lock().unwrap();

        let defaults = get_settings(&conn).expect("defaults");
        assert_eq!(defaults.blur_opacity, DEFAULT_BLUR_OPACITY);
        assert_eq!(defaults.expand_mode, "hover");
        assert_eq!(defaults.theme, "slate");

        let clamped_low = update_setting(&conn, "blur_opacity", "10").expect("low");
        assert_eq!(clamped_low.blur_opacity, 45);

        let clamped_high = update_setting(&conn, "blur_opacity", "180").expect("high");
        assert_eq!(clamped_high.blur_opacity, 100);

        let click_mode = update_setting(&conn, "expand_mode", "click").expect("click");
        assert_eq!(click_mode.expand_mode, "click");

        let invalid_mode = update_setting(&conn, "expand_mode", "unknown").expect("fallback");
        assert_eq!(invalid_mode.expand_mode, "hover");

        let light_theme = update_setting(&conn, "theme", "light").expect("light");
        assert_eq!(light_theme.theme, "light");

        let midnight_theme = update_setting(&conn, "theme", "midnight").expect("midnight");
        assert_eq!(midnight_theme.theme, "midnight");
    }

    #[test]
    fn test_corrupt_db_quarantine_and_auto_restore_from_backup() {
        let base_dir = std::env::temp_dir().join(format!(
            "todolist-db-protect-{}",
            Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let db_path = base_dir.join("todolist.db");

        // 1. Create healthy DB with a record and take a manual backup.
        {
            let (db, status, backup_dir) =
                init_db_with_protection(&db_path).expect("initial healthy db");
            assert!(!status.recovered);
            let conn = db.0.lock().unwrap();
            create_todo(
                &conn,
                CreateTodoPayload {
                    title: "重要备份验证任务".to_string(),
                    scheduled_date: "2026-12-17".to_string(),
                    remind_at: None,
                    priority: Some(2),
                },
            )
            .expect("create todo");
            create_backup(&conn, &backup_dir).expect("manual backup");
            // Create extra backups to verify pruning caps count at MAX_BACKUPS.
            for _ in 0..6 {
                create_backup(&conn, &backup_dir).expect("extra backup");
            }
            assert_eq!(list_backup_files(&backup_dir).len(), MAX_BACKUPS);
        }

        // 2. Corrupt the live DB file with invalid bytes.
        fs::write(&db_path, b"NOT A VALID SQLITE DATABASE FILE CORRUPTED!!!").expect("corrupt");

        // 3. Re-initialize: should quarantine corrupt DB and restore the saved todo from backup.
        {
            let (db, status, backup_dir) =
                init_db_with_protection(&db_path).expect("recover from backup");
            assert!(status.recovered);
            assert!(status.recovery_notice.is_some());
            let conn = db.0.lock().unwrap();
            let list = list_todos_by_date(&conn, "2026-12-17").expect("list restored");
            assert_eq!(list.len(), 1);
            assert_eq!(list[0].title, "重要备份验证任务");

            let has_quarantine = fs::read_dir(&backup_dir)
                .unwrap()
                .filter_map(Result::ok)
                .any(|e| {
                    e.file_name()
                        .to_str()
                        .map(|n| n.starts_with("todolist.corrupt."))
                        .unwrap_or(false)
                });
            assert!(has_quarantine);
        }

        // 4. Corrupt DB with NO backups available -> should rebuild cleanly without crashing.
        let clean_dir = base_dir.join("no-backup");
        let clean_db = clean_dir.join("todolist.db");
        fs::create_dir_all(&clean_dir).unwrap();
        fs::write(&clean_db, b"BROKEN_HEADER_BYTES").unwrap();
        {
            let (db, status, _) =
                init_db_with_protection(&clean_db).expect("rebuild empty db");
            assert!(status.recovered);
            let conn = db.0.lock().unwrap();
            assert!(list_todos_by_date(&conn, "2026-12-17").unwrap().is_empty());
        }

        let _ = fs::remove_dir_all(&base_dir);
    }

    #[test]
    fn test_bulk_stress_500_todos_and_long_titles() {
        let db = init_in_memory().expect("init");
        let conn = db.0.lock().unwrap();
        let long_title = "超长待办标题测试_".repeat(25);

        for i in 0..500 {
            let date = if i < 200 {
                "2026-12-16"
            } else if i < 400 {
                "2026-12-17"
            } else {
                "2026-12-19"
            };
            create_todo(
                &conn,
                CreateTodoPayload {
                    title: format!("#{i} {long_title}"),
                    scheduled_date: date.to_string(),
                    remind_at: if i % 5 == 0 {
                        Some(format!("{date}T10:{:02}", i % 60))
                    } else {
                        None
                    },
                    priority: Some(i % 3),
                },
            )
            .expect("bulk create");
        }

        let moved = rollover_overdue_todos(&conn, "2026-12-17").expect("rollover");
        assert_eq!(moved, 200);

        let today = list_todos_by_date(&conn, "2026-12-17").expect("list 400 today");
        assert_eq!(today.len(), 400);
        assert!(today[0].title.len() > 200);

        let future = list_future_todos(&conn, "2026-12-17").expect("list 100 future");
        assert_eq!(future.len(), 100);

        let summary = get_todo_summary(&conn, "2026-12-17").expect("summary");
        assert_eq!(summary.total, 400);
        assert_eq!(summary.pending, 400);
        assert!(summary.next_todo.is_some());
    }
}
