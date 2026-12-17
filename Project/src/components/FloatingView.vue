<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type {
  AppSettings,
  DbHealthStatus,
  ExpandMode,
  ReminderTriggeredEvent,
  ShortcutStatus,
  ThemeMode,
  TodoItem,
  TodoSummary,
} from "../types/todo";
import {
  addDays,
  autostartGet,
  autostartSet,
  combineRemindAt,
  dbBackupNow,
  dbHealthGet,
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
const windowFocused = ref(typeof document !== "undefined" ? document.hasFocus() : true);
const isHovered = ref(false);

const settings = ref<AppSettings>({
  auto_rollover_overdue: true,
  reminder_sound_enabled: true,
  global_shortcut: "Alt+Space",
  blur_opacity: 78,
  expand_mode: "hover",
  theme: "slate",
});
const blurOpacityDraft = ref(78);
const dbHealth = ref<DbHealthStatus | null>(null);
const recoveryBannerText = ref<string | null>(null);
const backingUp = ref(false);

const shortcutStatus = ref<ShortcutStatus>({
  shortcut: "Alt+Space",
  registered: false,
  error: null,
});
const shortcutDraft = ref("Alt+Space");
const shortcutPresets = ["Alt+Space", "Alt+Shift+Space", "Ctrl+Alt+T"];
const themeOptions: { value: ThemeMode; label: string; swatch: string }[] = [
  { value: "slate", label: "深空石板", swatch: "bg-slate-800 border-emerald-400/70" },
  { value: "midnight", label: "午夜极光", swatch: "bg-[#090c18] border-indigo-400/80" },
  { value: "light", label: "浅色磨砂", swatch: "bg-slate-100 border-slate-400" },
];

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

const { bar, isDocked, enter, leave, expand, collapse, press, move, finish } = useDock(
  computed(() => showSettings.value || showCreateOptions.value || editingId.value !== null),
  computed(() => settings.value.expand_mode)
);

const isLight = computed(() => settings.value.theme === "light");
const isMidnight = computed(() => settings.value.theme === "midnight");

const panelOpacity = computed(() => {
  const keepOpaque =
    windowFocused.value ||
    isHovered.value ||
    showSettings.value ||
    showCreateOptions.value ||
    editingId.value !== null ||
    activeReminders.value.length > 0;
  if (keepOpaque) return 1;
  return Math.max(0.45, Math.min(1, blurOpacityDraft.value / 100));
});

const shellThemeClass = computed(() => {
  if (isLight.value) {
    return "border-slate-300/90 bg-slate-50/94 text-slate-800 shadow-xl";
  }
  if (isMidnight.value) {
    return "border-indigo-400/25 bg-[#090c18]/94 text-slate-100 shadow-2xl";
  }
  return "border-white/15 bg-slate-900/92 text-slate-100 shadow-2xl";
});

const dividerClass = computed(() =>
  isLight.value ? "border-slate-200/90" : "border-white/10"
);

const settingsSurfaceClass = computed(() => {
  if (isLight.value) return "bg-white/95 text-slate-700";
  if (isMidnight.value) return "bg-[#0f1426]/95 text-slate-200";
  return "bg-slate-800/95 text-slate-200";
});

const inputBoxClass = computed(() => {
  if (isLight.value) {
    return "border-slate-300/90 bg-white text-slate-800 placeholder-slate-400";
  }
  if (isMidnight.value) {
    return "border-indigo-300/20 bg-[#0d1224] text-slate-100 placeholder-slate-400";
  }
  return "border-white/10 bg-slate-900 text-slate-100 placeholder-slate-400";
});

const itemCardClass = computed(() => {
  if (isLight.value) {
    return "border-slate-200/90 bg-white/85 hover:border-slate-300 hover:bg-white";
  }
  if (isMidnight.value) {
    return "border-indigo-300/12 bg-indigo-950/35 hover:border-indigo-300/25 hover:bg-indigo-950/55";
  }
  return "border-white/8 bg-white/5 hover:border-white/15 hover:bg-white/8";
});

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
  }, 2800);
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
  windowFocused.value = true;
  void checkAndHandleDayChange(false);
}

function handleWindowBlur() {
  windowFocused.value = false;
}

function handleMouseEnter() {
  isHovered.value = true;
  enter();
}

function handleMouseLeave() {
  isHovered.value = false;
  leave();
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
    blurOpacityDraft.value = settings.value.blur_opacity;
    shortcutDraft.value = settings.value.global_shortcut;
  } catch {
    settings.value = {
      auto_rollover_overdue: true,
      reminder_sound_enabled: true,
      global_shortcut: "Alt+Space",
      blur_opacity: 78,
      expand_mode: "hover",
      theme: "slate",
    };
    blurOpacityDraft.value = 78;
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

  try {
    dbHealth.value = await dbHealthGet();
    if (dbHealth.value.recovered && dbHealth.value.recovery_notice) {
      recoveryBannerText.value = dbHealth.value.recovery_notice;
    }
  } catch {
    // 忽略备份状态查询失败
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
  window.addEventListener("blur", handleWindowBlur);
});

onUnmounted(() => {
  window.removeEventListener("focus", handleWindowFocus);
  window.removeEventListener("blur", handleWindowBlur);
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

async function commitBlurOpacity() {
  const clamped = Math.max(45, Math.min(100, Math.round(blurOpacityDraft.value)));
  blurOpacityDraft.value = clamped;
  try {
    settings.value = await settingsUpdate("blur_opacity", String(clamped));
    showNotice(`失焦透明度已设为 ${clamped}%`);
  } catch (err) {
    showNotice(`保存透明度失败：${String(err)}`);
  }
}

async function setExpandMode(mode: ExpandMode) {
  if (settings.value.expand_mode === mode) return;
  try {
    settings.value = await settingsUpdate("expand_mode", mode);
    showNotice(
      mode === "hover"
        ? "已切换为悬停展开吸附条"
        : "已切换为点击展开吸附条（失焦自动收起）"
    );
  } catch (err) {
    showNotice(`保存展开方式失败：${String(err)}`);
  }
}

async function setThemeMode(theme: ThemeMode) {
  if (settings.value.theme === theme) return;
  try {
    settings.value = await settingsUpdate("theme", theme);
    const label = themeOptions.find((t) => t.value === theme)?.label ?? theme;
    showNotice(`已切换主题：${label}`);
  } catch (err) {
    showNotice(`保存主题失败：${String(err)}`);
  }
}

async function handleBackupNow() {
  if (backingUp.value) return;
  backingUp.value = true;
  try {
    dbHealth.value = await dbBackupNow();
    showNotice(`数据库备份成功（共保留 ${dbHealth.value.backup_count} 份快照）`);
  } catch (err) {
    showNotice(`数据库备份失败：${String(err)}`);
  } finally {
    backingUp.value = false;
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
  showNotice("拖动标题栏贴边吸附，拖动四边或四角调整大小");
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
    return {
      label: "紧急",
      cls: isLight.value
        ? "bg-rose-100 text-rose-700 border-rose-300"
        : "bg-rose-500/20 text-rose-300 border-rose-400/30",
    };
  }
  if (priority === 1) {
    return {
      label: "重要",
      cls: isLight.value
        ? "bg-amber-100 text-amber-800 border-amber-300"
        : "bg-amber-500/20 text-amber-300 border-amber-400/30",
    };
  }
  return null;
}
</script>

<template>
  <div
    :data-theme="settings.theme"
    class="relative h-screen w-screen bg-transparent"
    :class="{ 'p-2': !bar }"
    @mouseenter="handleMouseEnter"
    @mouseleave="handleMouseLeave"
    @pointerdown="press"
    @pointermove="move"
    @pointerup="finish"
    @pointercancel="finish"
    @lostpointercapture="finish"
  >
    <template v-if="!bar">
      <div
        v-for="(classes, direction) in grips"
        :key="direction"
        :data-grip="direction"
        aria-hidden="true"
        class="absolute z-50 touch-none"
        :class="classes"
      />
    </template>

    <DockedBarView
      v-if="bar"
      :edge="bar"
      :summary="summary"
      :alert-reminder="activeReminders[0] ?? null"
      :theme="settings.theme"
      :opacity="panelOpacity"
      @expand="expand"
    />

    <div
      v-show="!bar"
      :style="{ opacity: panelOpacity }"
      class="relative flex h-full w-full flex-col overflow-hidden rounded-2xl border backdrop-blur-md transition-[opacity,background-color,border-color] duration-200"
      :class="shellThemeClass"
    >
      <!-- 顶部极简栏（支持拖拽） -->
      <header
        data-grip="drag"
        class="flex h-11 shrink-0 touch-none cursor-grab items-center justify-between border-b px-2.5 active:cursor-grabbing"
        :class="dividerClass"
      >
        <div class="flex items-center gap-1">
          <button
            type="button"
            class="flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-xs font-medium transition-colors"
            :class="
              activeTab === 'today'
                ? isLight
                  ? 'bg-emerald-500/15 text-emerald-700'
                  : 'bg-emerald-500/20 text-emerald-300'
                : isLight
                  ? 'text-slate-500 hover:bg-slate-200/70 hover:text-slate-800'
                  : 'text-slate-400 hover:bg-white/10 hover:text-slate-200'
            "
            @click="activeTab = 'today'"
          >
            <span>今日</span>
            <span
              class="rounded-full px-1.5 py-0.2 text-[10px] tabular-nums"
              :class="
                activeTab === 'today'
                  ? isLight
                    ? 'bg-emerald-500/20 text-emerald-800'
                    : 'bg-emerald-400/20 text-emerald-200'
                  : isLight
                    ? 'bg-slate-200 text-slate-600'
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
                ? isLight
                  ? 'bg-sky-500/15 text-sky-700'
                  : 'bg-sky-500/20 text-sky-300'
                : isLight
                  ? 'text-slate-500 hover:bg-slate-200/70 hover:text-slate-800'
                  : 'text-slate-400 hover:bg-white/10 hover:text-slate-200'
            "
            @click="activeTab = 'future'"
          >
            <span>未来</span>
            <span
              v-if="futureTodos.length > 0"
              class="rounded-full px-1.5 py-0.2 text-[10px] tabular-nums"
              :class="
                activeTab === 'future'
                  ? isLight
                    ? 'bg-sky-500/20 text-sky-800'
                    : 'bg-sky-400/20 text-sky-200'
                  : isLight
                    ? 'bg-slate-200 text-slate-600'
                    : 'bg-white/10 text-slate-300'
              "
            >
              {{ futureTodos.length }}
            </span>
          </button>
        </div>

        <div class="flex items-center gap-0.5">
          <button
            v-if="isDocked"
            type="button"
            title="收起至屏幕边缘"
            class="flex h-7 w-7 items-center justify-center rounded-lg text-xs transition-colors"
            :class="
              isLight
                ? 'text-emerald-700 hover:bg-emerald-500/15'
                : 'text-emerald-300 hover:bg-emerald-500/20'
            "
            @click="collapse"
          >
            <svg
              class="h-3.5 w-3.5"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            >
              <path d="M4 14h6v6" />
              <path d="M20 10h-6V4" />
              <path d="M14 10 21 3" />
              <path d="M3 21l7-7" />
            </svg>
          </button>

          <button
            type="button"
            :title="alwaysOnTop ? '取消置顶' : '窗口置顶'"
            class="flex h-7 w-7 items-center justify-center rounded-lg text-xs transition-colors"
            :class="
              alwaysOnTop
                ? isLight
                  ? 'bg-emerald-500/15 text-emerald-700 hover:bg-emerald-500/25'
                  : 'bg-emerald-500/20 text-emerald-300 hover:bg-emerald-500/30'
                : isLight
                  ? 'text-slate-500 hover:bg-slate-200/70 hover:text-slate-800'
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
            class="flex h-7 w-7 items-center justify-center rounded-lg transition-colors"
            :class="
              isLight
                ? 'text-slate-500 hover:bg-slate-200/70 hover:text-slate-800'
                : 'text-slate-400 hover:bg-white/10 hover:text-slate-100'
            "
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
                ? isLight
                  ? 'bg-slate-200 text-slate-900'
                  : 'bg-white/15 text-white'
                : isLight
                  ? 'text-slate-500 hover:bg-slate-200/70 hover:text-slate-800'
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
            class="flex h-7 w-7 items-center justify-center rounded-lg transition-colors"
            :class="
              isLight
                ? 'text-slate-500 hover:bg-slate-200/70 hover:text-slate-800'
                : 'text-slate-400 hover:bg-white/10 hover:text-slate-100'
            "
            @click="hideToTray"
          >
            &minus;
          </button>

          <button
            type="button"
            title="退出应用"
            class="flex h-7 w-7 items-center justify-center rounded-lg transition-colors hover:bg-rose-500/20 hover:text-rose-400"
            :class="isLight ? 'text-slate-500' : 'text-slate-400'"
            @click="quitApp"
          >
            &times;
          </button>
        </div>
      </header>

      <!-- 数据库容灾恢复提示 -->
      <div
        v-if="recoveryBannerText"
        class="flex shrink-0 items-start justify-between gap-2 border-b px-3 py-2 text-[11px]"
        :class="
          isLight
            ? 'border-sky-200 bg-sky-50 text-sky-900'
            : 'border-sky-400/25 bg-sky-500/15 text-sky-100'
        "
      >
        <p class="leading-snug">{{ recoveryBannerText }}</p>
        <button
          type="button"
          class="shrink-0 rounded px-1 hover:bg-black/10"
          @click="recoveryBannerText = null"
        >
          &times;
        </button>
      </div>

      <!-- 设置面板 -->
      <div
        v-if="showSettings"
        class="todo-scroll max-h-80 space-y-2.5 overflow-y-auto border-b px-3 py-2.5 text-xs"
        :class="[dividerClass, settingsSurfaceClass]"
      >
        <!-- 失焦透明度调节 -->
        <div class="space-y-1">
          <div class="flex items-center justify-between">
            <div>
              <p class="font-medium">失焦透明度</p>
              <p class="text-[11px]" :class="isLight ? 'text-slate-500' : 'text-slate-400'">
                窗口失去焦点且未悬停时自动淡化
              </p>
            </div>
            <span class="rounded px-1.5 py-0.5 text-[11px] font-medium tabular-nums" :class="isLight ? 'bg-slate-200 text-slate-700' : 'bg-white/10 text-slate-200'">
              {{ blurOpacityDraft }}%
            </span>
          </div>
          <input
            v-model.number="blurOpacityDraft"
            type="range"
            min="45"
            max="100"
            step="5"
            class="opacity-slider h-1.5 w-full"
            @change="commitBlurOpacity"
          />
        </div>

        <!-- 吸附展开方式 -->
        <div class="space-y-1.5 border-t pt-2" :class="dividerClass">
          <div class="flex items-center justify-between gap-2">
            <div>
              <p class="font-medium">边缘吸附展开方式</p>
              <p class="text-[11px]" :class="isLight ? 'text-slate-500' : 'text-slate-400'">
                {{
                  settings.expand_mode === "hover"
                    ? "鼠标移入延迟展开，移出后自动收起"
                    : "仅点击吸附条展开，失焦或点收起键缩回"
                }}
              </p>
            </div>
          </div>
          <div
            class="grid grid-cols-2 gap-1 rounded-lg p-0.5 text-[11px]"
            :class="isLight ? 'bg-slate-200/80' : 'bg-black/25'"
          >
            <button
              type="button"
              class="rounded-md py-1 font-medium transition-colors"
              :class="
                settings.expand_mode === 'hover'
                  ? isLight
                    ? 'bg-white text-emerald-700 shadow-xs'
                    : 'bg-emerald-500/25 text-emerald-200'
                  : isLight
                    ? 'text-slate-600 hover:text-slate-900'
                    : 'text-slate-400 hover:text-slate-200'
              "
              @click="setExpandMode('hover')"
            >
              悬停展开
            </button>
            <button
              type="button"
              class="rounded-md py-1 font-medium transition-colors"
              :class="
                settings.expand_mode === 'click'
                  ? isLight
                    ? 'bg-white text-emerald-700 shadow-xs'
                    : 'bg-emerald-500/25 text-emerald-200'
                  : isLight
                    ? 'text-slate-600 hover:text-slate-900'
                    : 'text-slate-400 hover:text-slate-200'
              "
              @click="setExpandMode('click')"
            >
              点击展开
            </button>
          </div>
        </div>

        <!-- 主题微调 -->
        <div class="space-y-1.5 border-t pt-2" :class="dividerClass">
          <p class="font-medium">界面主题</p>
          <div class="grid grid-cols-3 gap-1.5 text-[11px]">
            <button
              v-for="opt in themeOptions"
              :key="opt.value"
              type="button"
              class="flex items-center justify-center gap-1.5 rounded-lg border px-2 py-1 transition-colors"
              :class="
                settings.theme === opt.value
                  ? isLight
                    ? 'border-emerald-500 bg-emerald-50 text-emerald-800 font-medium'
                    : 'border-emerald-400/70 bg-emerald-500/20 text-emerald-200 font-medium'
                  : isLight
                    ? 'border-slate-200 bg-slate-100/70 text-slate-600 hover:bg-slate-200/70'
                    : 'border-white/10 bg-white/5 text-slate-300 hover:bg-white/10'
              "
              @click="setThemeMode(opt.value)"
            >
              <span class="size-2.5 shrink-0 rounded-full border" :class="opt.swatch" />
              <span class="truncate">{{ opt.label }}</span>
            </button>
          </div>
        </div>

        <!-- 昨日未完成自动顺延 -->
        <div class="flex items-center justify-between gap-2 border-t pt-2" :class="dividerClass">
          <div>
            <p class="font-medium">昨日未完成自动顺延</p>
            <p class="text-[11px]" :class="isLight ? 'text-slate-500' : 'text-slate-400'">
              启动或跨天零点时自动移至今日清单
            </p>
          </div>
          <button
            type="button"
            class="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors"
            :class="
              settings.auto_rollover_overdue
                ? 'bg-emerald-500'
                : isLight
                  ? 'bg-slate-300'
                  : 'bg-slate-600'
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

        <!-- 开机自启 -->
        <div class="flex items-center justify-between border-t pt-2" :class="dividerClass">
          <div>
            <p class="font-medium">开机自启</p>
            <p class="text-[11px]" :class="isLight ? 'text-slate-500' : 'text-slate-400'">
              随 Windows 登录自动后台启动（与托盘同步）
            </p>
          </div>
          <button
            type="button"
            class="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors"
            :class="
              autostartEnabled
                ? 'bg-emerald-500'
                : isLight
                  ? 'bg-slate-300'
                  : 'bg-slate-600'
            "
            @click="toggleAutostart"
          >
            <span
              class="inline-block h-3.5 w-3.5 transform rounded-full bg-white transition-transform"
              :class="autostartEnabled ? 'translate-x-4.5' : 'translate-x-1'"
            />
          </button>
        </div>

        <!-- 提醒提示音 -->
        <div class="flex items-center justify-between border-t pt-2" :class="dividerClass">
          <div>
            <p class="font-medium">提醒提示音</p>
            <p class="text-[11px]" :class="isLight ? 'text-slate-500' : 'text-slate-400'">
              到点通知时播放轻提示音并高亮窗口
            </p>
          </div>
          <button
            type="button"
            class="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors"
            :class="
              settings.reminder_sound_enabled
                ? 'bg-emerald-500'
                : isLight
                  ? 'bg-slate-300'
                  : 'bg-slate-600'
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

        <!-- 全局呼出快捷键 -->
        <div class="space-y-1.5 border-t pt-2" :class="dividerClass">
          <div class="flex items-center justify-between">
            <p class="font-medium">全局呼出快捷键</p>
            <span
              class="rounded px-1.5 py-0.5 text-[10px]"
              :class="
                shortcutStatus.registered
                  ? isLight
                    ? 'bg-emerald-100 text-emerald-700'
                    : 'bg-emerald-500/20 text-emerald-300'
                  : isLight
                    ? 'bg-amber-100 text-amber-800'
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
              class="min-w-0 flex-1 rounded-md border px-2 py-1 text-[11px] outline-none select-text focus:border-emerald-400/60"
              :class="inputBoxClass"
              @keyup.enter="applyGlobalShortcut()"
            />
            <button
              type="button"
              class="shrink-0 rounded-md px-2 py-1 text-[11px] transition-colors"
              :class="
                isLight
                  ? 'bg-emerald-500 text-white hover:bg-emerald-600'
                  : 'bg-emerald-500/20 text-emerald-300 hover:bg-emerald-500/30'
              "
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
                  ? isLight
                    ? 'bg-emerald-100 text-emerald-800 font-medium'
                    : 'bg-emerald-500/25 text-emerald-200'
                  : isLight
                    ? 'bg-slate-200/80 text-slate-600 hover:bg-slate-300/80'
                    : 'bg-white/8 text-slate-300 hover:bg-white/15'
              "
              @click="applyGlobalShortcut(preset)"
            >
              {{ preset }}
            </button>
          </div>
          <p
            v-if="shortcutStatus.error"
            class="text-[10px]"
            :class="isLight ? 'text-amber-700' : 'text-amber-300'"
          >
            {{ shortcutStatus.error }}
          </p>
        </div>

        <!-- 数据备份保护 -->
        <div class="space-y-1.5 border-t pt-2" :class="dividerClass">
          <div class="flex items-center justify-between gap-2">
            <div class="min-w-0">
              <p class="font-medium">数据库异常备份保护</p>
              <p
                class="truncate text-[10px]"
                :class="isLight ? 'text-slate-500' : 'text-slate-400'"
                :title="dbHealth?.backup_dir || ''"
              >
                <template v-if="dbHealth?.last_backup_at">
                  已保留 {{ dbHealth.backup_count }} 份 · 最近 {{ dbHealth.last_backup_at }}
                </template>
                <template v-else>
                  每日自动快照（最多保留 5 份）
                </template>
              </p>
            </div>
            <button
              type="button"
              :disabled="backingUp"
              class="shrink-0 rounded-md px-2 py-1 text-[11px] transition-colors disabled:opacity-50"
              :class="
                isLight
                  ? 'bg-slate-200 text-slate-700 hover:bg-slate-300'
                  : 'bg-white/10 text-slate-200 hover:bg-white/20'
              "
              @click="handleBackupNow"
            >
              {{ backingUp ? "备份中..." : "立即备份" }}
            </button>
          </div>
        </div>

        <!-- 快捷维护工具 -->
        <div
          class="flex flex-wrap items-center justify-between gap-1.5 border-t pt-2"
          :class="dividerClass"
        >
          <button
            type="button"
            class="rounded-md px-2 py-1 text-[11px] transition-colors"
            :class="
              isLight
                ? 'bg-slate-200 text-slate-700 hover:bg-slate-300'
                : 'bg-white/10 text-slate-200 hover:bg-white/20'
            "
            @click="triggerManualRollover"
          >
            立即顺延
          </button>
          <button
            type="button"
            class="rounded-md px-2 py-1 text-[11px] transition-colors"
            :class="
              isLight
                ? 'bg-amber-100 text-amber-800 hover:bg-amber-200'
                : 'bg-amber-500/20 text-amber-200 hover:bg-amber-500/30'
            "
            @click="handleSendTestReminder"
          >
            测试提醒
          </button>
          <button
            type="button"
            class="rounded-md px-2 py-1 text-[11px] transition-colors"
            :class="
              isLight
                ? 'bg-sky-100 text-sky-800 hover:bg-sky-200'
                : 'bg-sky-500/20 text-sky-200 hover:bg-sky-500/30'
            "
            @click="handleResetCenter"
          >
            恢复居中
          </button>
        </div>
      </div>

      <!-- 到点提醒横幅 -->
      <div
        v-if="activeReminders.length > 0"
        class="shrink-0 space-y-1.5 border-b px-3 py-2 text-xs"
        :class="
          isLight
            ? 'border-amber-300/80 bg-amber-50'
            : 'border-amber-400/25 bg-amber-500/12'
        "
      >
        <div
          v-for="entry in activeReminders"
          :key="`${entry.todo.id}-${entry.triggered_at}`"
          class="rounded-xl border px-2.5 py-2 shadow-xs"
          :class="
            isLight
              ? 'border-amber-300 bg-white'
              : 'border-amber-400/35 bg-slate-900/85'
          "
        >
          <div class="flex items-start justify-between gap-2">
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-1.5 text-[10px]">
                <span
                  class="rounded px-1.5 py-0.5 font-medium"
                  :class="
                    entry.missed
                      ? isLight
                        ? 'bg-rose-100 text-rose-700'
                        : 'bg-rose-500/25 text-rose-200'
                      : isLight
                        ? 'bg-amber-100 text-amber-800'
                        : 'bg-amber-500/25 text-amber-200'
                  "
                >
                  {{ entry.missed ? "休眠补发" : "到点提醒" }}
                </span>
                <span
                  v-if="entry.todo.remind_at"
                  class="tabular-nums"
                  :class="isLight ? 'text-amber-700' : 'text-amber-200/90'"
                >
                  {{ extractTimeFromRemindAt(entry.todo.remind_at) }}
                </span>
              </div>
              <p
                class="mt-1 truncate text-xs font-medium"
                :class="isLight ? 'text-slate-900' : 'text-amber-50'"
                :title="entry.todo.title"
              >
                {{ entry.todo.title }}
              </p>
            </div>
            <button
              type="button"
              title="关闭提醒"
              class="shrink-0 rounded px-1 text-xs"
              :class="
                isLight
                  ? 'text-slate-400 hover:bg-slate-200 hover:text-slate-700'
                  : 'text-slate-400 hover:bg-white/10 hover:text-slate-100'
              "
              @click="dismissReminder(entry.todo.id)"
            >
              &times;
            </button>
          </div>

          <div class="mt-1.5 flex items-center justify-end gap-1.5 text-[10px]">
            <template v-if="entry.todo.id > 0">
              <button
                type="button"
                class="rounded-md px-2 py-0.5"
                :class="
                  isLight
                    ? 'bg-slate-100 text-slate-700 hover:bg-slate-200'
                    : 'bg-white/10 text-slate-200 hover:bg-white/20'
                "
                @click="spotlightTodo(entry.todo)"
              >
                定位
              </button>
              <button
                type="button"
                class="rounded-md px-2 py-0.5"
                :class="
                  isLight
                    ? 'bg-amber-100 text-amber-800 hover:bg-amber-200'
                    : 'bg-amber-500/20 text-amber-200 hover:bg-amber-500/30'
                "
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
              class="rounded-md px-2 py-0.5"
              :class="
                isLight
                  ? 'bg-amber-100 text-amber-800 hover:bg-amber-200'
                  : 'bg-amber-500/25 text-amber-100 hover:bg-amber-500/35'
              "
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
          <span
            class="font-medium"
            :class="isLight ? 'text-slate-800' : 'text-slate-200'"
          >
            {{
              activeTab === "today"
                ? formatDisplayDate(todayStr, todayStr)
                : "未来日程规划"
            }}
          </span>
          <span
            v-if="activeTab === 'today'"
            class="text-[11px] tabular-nums"
            :class="isLight ? 'text-slate-500' : 'text-slate-400'"
          >
            待办 {{ summary.pending }} 项 · {{ progressPercent }}%
          </span>
          <span
            v-else
            class="text-[11px] tabular-nums"
            :class="isLight ? 'text-slate-500' : 'text-slate-400'"
          >
            共 {{ futureTodos.length }} 项待流转
          </span>
        </div>
        <div
          v-if="activeTab === 'today'"
          class="mt-1.5 h-1.5 w-full overflow-hidden rounded-full"
          :class="isLight ? 'bg-slate-200' : 'bg-white/10'"
        >
          <div
            class="h-full rounded-full transition-all duration-300"
            :class="isMidnight ? 'bg-indigo-400' : 'bg-emerald-400'"
            :style="{ width: `${progressPercent}%` }"
          />
        </div>
      </div>

      <!-- 快速输入区 -->
      <div class="shrink-0 px-3 pb-2.5">
        <form
          class="rounded-xl border p-2 transition-colors focus-within:border-emerald-400/60"
          :class="
            isLight
              ? 'border-slate-200 bg-white/90'
              : isMidnight
                ? 'border-indigo-300/15 bg-indigo-950/35'
                : 'border-white/10 bg-white/5'
          "
          @submit.prevent="handleCreateTodo"
        >
          <div class="flex items-center gap-1.5">
            <input
              ref="quickInputRef"
              v-model="newTitle"
              type="text"
              maxlength="300"
              :placeholder="
                activeTab === 'today'
                  ? '添加今日待办，回车直接创建...'
                  : '添加未来日程事项，回车创建...'
              "
              class="min-w-0 flex-1 bg-transparent px-1 py-0.5 text-xs outline-none select-text"
              :class="
                isLight
                  ? 'text-slate-800 placeholder-slate-400'
                  : 'text-slate-100 placeholder-slate-400'
              "
            />
            <button
              type="button"
              title="设置日期、提醒时间与优先级"
              class="flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-xs transition-colors"
              :class="
                showCreateOptions || newRemindTime || newDate !== todayStr || newPriority > 0
                  ? isLight
                    ? 'bg-emerald-100 text-emerald-700'
                    : 'bg-emerald-500/20 text-emerald-300'
                  : isLight
                    ? 'text-slate-400 hover:bg-slate-200/70 hover:text-slate-700'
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
            class="mt-2 space-y-2 border-t pt-2 text-[11px]"
            :class="dividerClass"
          >
            <div class="flex flex-wrap items-center gap-1">
              <button
                type="button"
                class="rounded-md px-2 py-0.5 transition-colors"
                :class="
                  newDate === todayStr
                    ? isLight
                      ? 'bg-emerald-100 text-emerald-800'
                      : 'bg-emerald-500/25 text-emerald-200'
                    : isLight
                      ? 'bg-slate-100 text-slate-600 hover:bg-slate-200'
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
                    ? isLight
                      ? 'bg-sky-100 text-sky-800'
                      : 'bg-sky-500/25 text-sky-200'
                    : isLight
                      ? 'bg-slate-100 text-slate-600 hover:bg-slate-200'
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
                    ? isLight
                      ? 'bg-sky-100 text-sky-800'
                      : 'bg-sky-500/25 text-sky-200'
                    : isLight
                      ? 'bg-slate-100 text-slate-600 hover:bg-slate-200'
                      : 'bg-white/5 text-slate-300 hover:bg-white/10'
                "
                @click="setQuickDate(2)"
              >
                后天
              </button>
              <input
                v-model="newDate"
                type="date"
                class="ml-auto rounded-md border px-1.5 py-0.5 text-[11px] outline-none select-text"
                :class="inputBoxClass"
              />
            </div>

            <div class="flex items-center justify-between gap-2">
              <label
                class="flex items-center gap-1.5"
                :class="isLight ? 'text-slate-600' : 'text-slate-400'"
              >
                <span>提醒</span>
                <input
                  v-model="newRemindTime"
                  type="time"
                  class="rounded-md border px-1.5 py-0.5 text-[11px] outline-none select-text"
                  :class="inputBoxClass"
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
                      ? isLight
                        ? 'bg-slate-200 text-slate-900 font-medium'
                        : 'bg-white/15 text-white'
                      : isLight
                        ? 'text-slate-500 hover:bg-slate-100'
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
            class="flex h-full flex-col items-center justify-center text-center"
            :class="isLight ? 'text-slate-500' : 'text-slate-400'"
          >
            <div
              class="mb-2 flex h-10 w-10 items-center justify-center rounded-full text-emerald-500"
              :class="isLight ? 'bg-emerald-50' : 'bg-white/5'"
            >
              &#10003;
            </div>
            <p
              class="text-xs font-medium"
              :class="isLight ? 'text-slate-700' : 'text-slate-300'"
            >
              今日暂无待办
            </p>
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
                  ? isLight
                    ? 'border-amber-400 bg-amber-50'
                    : 'border-amber-400/70 bg-amber-500/15'
                  : itemCardClass
              "
            >
              <!-- 编辑模式 -->
              <div v-if="editingId === item.id" class="space-y-2">
                <input
                  v-model="editTitle"
                  type="text"
                  maxlength="300"
                  class="w-full rounded-lg border border-emerald-400/60 px-2 py-1 text-xs outline-none select-text"
                  :class="inputBoxClass"
                  @keyup.enter="saveEdit(item)"
                  @keyup.esc="cancelEdit"
                />
                <div class="flex flex-wrap items-center gap-1.5 text-[11px]">
                  <input
                    v-model="editDate"
                    type="date"
                    class="rounded-md border px-1.5 py-0.5 outline-none select-text"
                    :class="inputBoxClass"
                  />
                  <input
                    v-model="editRemindTime"
                    type="time"
                    class="rounded-md border px-1.5 py-0.5 outline-none select-text"
                    :class="inputBoxClass"
                  />
                  <select
                    v-model.number="editPriority"
                    class="rounded-md border px-1.5 py-0.5 outline-none"
                    :class="inputBoxClass"
                  >
                    <option :value="0">普通</option>
                    <option :value="1">重要</option>
                    <option :value="2">紧急</option>
                  </select>
                </div>
                <div class="flex justify-end gap-1.5 text-[11px]">
                  <button
                    type="button"
                    class="rounded-md px-2 py-0.5"
                    :class="
                      isLight
                        ? 'bg-slate-200 text-slate-700 hover:bg-slate-300'
                        : 'bg-white/10 text-slate-300 hover:bg-white/15'
                    "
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
                      : isLight
                        ? 'border-slate-400 hover:border-emerald-500'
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
                  :title="item.title"
                  @dblclick="startEdit(item)"
                >
                  <p
                    class="line-clamp-2 text-xs leading-snug [overflow-wrap:anywhere] transition-all"
                    :class="
                      item.is_completed
                        ? isLight
                          ? 'text-slate-400 line-through'
                          : 'text-slate-500 line-through'
                        : isLight
                          ? 'text-slate-800'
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
                      class="rounded px-1.5 py-0.2 tabular-nums"
                      :class="
                        isLight
                          ? 'bg-slate-200/75 text-slate-600'
                          : 'bg-white/8 text-slate-300'
                      "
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
                    class="rounded p-1 text-[11px]"
                    :class="
                      isLight
                        ? 'text-slate-400 hover:bg-slate-200 hover:text-slate-800'
                        : 'text-slate-400 hover:bg-white/10 hover:text-slate-100'
                    "
                    @click="startEdit(item)"
                  >
                    &#9998;
                  </button>
                  <button
                    type="button"
                    title="删除"
                    class="rounded p-1 text-[11px] text-slate-400 hover:bg-rose-500/20 hover:text-rose-400"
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
            class="flex h-full flex-col items-center justify-center text-center"
            :class="isLight ? 'text-slate-500' : 'text-slate-400'"
          >
            <p
              class="text-xs font-medium"
              :class="isLight ? 'text-slate-700' : 'text-slate-300'"
            >
              暂无未来日程
            </p>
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
                class="flex items-center justify-between px-1 text-[11px] font-medium"
                :class="isLight ? 'text-sky-700' : 'text-sky-300'"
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
                      ? isLight
                        ? 'border-amber-400 bg-amber-50'
                        : 'border-amber-400/70 bg-amber-500/15'
                      : itemCardClass
                  "
                >
                  <div v-if="editingId === item.id" class="space-y-2">
                    <input
                      v-model="editTitle"
                      type="text"
                      maxlength="300"
                      class="w-full rounded-lg border border-sky-400/60 px-2 py-1 text-xs outline-none select-text"
                      :class="inputBoxClass"
                      @keyup.enter="saveEdit(item)"
                      @keyup.esc="cancelEdit"
                    />
                    <div class="flex flex-wrap items-center gap-1.5 text-[11px]">
                      <input
                        v-model="editDate"
                        type="date"
                        class="rounded-md border px-1.5 py-0.5 outline-none select-text"
                        :class="inputBoxClass"
                      />
                      <input
                        v-model="editRemindTime"
                        type="time"
                        class="rounded-md border px-1.5 py-0.5 outline-none select-text"
                        :class="inputBoxClass"
                      />
                      <select
                        v-model.number="editPriority"
                        class="rounded-md border px-1.5 py-0.5 outline-none"
                        :class="inputBoxClass"
                      >
                        <option :value="0">普通</option>
                        <option :value="1">重要</option>
                        <option :value="2">紧急</option>
                      </select>
                    </div>
                    <div class="flex justify-end gap-1.5 text-[11px]">
                      <button
                        type="button"
                        class="rounded-md px-2 py-0.5"
                        :class="
                          isLight
                            ? 'bg-slate-200 text-slate-700 hover:bg-slate-300'
                            : 'bg-white/10 text-slate-300 hover:bg-white/15'
                        "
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
                          : isLight
                            ? 'border-slate-400 hover:border-sky-500'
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

                    <div
                      class="min-w-0 flex-1"
                      :title="item.title"
                      @dblclick="startEdit(item)"
                    >
                      <p
                        class="line-clamp-2 text-xs leading-snug [overflow-wrap:anywhere]"
                        :class="
                          item.is_completed
                            ? isLight
                              ? 'text-slate-400 line-through'
                              : 'text-slate-500 line-through'
                            : isLight
                              ? 'text-slate-800'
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
                          class="rounded px-1.5 py-0.2 tabular-nums"
                          :class="
                            isLight
                              ? 'bg-slate-200/75 text-slate-600'
                              : 'bg-white/8 text-slate-300'
                          "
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
                        class="rounded px-1.5 py-0.5 text-[10px]"
                        :class="
                          isLight
                            ? 'text-emerald-700 hover:bg-emerald-100'
                            : 'text-emerald-300 hover:bg-emerald-500/20'
                        "
                        @click="moveToToday(item)"
                      >
                        今日
                      </button>
                      <button
                        type="button"
                        title="编辑"
                        class="rounded p-1 text-[11px]"
                        :class="
                          isLight
                            ? 'text-slate-400 hover:bg-slate-200 hover:text-slate-800'
                            : 'text-slate-400 hover:bg-white/10 hover:text-slate-100'
                        "
                        @click="startEdit(item)"
                      >
                        &#9998;
                      </button>
                      <button
                        type="button"
                        title="删除"
                        class="rounded p-1 text-[11px] text-slate-400 hover:bg-rose-500/20 hover:text-rose-400"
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
        class="flex h-8 shrink-0 items-center justify-between border-t px-3 text-[11px]"
        :class="[dividerClass, isLight ? 'text-slate-500' : 'text-slate-400']"
      >
        <span
          v-if="noticeText"
          class="truncate"
          :class="isLight ? 'text-emerald-700' : 'text-emerald-300'"
          :title="noticeText"
        >
          {{ noticeText }}
        </span>
        <span
          v-else-if="summary.next_todo"
          class="truncate"
          :title="summary.next_todo.title"
        >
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
