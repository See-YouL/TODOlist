import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  CreateTodoPayload,
  DbHealthStatus,
  ShortcutStatus,
  TodoItem,
  TodoSummary,
  UpdateTodoPayload,
} from "../types/todo";

export function formatLocalDate(date: Date): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

export function getTodayDateString(): string {
  return formatLocalDate(new Date());
}

export function addDays(baseDateStr: string, offsetDays: number): string {
  const [y, m, d] = baseDateStr.split("-").map(Number);
  const dt = new Date(y, m - 1, d);
  dt.setDate(dt.getDate() + offsetDays);
  return formatLocalDate(dt);
}

export function formatDisplayDate(dateStr: string, todayStr: string): string {
  const [y, m, d] = dateStr.split("-").map(Number);
  const dt = new Date(y, m - 1, d);
  const weekdays = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
  const weekday = weekdays[dt.getDay()];
  const md = `${String(m).padStart(2, "0")}/${String(d).padStart(2, "0")}`;

  if (dateStr === todayStr) return `今天 · ${md} ${weekday}`;
  if (dateStr === addDays(todayStr, 1)) return `明天 · ${md} ${weekday}`;
  if (dateStr === addDays(todayStr, 2)) return `后天 · ${md} ${weekday}`;
  return `${y}-${md} ${weekday}`;
}

export function extractTimeFromRemindAt(remindAt: string | null): string {
  if (!remindAt) return "";
  const idx = remindAt.indexOf("T");
  if (idx >= 0) {
    return remindAt.slice(idx + 1, idx + 6);
  }
  return remindAt.slice(0, 5);
}

export function combineRemindAt(dateStr: string, timeStr: string): string | null {
  const trimmed = timeStr.trim();
  if (!trimmed) return null;
  return `${dateStr}T${trimmed}`;
}

export function todoListByDate(date: string): Promise<TodoItem[]> {
  return invoke<TodoItem[]>("todo_list_by_date", { date });
}

export function todoListFuture(fromDate: string): Promise<TodoItem[]> {
  return invoke<TodoItem[]>("todo_list_future", { fromDate });
}

export function todoGetSummary(date: string): Promise<TodoSummary> {
  return invoke<TodoSummary>("todo_get_summary", { date });
}

export function todoCreate(payload: CreateTodoPayload): Promise<TodoItem> {
  return invoke<TodoItem>("todo_create", { payload });
}

export function todoToggle(id: number): Promise<TodoItem> {
  return invoke<TodoItem>("todo_toggle", { id });
}

export function todoUpdate(payload: UpdateTodoPayload): Promise<TodoItem> {
  return invoke<TodoItem>("todo_update", { payload });
}

export function todoDelete(id: number): Promise<void> {
  return invoke<void>("todo_delete", { id });
}

export function todoRolloverOverdue(today: string): Promise<number> {
  return invoke<number>("todo_rollover_overdue", { today });
}

export function todoSnoozeReminder(id: number, minutes: number): Promise<TodoItem> {
  return invoke<TodoItem>("todo_snooze_reminder", { id, minutes });
}

export function reminderSendTest(): Promise<void> {
  return invoke<void>("reminder_send_test");
}

export function settingsGet(): Promise<AppSettings> {
  return invoke<AppSettings>("settings_get");
}

export function settingsUpdate(key: string, value: string): Promise<AppSettings> {
  return invoke<AppSettings>("settings_update", { key, value });
}

export function autostartGet(): Promise<boolean> {
  return invoke<boolean>("autostart_get");
}

export function autostartSet(enabled: boolean): Promise<boolean> {
  return invoke<boolean>("autostart_set", { enabled });
}

export function shortcutGet(): Promise<ShortcutStatus> {
  return invoke<ShortcutStatus>("shortcut_get");
}

export function shortcutUpdate(shortcut: string): Promise<ShortcutStatus> {
  return invoke<ShortcutStatus>("shortcut_update", { shortcut });
}

export function windowSetAlwaysOnTop(alwaysOnTop: boolean): Promise<boolean> {
  return invoke<boolean>("window_set_always_on_top", { alwaysOnTop });
}

export function windowResetCenter(): Promise<void> {
  return invoke<void>("window_reset_center");
}

export function dbHealthGet(): Promise<DbHealthStatus> {
  return invoke<DbHealthStatus>("db_health_get");
}

export function dbBackupNow(): Promise<DbHealthStatus> {
  return invoke<DbHealthStatus>("db_backup_now");
}
