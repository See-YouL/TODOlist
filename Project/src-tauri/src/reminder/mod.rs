use crate::db::{self, DbState, TodoItem};
use chrono::{Local, NaiveDateTime};
use serde::Serialize;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::Notify;

/// Cap individual sleep chunks to 1 hour so even silent OS clock jumps
/// without a Win32 broadcast eventually resync with near-zero CPU usage.
const MAX_SLEEP_CHUNK: Duration = Duration::from_secs(3600);
/// Overdue threshold (seconds) beyond which a due reminder is flagged as missed/catch-up.
const MISSED_THRESHOLD_SECS: i64 = 60;

static GLOBAL_NOTIFY: OnceLock<Arc<Notify>> = OnceLock::new();

#[derive(Clone)]
pub struct ReminderState {
    notify: Arc<Notify>,
}

impl ReminderState {
    pub fn reschedule(&self) {
        self.notify.notify_one();
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ReminderTriggeredEvent {
    pub todo: TodoItem,
    pub triggered_at: String,
    pub missed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DueReminder {
    todo: TodoItem,
    missed: bool,
}

#[derive(Debug, PartialEq, Eq)]
struct ReminderPlan {
    due: Vec<DueReminder>,
    next_wait: Option<Duration>,
}

/// Trigger an immediate scheduler wakeup from non-Tauri callbacks (e.g. Win32 power/time hooks).
pub fn notify_system_wake() {
    if let Some(notify) = GLOBAL_NOTIFY.get() {
        notify.notify_one();
    }
}

fn evaluate_reminders(items: Vec<TodoItem>, now: NaiveDateTime) -> ReminderPlan {
    let mut due = Vec::new();
    let mut earliest_future: Option<NaiveDateTime> = None;

    for todo in items {
        let Some(raw) = todo.remind_at.as_deref() else {
            continue;
        };
        let Some(target) = db::parse_remind_datetime(raw) else {
            continue;
        };

        let diff = target.signed_duration_since(now);
        if diff.num_milliseconds() <= 0 {
            let overdue_secs = (-diff.num_seconds()).max(0);
            due.push(DueReminder {
                todo,
                missed: overdue_secs > MISSED_THRESHOLD_SECS,
            });
        } else {
            earliest_future = match earliest_future {
                Some(prev) if prev <= target => Some(prev),
                _ => Some(target),
            };
        }
    }

    let next_wait = earliest_future.map(|target| {
        let millis = target
            .signed_duration_since(now)
            .num_milliseconds()
            .max(50) as u64;
        Duration::from_millis(millis).min(MAX_SLEEP_CHUNK)
    });

    ReminderPlan { due, next_wait }
}

fn format_time_label(remind_at: Option<&str>) -> String {
    let Some(raw) = remind_at else {
        return String::new();
    };
    if let Some(idx) = raw.find('T') {
        let rest = &raw[idx + 1..];
        return rest.chars().take(5).collect();
    }
    raw.chars().take(5).collect()
}

pub fn send_toast(app: &AppHandle, title: &str, body: &str) -> Result<(), String> {
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|e| format!("发送系统通知失败: {e}"))
}

pub fn send_test_reminder(app: &AppHandle) -> Result<(), String> {
    let now_str = db::now_iso();
    let today = Local::now().format("%Y-%m-%d").to_string();
    let title = "待办提醒（测试）";
    let body = "Windows 原生通知与窗口提醒联动正常";

    let toast_res = send_toast(app, title, body);

    let payload = ReminderTriggeredEvent {
        todo: TodoItem {
            id: -1,
            title: "测试提醒：系统通知与窗口视觉提示正常".to_string(),
            scheduled_date: today,
            remind_at: Some(now_str.chars().take(16).collect()),
            reminded_at: Some(now_str.clone()),
            is_completed: false,
            completed_at: None,
            priority: 1,
            sort_order: 0,
            created_at: now_str.clone(),
            updated_at: now_str.clone(),
        },
        triggered_at: now_str,
        missed: false,
    };
    let _ = app.emit("todo:reminder-triggered", payload);

    toast_res
}

pub fn start(app: AppHandle) -> ReminderState {
    let notify = Arc::new(Notify::new());
    let _ = GLOBAL_NOTIFY.set(notify.clone());
    let state = ReminderState {
        notify: notify.clone(),
    };

    tauri::async_runtime::spawn(async move {
        loop {
            let (due_items, next_wait, triggered_at) = {
                let now_local = Local::now();
                let now_naive = now_local.naive_local();
                let now_str = now_local.format("%Y-%m-%dT%H:%M:%S").to_string();

                let db_state = app.state::<DbState>();
                let plan = match db_state.0.lock() {
                    Ok(conn) => match db::list_pending_reminder_todos(&conn) {
                        Ok(items) => {
                            let plan = evaluate_reminders(items, now_naive);
                            for item in &plan.due {
                                let _ = db::mark_todo_reminded(&conn, item.todo.id, &now_str);
                            }
                            plan
                        }
                        Err(_) => ReminderPlan {
                            due: Vec::new(),
                            next_wait: Some(Duration::from_secs(60)),
                        },
                    },
                    Err(_) => ReminderPlan {
                        due: Vec::new(),
                        next_wait: Some(Duration::from_secs(60)),
                    },
                };

                (plan.due, plan.next_wait, now_str)
            };

            for item in due_items {
                let mut todo = item.todo;
                todo.reminded_at = Some(triggered_at.clone());

                let toast_title = if item.missed {
                    "错过提醒（已补发）"
                } else {
                    "待办提醒"
                };
                let time_label = format_time_label(todo.remind_at.as_deref());
                let toast_body = if time_label.is_empty() {
                    todo.title.clone()
                } else {
                    format!("{time_label} · {}", todo.title)
                };

                let _ = send_toast(&app, toast_title, &toast_body);

                let event = ReminderTriggeredEvent {
                    todo,
                    triggered_at: triggered_at.clone(),
                    missed: item.missed,
                };
                let _ = app.emit("todo:reminder-triggered", event);
            }

            match next_wait {
                Some(duration) => {
                    tokio::select! {
                        _ = tokio::time::sleep(duration) => {}
                        _ = notify.notified() => {}
                    }
                }
                None => {
                    notify.notified().await;
                }
            }
        }
    });

    state
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_todo(id: i64, title: &str, remind_at: Option<&str>) -> TodoItem {
        TodoItem {
            id,
            title: title.to_string(),
            scheduled_date: "2026-12-17".to_string(),
            remind_at: remind_at.map(str::to_string),
            reminded_at: None,
            is_completed: false,
            completed_at: None,
            priority: 1,
            sort_order: id,
            created_at: "2026-12-17T08:00:00".to_string(),
            updated_at: "2026-12-17T08:00:00".to_string(),
        }
    }

    #[test]
    fn evaluates_due_missed_and_next_wait_accurately() {
        let now = NaiveDateTime::parse_from_str("2026-12-17T10:00:15", "%Y-%m-%dT%H:%M:%S").unwrap();
        let items = vec![
            // Missed during sleep (20 minutes ago)
            sample_todo(1, "休眠错过任务", Some("2026-12-17T09:40")),
            // On-time due (15 seconds ago)
            sample_todo(2, "准点提醒任务", Some("2026-12-17T10:00")),
            // Upcoming in 45 seconds
            sample_todo(3, "下一条提醒", Some("2026-12-17T10:01:00")),
            // Further in the future (2 hours)
            sample_todo(4, "更晚的提醒", Some("2026-12-17T12:00")),
            // Invalid timestamp ignored safely
            sample_todo(5, "无效格式", Some("not-a-time")),
        ];

        let plan = evaluate_reminders(items, now);
        assert_eq!(plan.due.len(), 2);
        assert_eq!(plan.due[0].todo.id, 1);
        assert!(plan.due[0].missed);
        assert_eq!(plan.due[1].todo.id, 2);
        assert!(!plan.due[1].missed);
        assert_eq!(plan.next_wait, Some(Duration::from_secs(45)));
    }

    #[test]
    fn caps_long_wait_and_handles_empty_queue() {
        let now = NaiveDateTime::parse_from_str("2026-12-17T10:00:00", "%Y-%m-%dT%H:%M:%S").unwrap();

        let empty_plan = evaluate_reminders(vec![], now);
        assert!(empty_plan.due.is_empty());
        assert_eq!(empty_plan.next_wait, None);

        let far_future = vec![sample_todo(1, "明天任务", Some("2026-12-18T10:00"))];
        let capped_plan = evaluate_reminders(far_future, now);
        assert!(capped_plan.due.is_empty());
        assert_eq!(capped_plan.next_wait, Some(MAX_SLEEP_CHUNK));
    }
}
