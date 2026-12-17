<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type {
  AppSettings,
  ReminderTriggeredEvent,
  ShortcutStatus,
  TodoItem,
  TodoSummary,
} from "../types/todo";
import {
  addDays,
  autostartGet,
  autostartSet,
  combineRemindAt,
  extractTimeFromRemindAt,
  formatDisplayDate,
  getTodayDateString,
  reminderSendTest,
  settingsGet,
  settingsUpdate,
  shortcutGet,
  shortcutUpdate,
  todoCreate,
  todoDelete,
  todoGetSummary,
  todoListByDate,
  todoListFuture,
  todoRolloverOverdue,
  todoSnoozeReminder,
  todoToggle,
  todoUpdate,
  windowResetCenter,
  windowSetAlwaysOnTop,
} from "../api/todo";

import DockedBarView from "./DockedBarView.vue";
import { useDock } from "../api/window";

type ActiveTab = "today" | "future";

const appWindow = getCurrentWindow();

const alwaysOnTop = ref(true);
const autostartEnabled = ref(false);
const activeTab = ref<ActiveTab>("today");
const todayStr = ref(getTodayDateString());
const showSettings = ref(false);
const settings = ref<AppSettings>({
  auto_rollover_overdue: true,
  reminder_sound_enabled: true,
  global_shortcut: "Alt+Space",
});
const shortcutStatus = ref<ShortcutStatus>({
  shortcut: "Alt+Space",
  registered: false,
  error: null,
});
const shortcutDraft = ref("Alt+Space");
const shortcutPresets = ["Alt+Space", "Alt+Shift+Space", "Ctrl+Alt+T"];

const quickInputRef = ref<HTMLInputElement | null>(null);
const activeReminders = ref<ReminderTriggeredEvent[]>([]);
const highlightedTodoId = ref<number | null>(null);
let highlightTimer: number | null = null;
const eventUnlisteners: UnlistenFn[] = [];

const todayTodos = ref<TodoItem[]>([]);
const futureTodos = ref<TodoItem[]>([]);
const summary = ref<TodoSummary>({
  date: todayStr.value,
  total: 0,
  completed: 0,
  pending: 0,
  next_todo: null,
});

const loading = ref(false);
const noticeText = ref("");
let noticeTimer: number | null = null;
let midnightTimer: number | null = null;

// 快速创建表单状态
const newTitle = ref("");
const showCreateOptions = ref(false);
const newDate = ref(todayStr.value);
const newRemindTime = ref("");
const newPriority = ref(0);

// 行内编辑状态
const editingId = ref<number | null>(null);
const editTitle = ref("");
const editDate = ref("");
const editRemindTime = ref("");
const editPriority = ref(0);

const grips = {
  n: "inset-x-3 top-0 h-3 cursor-n-resize",
  s: "inset-x-3 bottom-0 h-3 cursor-s-resize",
  w: "inset-y-3 left-0 w-3 cursor-w-resize",
  e: "inset-y-3 right-0 w-3 cursor-e-resize",
  nw: "left-0 top-0 size-4 cursor-nw-resize",
  ne: "right-0 top-0 size-4 cursor-ne-resize",
  sw: "left-0 bottom-0 size-4 cursor-sw-resize",
  se: "right-0 bottom-0 size-4 cursor-se-resize",
};
const { bar, enter, leave, expand, press, move, finish } = useDock(computed(() =>
  showSettings.value || showCreateOptions.value || editingId.value !== null
));

const priorityOptions = [
  { value: 0, label: "普通", dotClass: "bg-slate-400" },
  { value: 1, label: "重要", dotClass: "bg-amber-400" },
  { value: 2, label: "紧急", dotClass: "bg-rose-400" },
];

const progressPercent = computed(() => {
  if (summary.value.total === 0) return 0;
  return Math.round((summary.value.completed / summary.value.total) * 100);
});

const groupedFutureTodos = computed(() => {
  const groups = new Map<string, TodoItem[]>();
  for (const item of futureTodos.value) {
    const list = groups.get(item.scheduled_date) ?? [];
    list.push(item);
    groups.set(item.scheduled_date, list);
  }
  return Array.from(groups.entries()).map(([date, items]) => ({
    date,
    label: formatDisplayDate(date, todayStr.value),
    items,
  }));
});

watch(activeTab, (tab) => {
  if (!showCreateOptions.value) {
    newDate.value = tab === "today" ? todayStr.value : addDays(todayStr.value, 1);
  }
});

function showNotice(text: string) {
  noticeText.value = text;
  if (noticeTimer !== null) {
    window.clearTimeout(noticeTimer);
  }
  noticeTimer = window.setTimeout(() => {
    noticeText.value = "";
    noticeTimer = null;
  }, 2600);
}

async function refreshAll() {
  loading.value = true;
  try {
    const [todayList, futureList, todaySummary] = await Promise.all([
      todoListByDate(todayStr.value),
      todoListFuture(todayStr.value),
      todoGetSummary(todayStr.value),
    ]);
    todayTodos.value = todayList;
    futureTodos.value = futureList;
    summary.value = todaySummary;
  } catch (err) {
    showNotice(`加载失败：${String(err)}`);
  } finally {
    loading.value = false;
  }
}

async function checkAndHandleDayChange(forceRolloverCheck = false) {
  const current = getTodayDateString();
  const changed = current !== todayStr.value;
  if (changed) {
    todayStr.value = current;
    if (!showCreateOptions.value) {
      newDate.value = activeTab.value === "today" ? current : addDays(current, 1);
    }
  }

  if (changed || forceRolloverCheck) {
    if (settings.value.auto_rollover_overdue) {
      const moved = await todoRolloverOverdue(todayStr.value);
      if (moved > 0) {
        showNotice(`已自动顺延 ${moved} 条逾期未完成事项至今日`);
      }
    }
    await refreshAll();
  }
}

function scheduleMidnightRefresh() {
  if (midnightTimer !== null) {
    window.clearTimeout(midnightTimer);
  }
  const now = new Date();
  const nextMidnight = new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate() + 1,
    0,
    0,
    1,
    0
  );
  const delay = Math.max(1000, nextMidnight.getTime() - now.getTime());
  midnightTimer = window.setTimeout(async () => {
    await checkAndHandleDayChange(true);
    scheduleMidnightRefresh();
  }, delay);
}

function handleWindowFocus() {
  void checkAndHandleDayChange(false);
}

function playReminderChime() {
  if (!settings.value.reminder_sound_enabled) return;
  try {
    const AudioCtx = window.AudioContext;
    if (!AudioCtx) return;
    const ctx = new AudioCtx();
    const now = ctx.currentTime;
    const tones = [
      { freq: 880, start: 0, duration: 0.14 },
      { freq: 1174.66, start: 0.14, duration: 0.22 },
    ];
    for (const tone of tones) {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(tone.freq, now + tone.start);
      gain.gain.setValueAtTime(0.001, now + tone.start);
      gain.gain.exponentialRampToValueAtTime(0.12, now + tone.start + 0.02);
      gain.gain.exponentialRampToValueAtTime(
        0.001,
        now + tone.start + tone.duration
      );
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now + tone.start);
      osc.stop(now + tone.start + tone.duration + 0.02);
    }
    window.setTimeout(() => {
      void ctx.close().catch(() => {});
    }, 600);
  } catch {
    // 忽略音频环境不可用错误
  }
}

function spotlightTodo(todo: TodoItem) {
  if (todo.id <= 0) return;
  activeTab.value = todo.scheduled_date > todayStr.value ? "future" : "today";
  highlightedTodoId.value = todo.id;
  if (highlightTimer !== null) {
    window.clearTimeout(highlightTimer);
  }
  highlightTimer = window.setTimeout(() => {
    highlightedTodoId.value = null;
    highlightTimer = null;
  }, 5000);
}

function dismissReminder(todoId: number) {
  activeReminders.value = activeReminders.value.filter(
    (entry) => entry.todo.id !== todoId
  );
}

async function completeFromReminder(event: ReminderTriggeredEvent) {
  dismissReminder(event.todo.id);
  if (event.todo.id <= 0) return;
  try {
    const updated = await todoToggle(event.todo.id);
    if (!updated.is_completed) {
      await todoToggle(event.todo.id);
    }
    showNotice(`已完成「${event.todo.title}」`);
    await refreshAll();
  } catch (err) {
    showNotice(`标记完成失败：${String(err)}`);
  }
}

async function snoozeFromReminder(event: ReminderTriggeredEvent, minutes = 10) {
  dismissReminder(event.todo.id);
  if (event.todo.id <= 0) return;
  try {
    await todoSnoozeReminder(event.todo.id, minutes);
    showNotice(`已延后 ${minutes} 分钟再次提醒`);
    await refreshAll();
  } catch (err) {
    showNotice(`延后提醒失败：${String(err)}`);
  }
}

async function focusQuickInput() {
  showSettings.value = false;
  await nextTick();
  quickInputRef.value?.focus();
  quickInputRef.value?.select();
}

onMounted(async () => {
  try {
    alwaysOnTop.value = await appWindow.isAlwaysOnTop();
  } catch {
    alwaysOnTop.value = true;
  }

  try {
    settings.value = await settingsGet();
    shortcutDraft.value = settings.value.global_shortcut;
  } catch {
    settings.value = {
      auto_rollover_overdue: true,
      reminder_sound_enabled: true,
      global_shortcut: "Alt+Space",
    };
  }

  try {
    autostartEnabled.value = await autostartGet();
  } catch {
    autostartEnabled.value = false;
  }

  try {
    shortcutStatus.value = await shortcutGet();
    shortcutDraft.value =
      shortcutStatus.value.shortcut || settings.value.global_shortcut;
  } catch {
    shortcutStatus.value = {
      shortcut: settings.value.global_shortcut,
      registered: false,
      error: null,
    };
  }

  eventUnlisteners.push(
    await listen<ReminderTriggeredEvent>("todo:reminder-triggered", (ev) => {
      const payload = ev.payload;
      activeReminders.value = [
        payload,
        ...activeReminders.value.filter(
          (item) => item.todo.id !== payload.todo.id
        ),
      ].slice(0, 5);
      spotlightTodo(payload.todo);
      playReminderChime();
      void refreshAll();
    }),
    await listen("app:quick-add", () => {
      void focusQuickInput();
    }),
    await listen<boolean>("app:always-on-top-changed", (ev) => {
      alwaysOnTop.value = Boolean(ev.payload);
    }),
    await listen<boolean>("app:autostart-changed", (ev) => {
      autostartEnabled.value = Boolean(ev.payload);
    })
  );

  await checkAndHandleDayChange(true);
  scheduleMidnightRefresh();
  window.addEventListener("focus", handleWindowFocus);
});

onUnmounted(() => {
  window.removeEventListener("focus", handleWindowFocus);
  for (const unlisten of eventUnlisteners) {
    unlisten();
  }
  if (midnightTimer !== null) {
    window.clearTimeout(midnightTimer);
  }
  if (noticeTimer !== null) {
    window.clearTimeout(noticeTimer);
  }
  if (highlightTimer !== null) {
    window.clearTimeout(highlightTimer);
  }
});

async function toggleAlwaysOnTop() {
  const next = !alwaysOnTop.value;
  try {
    alwaysOnTop.value = await windowSetAlwaysOnTop(next);
  } catch {
    await appWindow.setAlwaysOnTop(next);
    alwaysOnTop.value = next;
  }
}

async function toggleAutostart() {
  const next = !autostartEnabled.value;
  try {
    autostartEnabled.value = await autostartSet(next);
    showNotice(autostartEnabled.value ? "已开启开机自启" : "已关闭开机自启");
  } catch (err) {
    showNotice(`设置开机自启失败：${String(err)}`);
  }
}

async function toggleReminderSound() {
  const nextVal = !settings.value.reminder_sound_enabled;
  try {
    settings.value = await settingsUpdate("reminder_sound_enabled", String(nextVal));
    showNotice(nextVal ? "已开启提醒提示音" : "已关闭提醒提示音");
  } catch (err) {
    showNotice(`保存设置失败：${String(err)}`);
  }
}

async function applyGlobalShortcut(value?: string) {
  const target = (value ?? shortcutDraft.value).trim();
  shortcutDraft.value = target;
  try {
    const status = await shortcutUpdate(target);
    shortcutStatus.value = status;
    if (status.registered) {
      settings.value.global_shortcut = status.shortcut;
      showNotice(`全局快捷键已更新为 ${status.shortcut}`);
    } else if (!target) {
      settings.value.global_shortcut = "";
      showNotice("已禁用全局呼出快捷键");
    } else {
      showNotice(status.error || "快捷键注册失败，请尝试其他组合");
    }
  } catch (err) {
    showNotice(`更新快捷键失败：${String(err)}`);
  }
}

async function handleSendTestReminder() {
  try {
    await reminderSendTest();
    showNotice("已发送测试通知与窗口提醒");
  } catch (err) {
    showNotice(`发送测试通知失败：${String(err)}`);
  }
}

async function handleResetCenter() {
  try {
    await windowResetCenter();
    showNotice("已恢复窗口居中位置");
  } catch (err) {
    showNotice(`恢复位置失败：${String(err)}`);
  }
}

async function hideToTray() {
  await appWindow.hide();
}

async function quitApp() {
  await invoke("quit_app");
}

function showDockHelp() {
  showNotice("拖动标题栏贴边，拖动四边或四角调整大小");
}

async function toggleAutoRollover() {
  const nextVal = !settings.value.auto_rollover_overdue;
  try {
    settings.value = await settingsUpdate("auto_rollover_overdue", String(nextVal));
    showNotice(nextVal ? "已开启昨日未完成自动顺延" : "已关闭昨日未完成自动顺延");
  } catch (err) {
    showNotice(`保存设置失败：${String(err)}`);
  }
}

async function triggerManualRollover() {
  try {
    const moved = await todoRolloverOverdue(todayStr.value);
    if (moved > 0) {
      showNotice(`已顺延 ${moved} 条历史未完成事项到今天`);
      await refreshAll();
    } else {
      showNotice("没有需要顺延的历史未完成事项");
    }
  } catch (err) {
    showNotice(`顺延失败：${String(err)}`);
  }
}

function setQuickDate(offsetDays: number) {
  newDate.value = addDays(todayStr.value, offsetDays);
}

async function handleCreateTodo() {
  const title = newTitle.value.trim();
  if (!title) return;

  const targetDate = newDate.value || todayStr.value;
  const remindAt = combineRemindAt(targetDate, newRemindTime.value);

  try {
    await todoCreate({
      title,
      scheduled_date: targetDate,
      remind_at: remindAt,
      priority: newPriority.value,
    });
    newTitle.value = "";
    newRemindTime.value = "";
    newPriority.value = 0;
    if (targetDate > todayStr.value && activeTab.value === "today") {
      showNotice(`已添加到未来日程（${targetDate}）`);
    }
    if (!showCreateOptions.value) {
      newDate.value = activeTab.value === "today" ? todayStr.value : addDays(todayStr.value, 1);
    }
    await refreshAll();
  } catch (err) {
    showNotice(`创建失败：${String(err)}`);
  }
}

async function handleToggleTodo(item: TodoItem) {
  try {
    const updated = await todoToggle(item.id);
    if (updated.is_completed) {
      showNotice("已完成，再次点击可撤销");
    }
    await refreshAll();
  } catch (err) {
    showNotice(`更新状态失败：${String(err)}`);
  }
}

function startEdit(item: TodoItem) {
  editingId.value = item.id;
  editTitle.value = item.title;
  editDate.value = item.scheduled_date;
  editRemindTime.value = extractTimeFromRemindAt(item.remind_at);
  editPriority.value = item.priority;
}

function cancelEdit() {
  editingId.value = null;
}

async function saveEdit(item: TodoItem) {
  const title = editTitle.value.trim();
  if (!title) {
    showNotice("待办标题不能为空");
    return;
  }
  const dateStr = editDate.value || item.scheduled_date;
  try {
    await todoUpdate({
      id: item.id,
      title,
      scheduled_date: dateStr,
      remind_at: combineRemindAt(dateStr, editRemindTime.value),
      priority: editPriority.value,
    });
    editingId.value = null;
    await refreshAll();
  } catch (err) {
    showNotice(`保存失败：${String(err)}`);
  }
}

async function moveToToday(item: TodoItem) {
  try {
    const timeStr = extractTimeFromRemindAt(item.remind_at);
    await todoUpdate({
      id: item.id,
      title: item.title,
      scheduled_date: todayStr.value,
      remind_at: combineRemindAt(todayStr.value, timeStr),
      priority: item.priority,
    });
    showNotice("已移至今日清单");
    await refreshAll();
  } catch (err) {
    showNotice(`移动失败：${String(err)}`);
  }
}

async function handleDeleteTodo(id: number) {
  try {
    await todoDelete(id);
    if (editingId.value === id) {
      editingId.value = null;
    }
    await refreshAll();
  } catch (err) {
    showNotice(`删除失败：${String(err)}`);
  }
}

function priorityBadge(priority: number): { label: string; cls: string } | null {
  if (priority === 2) {
    return { label: "紧急", cls: "bg-rose-500/20 text-rose-300 border-rose-400/30" };
  }
  if (priority === 1) {
    return { label: "重要", cls: "bg-amber-500/20 text-amber-300 border-amber-400/30" };
  }
  return null;
}
</script>

<template>
  <div
    class="relative h-screen w-screen bg-transparent" :class="{ 'p-2': !bar }"
    @mouseenter="enter" @mouseleave="leave"
    @pointerdown="press" @pointermove="move" @pointerup="finish"
    @pointercancel="finish" @lostpointercapture="finish"
  >
    <template v-if="!bar">
      <div v-for="(classes, direction) in grips" :key="direction"
        :data-grip="direction" aria-hidden="true"
        class="absolute z-50 touch-none" :class="classes" />
    </template>
    <DockedBarView
      v-if="bar"
      :edge="bar"
      :summary="summary"
      :alert-reminder="activeReminders[0] ?? null"
      @expand="expand"
    />
    <div v-show="!bar"
      class="relative flex h-full w-full flex-col overflow-hidden rounded-2xl border border-white/15 bg-slate-900/92 text-slate-100 shadow-2xl backdrop-blur-md"
    >
      <!-- 顶部极简栏（支持拖拽） -->
      <header
        data-grip="drag"
        class="flex h-11 touch-none cursor-grab active:cursor-grabbing shrink-0 items-center justify-between border-b border-white/10 px-2.5"
      >
        <div class="flex items-center gap-1">
          <button
            type="button"
            class="flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-xs font-medium transition-colors"
            :class="
              activeTab === 'today'
                ? 'bg-emerald-500/20 text-emerald-300'
                : 'text-slate-400 hover:bg-white/10 hover:text-slate-200'
            "
            @click="activeTab = 'today'"
          >
            <span>今日</span>
            <span
              class="rounded-full px-1.5 py-0.2 text-[10px]"
              :class="
                activeTab === 'today'
                  ? 'bg-emerald-400/20 text-emerald-200'
                  : 'bg-white/10 text-slate-300'
              "
            >
              {{ summary.completed }}/{{ summary.total }}
            </span>
          </button>

          <button
            type="button"
            class="flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-xs font-medium transition-colors"
            :class="
              activeTab === 'future'
                ? 'bg-sky-500/20 text-sky-300'
                : 'text-slate-400 hover:bg-white/10 hover:text-slate-200'
            "
            @click="activeTab = 'future'"
          >
            <span>未来</span>
            <span
              v-if="futureTodos.length > 0"
              class="rounded-full px-1.5 py-0.2 text-[10px]"
              :class="
                activeTab === 'future'
                  ? 'bg-sky-400/20 text-sky-200'
                  : 'bg-white/10 text-slate-300'
              "
            >
              {{ futureTodos.length }}
            </span>
          </button>
        </div>

        <div class="flex items-center gap-0.5">
          <button
            type="button"
            :title="alwaysOnTop ? '取消置顶' : '窗口置顶'"
            class="flex h-7 w-7 items-center justify-center rounded-lg text-xs transition-colors"
            :class="
              alwaysOnTop
                ? 'bg-emerald-500/20 text-emerald-300 hover:bg-emerald-500/30'
                : 'text-slate-400 hover:bg-white/10 hover:text-slate-200'
            "
            @click="toggleAlwaysOnTop"
          >
            <svg class="h-3.5 w-3.5" viewBox="0 0 24 24" fill="currentColor">
              <path
                d="M16 3a1 1 0 0 1 .707.293l4 4a1 1 0 0 1-1.08 1.63l-2.09-.836-3.713 3.713.68 3.4a1 1 0 0 1-1.688.902l-3.109-3.109-5.001 5.001a1 1 0 1 1-1.414-1.414l5.001-5.001-3.109-3.109a1 1 0 0 1 .902-1.688l3.4.68 3.713-3.713-.836-2.09A1 1 0 0 1 16 3Z"
              />
            </svg>
          </button>

          <button
            type="button"
            title="拖动与缩放说明"
            class="flex h-7 w-7 items-center justify-center rounded-lg text-slate-400 transition-colors hover:bg-white/10 hover:text-slate-100"
            @click="showDockHelp"
          >
            <svg
              class="h-3.5 w-3.5"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            >
              <rect x="3" y="4" width="18" height="16" rx="2" />
              <line x1="3" y1="9" x2="21" y2="9" />
            </svg>
          </button>

          <button
            type="button"
            title="设置"
            class="flex h-7 w-7 items-center justify-center rounded-lg transition-colors"
            :class="
              showSettings
                ? 'bg-white/15 text-white'
                : 'text-slate-400 hover:bg-white/10 hover:text-slate-100'
            "
            @click="showSettings = !showSettings"
          >
            <svg
              class="h-3.5 w-3.5"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            >
              <circle cx="12" cy="12" r="3" />
              <path
                d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9c.2.64.77 1.09 1.44 1.1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"
              />
            </svg>
          </button>

          <button
            type="button"
            title="隐藏到系统托盘"
            class="flex h-7 w-7 items-center justify-center rounded-lg text-slate-400 transition-colors hover:bg-white/10 hover:text-slate-100"
            @click="hideToTray"
          >
            &minus;
          </button>

          <button
            type="button"
            title="退出应用"
            class="flex h-7 w-7 items-center justify-center rounded-lg text-slate-400 transition-colors hover:bg-rose-500/20 hover:text-rose-300"
            @click="quitApp"
          >
            &times;
          </button>
        </div>
      </header>

      <!-- 设置面板 -->
      <div
        v-if="showSettings"
        class="todo-scroll max-h-72 space-y-2.5 overflow-y-auto border-b border-white/10 bg-slate-800/95 px-3 py-2.5 text-xs"
      >
        <div class="flex items-center justify-between gap-2">
          <div>
            <p class="font-medium text-slate-100">昨日未完成自动顺延</p>
            <p class="text-[11px] text-slate-400">
              启动或跨天零点时自动移至今日清单
            </p>
          </div>
          <button
            type="button"
            class="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors"
            :class="
              settings.auto_rollover_overdue ? 'bg-emerald-500' : 'bg-slate-600'
            "
            @click="toggleAutoRollover"
          >
            <span
              class="inline-block h-3.5 w-3.5 transform rounded-full bg-white transition-transform"
              :class="
                settings.auto_rollover_overdue
                  ? 'translate-x-4.5'
                  : 'translate-x-1'
              "
            />
          </button>
        </div>

        <div class="flex items-center justify-between border-t border-white/10 pt-2">
          <div>
            <p class="font-medium text-slate-100">开机自启</p>
            <p class="text-[11px] text-slate-400">
              随 Windows 登录自动后台启动（与托盘同步）
            </p>
          </div>
          <button
            type="button"
            class="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors"
            :class="autostartEnabled ? 'bg-emerald-500' : 'bg-slate-600'"
            @click="toggleAutostart"
          >
            <span
              class="inline-block h-3.5 w-3.5 transform rounded-full bg-white transition-transform"
              :class="autostartEnabled ? 'translate-x-4.5' : 'translate-x-1'"
            />
          </button>
        </div>

        <div class="flex items-center justify-between border-t border-white/10 pt-2">
          <div>
            <p class="font-medium text-slate-100">提醒提示音</p>
            <p class="text-[11px] text-slate-400">
              到点通知时播放轻提示音并高亮窗口
            </p>
          </div>
          <button
            type="button"
            class="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors"
            :class="
              settings.reminder_sound_enabled ? 'bg-emerald-500' : 'bg-slate-600'
            "
            @click="toggleReminderSound"
          >
            <span
              class="inline-block h-3.5 w-3.5 transform rounded-full bg-white transition-transform"
              :class="
                settings.reminder_sound_enabled
                  ? 'translate-x-4.5'
                  : 'translate-x-1'
              "
            />
          </button>
        </div>

        <div class="space-y-1.5 border-t border-white/10 pt-2">
          <div class="flex items-center justify-between">
            <p class="font-medium text-slate-100">全局呼出快捷键</p>
            <span
              class="rounded px-1.5 py-0.5 text-[10px]"
              :class="
                shortcutStatus.registered
                  ? 'bg-emerald-500/20 text-emerald-300'
                  : 'bg-amber-500/20 text-amber-300'
              "
            >
              {{ shortcutStatus.registered ? "已生效" : "未生效" }}
            </span>
          </div>
          <div class="flex items-center gap-1.5">
            <input
              v-model="shortcutDraft"
              type="text"
              placeholder="如 Alt+Space"
              class="min-w-0 flex-1 rounded-md border border-white/10 bg-slate-900 px-2 py-1 text-[11px] text-slate-100 outline-none select-text focus:border-emerald-400/50"
              @keyup.enter="applyGlobalShortcut()"
            />
            <button
              type="button"
              class="shrink-0 rounded-md bg-emerald-500/20 px-2 py-1 text-[11px] text-emerald-300 transition-colors hover:bg-emerald-500/30"
              @click="applyGlobalShortcut()"
            >
              应用
            </button>
          </div>
          <div class="flex flex-wrap gap-1">
            <button
              v-for="preset in shortcutPresets"
              :key="preset"
              type="button"
              class="rounded px-1.5 py-0.5 text-[10px] transition-colors"
              :class="
                shortcutStatus.shortcut === preset && shortcutStatus.registered
                  ? 'bg-emerald-500/25 text-emerald-200'
                  : 'bg-white/8 text-slate-300 hover:bg-white/15'
              "
              @click="applyGlobalShortcut(preset)"
            >
              {{ preset }}
            </button>
          </div>
          <p v-if="shortcutStatus.error" class="text-[10px] text-amber-300">
            {{ shortcutStatus.error }}
          </p>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-1.5 border-t border-white/10 pt-2">
          <button
            type="button"
            class="rounded-md bg-white/10 px-2 py-1 text-[11px] text-slate-200 transition-colors hover:bg-white/20"
            @click="triggerManualRollover"
          >
            立即顺延
          </button>
          <button
            type="button"
            class="rounded-md bg-amber-500/20 px-2 py-1 text-[11px] text-amber-200 transition-colors hover:bg-amber-500/30"
            @click="handleSendTestReminder"
          >
            测试提醒
          </button>
          <button
            type="button"
            class="rounded-md bg-sky-500/20 px-2 py-1 text-[11px] text-sky-200 transition-colors hover:bg-sky-500/30"
            @click="handleResetCenter"
          >
            恢复居中
          </button>
        </div>
      </div>

      <!-- 到点提醒横幅 -->
      <div
        v-if="activeReminders.length > 0"
        class="shrink-0 space-y-1.5 border-b border-amber-400/25 bg-amber-500/12 px-3 py-2 text-xs"
      >
        <div
          v-for="entry in activeReminders"
          :key="`${entry.todo.id}-${entry.triggered_at}`"
          class="rounded-xl border border-amber-400/35 bg-slate-900/85 px-2.5 py-2 shadow-sm"
        >
          <div class="flex items-start justify-between gap-2">
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-1.5 text-[10px]">
                <span
                  class="rounded px-1.5 py-0.5 font-medium"
                  :class="
                    entry.missed
                      ? 'bg-rose-500/25 text-rose-200'
                      : 'bg-amber-500/25 text-amber-200'
                  "
                >
                  {{ entry.missed ? "休眠补发" : "到点提醒" }}
                </span>
                <span
                  v-if="entry.todo.remind_at"
                  class="tabular-nums text-amber-200/90"
                >
                  {{ extractTimeFromRemindAt(entry.todo.remind_at) }}
                </span>
              </div>
              <p class="mt-1 truncate text-xs font-medium text-amber-50">
                {{ entry.todo.title }}
              </p>
            </div>
            <button
              type="button"
              title="关闭提醒"
              class="shrink-0 rounded px-1 text-xs text-slate-400 hover:bg-white/10 hover:text-slate-100"
              @click="dismissReminder(entry.todo.id)"
            >
              &times;
            </button>
          </div>

          <div class="mt-1.5 flex items-center justify-end gap-1.5 text-[10px]">
            <template v-if="entry.todo.id > 0">
              <button
                type="button"
                class="rounded-md bg-white/10 px-2 py-0.5 text-slate-200 hover:bg-white/20"
                @click="spotlightTodo(entry.todo)"
              >
                定位
              </button>
              <button
                type="button"
                class="rounded-md bg-amber-500/20 px-2 py-0.5 text-amber-200 hover:bg-amber-500/30"
                @click="snoozeFromReminder(entry, 10)"
              >
                延后 10 分钟
              </button>
              <button
                type="button"
                class="rounded-md bg-emerald-500 px-2 py-0.5 font-medium text-slate-950 hover:bg-emerald-400"
                @click="completeFromReminder(entry)"
              >
                完成
              </button>
            </template>
            <button
              v-else
              type="button"
              class="rounded-md bg-amber-500/25 px-2 py-0.5 text-amber-100 hover:bg-amber-500/35"
              @click="dismissReminder(entry.todo.id)"
            >
              知道了
            </button>
          </div>
        </div>
      </div>

      <!-- 日期进度概览 -->
      <div class="shrink-0 px-3 pt-2.5 pb-2">
        <div class="flex items-center justify-between text-xs">
          <span class="font-medium text-slate-200">
            {{
              activeTab === "today"
                ? formatDisplayDate(todayStr, todayStr)
                : "未来日程规划"
            }}
          </span>
          <span v-if="activeTab === 'today'" class="text-[11px] text-slate-400">
            待办 {{ summary.pending }} 项 · {{ progressPercent }}%
          </span>
          <span v-else class="text-[11px] text-slate-400">
            共 {{ futureTodos.length }} 项待流转
          </span>
        </div>
        <div
          v-if="activeTab === 'today'"
          class="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-white/10"
        >
          <div
            class="h-full rounded-full bg-emerald-400 transition-all duration-300"
            :style="{ width: `${progressPercent}%` }"
          />
        </div>
      </div>

      <!-- 快速输入区 -->
      <div class="shrink-0 px-3 pb-2.5">
        <form
          class="rounded-xl border border-white/10 bg-white/5 p-2 transition-colors focus-within:border-emerald-400/50"
          @submit.prevent="handleCreateTodo"
        >
          <div class="flex items-center gap-1.5">
            <input
              ref="quickInputRef"
              v-model="newTitle"
              type="text"
              :placeholder="
                activeTab === 'today'
                  ? '添加今日待办，回车直接创建...'
                  : '添加未来日程事项，回车创建...'
              "
              class="min-w-0 flex-1 bg-transparent px-1 py-0.5 text-xs text-slate-100 placeholder-slate-400 outline-none select-text"
            />
            <button
              type="button"
              title="设置日期、提醒时间与优先级"
              class="flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-xs transition-colors"
              :class="
                showCreateOptions || newRemindTime || newDate !== todayStr || newPriority > 0
                  ? 'bg-emerald-500/20 text-emerald-300'
                  : 'text-slate-400 hover:bg-white/10 hover:text-slate-200'
              "
              @click="showCreateOptions = !showCreateOptions"
            >
              <svg
                class="h-3.5 w-3.5"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
              >
                <rect x="3" y="4" width="18" height="18" rx="2" />
                <line x1="16" y1="2" x2="16" y2="6" />
                <line x1="8" y1="2" x2="8" y2="6" />
                <line x1="3" y1="10" x2="21" y2="10" />
              </svg>
            </button>
            <button
              type="submit"
              :disabled="!newTitle.trim()"
              class="shrink-0 rounded-lg bg-emerald-500 px-2.5 py-1 text-xs font-medium text-slate-950 transition-opacity hover:bg-emerald-400 disabled:cursor-not-allowed disabled:opacity-40"
            >
              添加
            </button>
          </div>

          <!-- 展开的日期 / 提醒 / 优先级选项 -->
          <div
            v-if="showCreateOptions"
            class="mt-2 space-y-2 border-t border-white/10 pt-2 text-[11px]"
          >
            <div class="flex flex-wrap items-center gap-1">
              <button
                type="button"
                class="rounded-md px-2 py-0.5 transition-colors"
                :class="
                  newDate === todayStr
                    ? 'bg-emerald-500/25 text-emerald-200'
                    : 'bg-white/5 text-slate-300 hover:bg-white/10'
                "
                @click="setQuickDate(0)"
              >
                今天
              </button>
              <button
                type="button"
                class="rounded-md px-2 py-0.5 transition-colors"
                :class="
                  newDate === addDays(todayStr, 1)
                    ? 'bg-sky-500/25 text-sky-200'
                    : 'bg-white/5 text-slate-300 hover:bg-white/10'
                "
                @click="setQuickDate(1)"
              >
                明天
              </button>
              <button
                type="button"
                class="rounded-md px-2 py-0.5 transition-colors"
                :class="
                  newDate === addDays(todayStr, 2)
                    ? 'bg-sky-500/25 text-sky-200'
                    : 'bg-white/5 text-slate-300 hover:bg-white/10'
                "
                @click="setQuickDate(2)"
              >
                后天
              </button>
              <input
                v-model="newDate"
                type="date"
                class="ml-auto rounded-md border border-white/10 bg-slate-800/90 px-1.5 py-0.5 text-[11px] text-slate-200 outline-none select-text"
              />
            </div>

            <div class="flex items-center justify-between gap-2">
              <label class="flex items-center gap-1.5 text-slate-400">
                <span>提醒</span>
                <input
                  v-model="newRemindTime"
                  type="time"
                  class="rounded-md border border-white/10 bg-slate-800/90 px-1.5 py-0.5 text-[11px] text-slate-200 outline-none select-text"
                />
              </label>

              <div class="flex items-center gap-1">
                <button
                  v-for="opt in priorityOptions"
                  :key="opt.value"
                  type="button"
                  class="flex items-center gap-1 rounded-md px-1.5 py-0.5 transition-colors"
                  :class="
                    newPriority === opt.value
                      ? 'bg-white/15 text-white'
                      : 'text-slate-400 hover:bg-white/10'
                  "
                  @click="newPriority = opt.value"
                >
                  <span class="h-1.5 w-1.5 rounded-full" :class="opt.dotClass" />
                  <span>{{ opt.label }}</span>
                </button>
              </div>
            </div>
          </div>
        </form>
      </div>

      <!-- 主列表区域 -->
      <main class="todo-scroll flex-1 overflow-y-auto px-3 pb-2">
        <!-- 今日视图 -->
        <template v-if="activeTab === 'today'">
          <div
            v-if="!loading && todayTodos.length === 0"
            class="flex h-full flex-col items-center justify-center text-center text-slate-400"
          >
            <div
              class="mb-2 flex h-10 w-10 items-center justify-center rounded-full bg-white/5 text-emerald-400"
            >
              &#10003;
            </div>
            <p class="text-xs font-medium text-slate-300">今日暂无待办</p>
            <p class="mt-1 text-[11px] text-slate-500">
              在上方输入框键入内容并回车即可快速记录
            </p>
          </div>

          <TransitionGroup
            v-else
            name="todo-list"
            tag="ul"
            class="space-y-1.5"
          >
            <li
              v-for="item in todayTodos"
              :key="item.id"
              class="group rounded-xl border px-2.5 py-2 transition-colors"
              :class="
                highlightedTodoId === item.id
                  ? 'border-amber-400/70 bg-amber-500/15'
                  : 'border-white/8 bg-white/5 hover:border-white/15 hover:bg-white/8'
              "
            >
              <!-- 编辑模式 -->
              <div v-if="editingId === item.id" class="space-y-2">
                <input
                  v-model="editTitle"
                  type="text"
                  class="w-full rounded-lg border border-emerald-400/50 bg-slate-800 px-2 py-1 text-xs text-white outline-none select-text"
                  @keyup.enter="saveEdit(item)"
                  @keyup.esc="cancelEdit"
                />
                <div class="flex flex-wrap items-center gap-1.5 text-[11px]">
                  <input
                    v-model="editDate"
                    type="date"
                    class="rounded-md border border-white/10 bg-slate-800 px-1.5 py-0.5 text-slate-200 outline-none select-text"
                  />
                  <input
                    v-model="editRemindTime"
                    type="time"
                    class="rounded-md border border-white/10 bg-slate-800 px-1.5 py-0.5 text-slate-200 outline-none select-text"
                  />
                  <select
                    v-model.number="editPriority"
                    class="rounded-md border border-white/10 bg-slate-800 px-1.5 py-0.5 text-slate-200 outline-none"
                  >
                    <option :value="0">普通</option>
                    <option :value="1">重要</option>
                    <option :value="2">紧急</option>
                  </select>
                </div>
                <div class="flex justify-end gap-1.5 text-[11px]">
                  <button
                    type="button"
                    class="rounded-md bg-white/10 px-2 py-0.5 text-slate-300 hover:bg-white/15"
                    @click="cancelEdit"
                  >
                    取消
                  </button>
                  <button
                    type="button"
                    class="rounded-md bg-emerald-500 px-2.5 py-0.5 font-medium text-slate-950 hover:bg-emerald-400"
                    @click="saveEdit(item)"
                  >
                    保存
                  </button>
                </div>
              </div>

              <!-- 展示模式 -->
              <div v-else class="flex items-start gap-2">
                <button
                  type="button"
                  :title="item.is_completed ? '撤销完成' : '标记完成'"
                  class="mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-md border transition-colors"
                  :class="
                    item.is_completed
                      ? 'border-emerald-400 bg-emerald-500 text-slate-950'
                      : 'border-slate-500 hover:border-emerald-400'
                  "
                  @click="handleToggleTodo(item)"
                >
                  <span v-if="item.is_completed" class="text-[10px] font-bold">
                    &#10003;
                  </span>
                </button>

                <div
                  class="min-w-0 flex-1"
                  @dblclick="startEdit(item)"
                >
                  <p
                    class="break-words text-xs leading-snug transition-all"
                    :class="
                      item.is_completed
                        ? 'text-slate-500 line-through'
                        : 'text-slate-100'
                    "
                  >
                    {{ item.title }}
                  </p>
                  <div
                    v-if="item.remind_at || item.priority > 0"
                    class="mt-1 flex flex-wrap items-center gap-1.5 text-[10px]"
                  >
                    <span
                      v-if="priorityBadge(item.priority)"
                      class="rounded border px-1 py-0.2"
                      :class="priorityBadge(item.priority)?.cls"
                    >
                      {{ priorityBadge(item.priority)?.label }}
                    </span>
                    <span
                      v-if="item.remind_at"
                      class="rounded bg-white/8 px-1.5 py-0.2 text-slate-300"
                    >
                      &#9200; {{ extractTimeFromRemindAt(item.remind_at) }}
                    </span>
                  </div>
                </div>

                <div
                  class="flex shrink-0 items-center gap-0.5 opacity-0 transition-opacity group-hover:opacity-100"
                >
                  <button
                    type="button"
                    title="编辑"
                    class="rounded p-1 text-[11px] text-slate-400 hover:bg-white/10 hover:text-slate-100"
                    @click="startEdit(item)"
                  >
                    &#9998;
                  </button>
                  <button
                    type="button"
                    title="删除"
                    class="rounded p-1 text-[11px] text-slate-400 hover:bg-rose-500/20 hover:text-rose-300"
                    @click="handleDeleteTodo(item.id)"
                  >
                    &times;
                  </button>
                </div>
              </div>
            </li>
          </TransitionGroup>
        </template>

        <!-- 未来日程视图 -->
        <template v-else>
          <div
            v-if="!loading && groupedFutureTodos.length === 0"
            class="flex h-full flex-col items-center justify-center text-center text-slate-400"
          >
            <p class="text-xs font-medium text-slate-300">暂无未来日程</p>
            <p class="mt-1 text-[11px] text-slate-500">
              提前安排未来待办，到期将自动流转至今日清单
            </p>
          </div>

          <div v-else class="space-y-3">
            <section
              v-for="group in groupedFutureTodos"
              :key="group.date"
              class="space-y-1.5"
            >
              <h3
                class="flex items-center justify-between px-1 text-[11px] font-medium text-sky-300"
              >
                <span>{{ group.label }}</span>
                <span class="text-slate-500">{{ group.items.length }} 项</span>
              </h3>

              <TransitionGroup name="todo-list" tag="ul" class="space-y-1.5">
                <li
                  v-for="item in group.items"
                  :key="item.id"
                  class="group rounded-xl border px-2.5 py-2 transition-colors"
                  :class="
                    highlightedTodoId === item.id
                      ? 'border-amber-400/70 bg-amber-500/15'
                      : 'border-white/8 bg-white/5 hover:border-white/15 hover:bg-white/8'
                  "
                >
                  <div v-if="editingId === item.id" class="space-y-2">
                    <input
                      v-model="editTitle"
                      type="text"
                      class="w-full rounded-lg border border-sky-400/50 bg-slate-800 px-2 py-1 text-xs text-white outline-none select-text"
                      @keyup.enter="saveEdit(item)"
                      @keyup.esc="cancelEdit"
                    />
                    <div class="flex flex-wrap items-center gap-1.5 text-[11px]">
                      <input
                        v-model="editDate"
                        type="date"
                        class="rounded-md border border-white/10 bg-slate-800 px-1.5 py-0.5 text-slate-200 outline-none select-text"
                      />
                      <input
                        v-model="editRemindTime"
                        type="time"
                        class="rounded-md border border-white/10 bg-slate-800 px-1.5 py-0.5 text-slate-200 outline-none select-text"
                      />
                      <select
                        v-model.number="editPriority"
                        class="rounded-md border border-white/10 bg-slate-800 px-1.5 py-0.5 text-slate-200 outline-none"
                      >
                        <option :value="0">普通</option>
                        <option :value="1">重要</option>
                        <option :value="2">紧急</option>
                      </select>
                    </div>
                    <div class="flex justify-end gap-1.5 text-[11px]">
                      <button
                        type="button"
                        class="rounded-md bg-white/10 px-2 py-0.5 text-slate-300 hover:bg-white/15"
                        @click="cancelEdit"
                      >
                        取消
                      </button>
                      <button
                        type="button"
                        class="rounded-md bg-sky-500 px-2.5 py-0.5 font-medium text-slate-950 hover:bg-sky-400"
                        @click="saveEdit(item)"
                      >
                        保存
                      </button>
                    </div>
                  </div>

                  <div v-else class="flex items-start gap-2">
                    <button
                      type="button"
                      :title="item.is_completed ? '撤销完成' : '标记完成'"
                      class="mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-md border transition-colors"
                      :class="
                        item.is_completed
                          ? 'border-sky-400 bg-sky-500 text-slate-950'
                          : 'border-slate-500 hover:border-sky-400'
                      "
                      @click="handleToggleTodo(item)"
                    >
                      <span
                        v-if="item.is_completed"
                        class="text-[10px] font-bold"
                      >
                        &#10003;
                      </span>
                    </button>

                    <div class="min-w-0 flex-1" @dblclick="startEdit(item)">
                      <p
                        class="break-words text-xs leading-snug"
                        :class="
                          item.is_completed
                            ? 'text-slate-500 line-through'
                            : 'text-slate-100'
                        "
                      >
                        {{ item.title }}
                      </p>
                      <div
                        v-if="item.remind_at || item.priority > 0"
                        class="mt-1 flex flex-wrap items-center gap-1.5 text-[10px]"
                      >
                        <span
                          v-if="priorityBadge(item.priority)"
                          class="rounded border px-1 py-0.2"
                          :class="priorityBadge(item.priority)?.cls"
                        >
                          {{ priorityBadge(item.priority)?.label }}
                        </span>
                        <span
                          v-if="item.remind_at"
                          class="rounded bg-white/8 px-1.5 py-0.2 text-slate-300"
                        >
                          &#9200; {{ extractTimeFromRemindAt(item.remind_at) }}
                        </span>
                      </div>
                    </div>

                    <div
                      class="flex shrink-0 items-center gap-0.5 opacity-0 transition-opacity group-hover:opacity-100"
                    >
                      <button
                        type="button"
                        title="移到今天"
                        class="rounded px-1.5 py-0.5 text-[10px] text-emerald-300 hover:bg-emerald-500/20"
                        @click="moveToToday(item)"
                      >
                        今日
                      </button>
                      <button
                        type="button"
                        title="编辑"
                        class="rounded p-1 text-[11px] text-slate-400 hover:bg-white/10 hover:text-slate-100"
                        @click="startEdit(item)"
                      >
                        &#9998;
                      </button>
                      <button
                        type="button"
                        title="删除"
                        class="rounded p-1 text-[11px] text-slate-400 hover:bg-rose-500/20 hover:text-rose-300"
                        @click="handleDeleteTodo(item.id)"
                      >
                        &times;
                      </button>
                    </div>
                  </div>
                </li>
              </TransitionGroup>
            </section>
          </div>
        </template>
      </main>

      <!-- 底部状态栏 -->
      <footer
        class="flex h-8 shrink-0 items-center justify-between border-t border-white/10 px-3 text-[11px] text-slate-400"
      >
        <span v-if="noticeText" class="truncate text-emerald-300">
          {{ noticeText }}
        </span>
        <span v-else-if="summary.next_todo" class="truncate">
          下一项：{{ summary.next_todo.title }}
          <template v-if="summary.next_todo.remind_at">
            ({{ extractTimeFromRemindAt(summary.next_todo.remind_at) }})
          </template>
        </span>
        <span v-else class="truncate">今日待办已清空</span>
        <span class="ml-2 shrink-0 text-[10px] text-slate-500">SQLite</span>
      </footer>
    </div>
  </div>
</template>
