export type ExpandMode = "hover" | "click";
export type ThemeMode = "slate" | "midnight" | "light";

export interface TodoItem {
  id: number;
  title: string;
  scheduled_date: string; // YYYY-MM-DD
  remind_at: string | null; // YYYY-MM-DDTHH:mm
  reminded_at: string | null;
  is_completed: boolean;
  completed_at: string | null;
  priority: number; // 0 = 普通, 1 = 重要, 2 = 紧急
  sort_order: number;
  created_at: string;
  updated_at: string;
}

export interface TodoSummary {
  date: string;
  total: number;
  completed: number;
  pending: number;
  next_todo: TodoItem | null;
}

export interface AppSettings {
  auto_rollover_overdue: boolean;
  reminder_sound_enabled: boolean;
  global_shortcut: string;
  blur_opacity: number;
  expand_mode: ExpandMode;
  theme: ThemeMode;
}

export interface DbHealthStatus {
  recovered: boolean;
  recovery_notice: string | null;
  backup_count: number;
  last_backup_at: string | null;
  backup_dir: string;
}

export interface ShortcutStatus {
  shortcut: string;
  registered: boolean;
  error: string | null;
}

export interface ReminderTriggeredEvent {
  todo: TodoItem;
  triggered_at: string;
  missed: boolean;
}

export interface CreateTodoPayload {
  title: string;
  scheduled_date: string;
  remind_at: string | null;
  priority: number;
}

export interface UpdateTodoPayload {
  id: number;
  title: string;
  scheduled_date: string;
  remind_at: string | null;
  priority: number;
}
