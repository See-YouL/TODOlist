<script setup lang="ts">
import { computed, onUnmounted, ref } from "vue";
import type { Edge } from "../api/window";
import type { ReminderTriggeredEvent, ThemeMode, TodoSummary } from "../types/todo";

const props = defineProps<{
  edge: Edge;
  summary: TodoSummary;
  theme?: ThemeMode;
  opacity?: number;
  alertReminder?: ReminderTriggeredEvent | null;
}>();
defineEmits<{ expand: [] }>();
const now = ref(Date.now());
const clock = window.setInterval(() => (now.value = Date.now()), 15000);
onUnmounted(() => window.clearInterval(clock));

const top = computed(() => props.edge === "Top");
const isLight = computed(() => props.theme === "light");
const isMidnight = computed(() => props.theme === "midnight");
const hasAlert = computed(() => Boolean(props.alertReminder));
const next = computed(() => props.alertReminder?.todo ?? props.summary.next_todo);
const title = computed(() => {
  if (props.alertReminder) {
    const prefix = props.alertReminder.missed ? "补发提醒：" : "提醒：";
    return `${prefix}${props.alertReminder.todo.title}`;
  }
  return (
    next.value?.title ??
    (props.summary.total ? "今日已全部完成" : "今日暂无待办")
  );
});
const time = computed(() => next.value?.remind_at?.slice(11, 16));
const minutes = computed(() =>
  next.value?.remind_at
    ? Math.ceil((Date.parse(next.value.remind_at) - now.value) / 60000)
    : Infinity
);
const progress = computed(
  () => (props.summary.completed / (props.summary.total || 1)) * 100
);
const ringStyle = computed(() => {
  const fill = hasAlert.value
    ? isLight.value
      ? "#d97706"
      : "#fbbf24"
    : isLight.value
      ? "#10b981"
      : isMidnight.value
        ? "#818cf8"
        : "#6ee7b7";
  const track = isLight.value
    ? "#cbd5e1"
    : isMidnight.value
      ? "#272d4d"
      : "#334155";
  return {
    background: `conic-gradient(${fill} ${progress.value}%, ${track} 0)`,
  };
});
</script>

<template>
  <div
    data-grip="drag"
    role="button"
    tabindex="0"
    :title="[title, time].filter(Boolean).join(' · ')"
    :style="{ opacity: props.opacity ?? 1 }"
    class="flex h-screen w-screen touch-none cursor-grab items-center gap-2 overflow-hidden rounded-xl border text-xs shadow-inner transition-[opacity,background-color,border-color] duration-200 active:cursor-grabbing [&_*]:pointer-events-none"
    :class="[
      top ? 'px-3' : 'flex-col justify-center py-2',
      hasAlert
        ? isLight
          ? 'border-amber-500/70 bg-amber-50 text-amber-950'
          : 'border-amber-400/75 bg-amber-950/92 text-slate-100'
        : isLight
          ? 'border-slate-300/90 bg-slate-50/95 text-slate-800'
          : isMidnight
            ? 'border-indigo-400/30 bg-[#090c18] text-slate-100'
            : 'border-white/15 bg-slate-900 text-slate-100',
    ]"
    @keydown.enter.prevent="$emit('expand')"
    @keydown.space.prevent="$emit('expand')"
    @dblclick="$emit('expand')"
  >
    <span
      v-if="top"
      class="shrink-0 font-semibold tabular-nums"
      :class="
        hasAlert
          ? isLight
            ? 'text-amber-700'
            : 'text-amber-300'
          : isLight
            ? 'text-emerald-700'
            : isMidnight
              ? 'text-indigo-300'
              : 'text-emerald-300'
      "
    >
      {{ hasAlert ? "⏰" : "✓" }} {{ summary.completed }}/{{ summary.total }}
    </span>
    <template v-else>
      <div
        class="grid size-8 shrink-0 place-items-center rounded-full"
        :style="ringStyle"
      >
        <span
          class="grid size-6 place-items-center rounded-full"
          :class="[
            isLight
              ? 'bg-slate-50'
              : isMidnight
                ? 'bg-[#090c18]'
                : 'bg-slate-900',
            hasAlert
              ? isLight
                ? 'text-amber-700'
                : 'text-amber-300'
              : isLight
                ? 'text-emerald-700'
                : isMidnight
                  ? 'text-indigo-300'
                  : 'text-emerald-300',
          ]"
        >
          {{ hasAlert ? "!" : "✓" }}
        </span>
      </div>
      <span class="text-[11px] font-semibold tabular-nums">
        {{ summary.completed }}/{{ summary.total }}
      </span>
    </template>
    <span
      class="shrink-0"
      :class="[
        top ? 'h-4 w-px' : 'h-px w-6',
        isLight ? 'bg-slate-300' : 'bg-white/15',
      ]"
    />
    <span v-if="hasAlert" class="relative flex size-2 shrink-0">
      <span
        class="absolute inline-flex h-full w-full animate-ping rounded-full bg-amber-400 opacity-75"
      />
      <span class="relative inline-flex size-2 rounded-full bg-amber-400" />
    </span>
    <span
      v-else-if="time"
      class="size-1.5 shrink-0 rounded-full"
      :class="
        minutes <= 0
          ? 'bg-rose-400'
          : minutes <= 15
            ? 'bg-amber-400'
            : 'bg-sky-400'
      "
    />
    <span
      class="overflow-hidden text-ellipsis whitespace-nowrap"
      :class="[
        top
          ? 'min-w-0 flex-1'
          : 'min-h-0 max-h-[68px] flex-1 [writing-mode:vertical-rl]',
        hasAlert
          ? isLight
            ? 'font-medium text-amber-900'
            : 'font-medium text-amber-100'
          : '',
      ]"
    >
      {{ title }}
    </span>
    <span
      v-if="time"
      class="shrink-0 text-[11px] tabular-nums"
      :class="
        hasAlert
          ? isLight
            ? 'text-amber-700'
            : 'text-amber-200'
          : isLight
            ? 'text-slate-500'
            : 'text-slate-300'
      "
    >
      {{ time }}
    </span>
  </div>
</template>
