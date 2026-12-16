<script setup lang="ts">
import { computed, onUnmounted, ref } from "vue";
import type { Edge } from "../api/window";
import type { TodoSummary } from "../types/todo";

const props = defineProps<{ edge: Edge; summary: TodoSummary }>();
defineEmits<{ expand: [] }>();
const now = ref(Date.now());
const clock = window.setInterval(() => now.value = Date.now(), 15000);
onUnmounted(() => window.clearInterval(clock));

const top = computed(() => props.edge === "Top");
const next = computed(() => props.summary.next_todo);
const title = computed(() => next.value?.title ??
  (props.summary.total ? "今日已全部完成" : "今日暂无待办"));
const time = computed(() => next.value?.remind_at?.slice(11, 16));
const minutes = computed(() => next.value?.remind_at
  ? Math.ceil((Date.parse(next.value.remind_at) - now.value) / 60000)
  : Infinity);
const progress = computed(() => props.summary.completed / (props.summary.total || 1) * 100);
</script>

<template>
  <div
    data-grip="drag"
    role="button" tabindex="0"
    :title="[title, time].filter(Boolean).join(' · ')"
    class="flex h-screen w-screen touch-none cursor-grab items-center gap-2 overflow-hidden rounded-xl border border-white/15 bg-slate-900 text-xs text-slate-100 shadow-inner active:cursor-grabbing [&_*]:pointer-events-none"
    :class="top ? 'px-3' : 'flex-col justify-center py-2'"
    @keydown.enter.prevent="$emit('expand')"
    @keydown.space.prevent="$emit('expand')"
    @dblclick="$emit('expand')"
  >
    <span v-if="top" class="shrink-0 font-semibold text-emerald-300">
      ✓ {{ summary.completed }}/{{ summary.total }}
    </span>
    <template v-else>
      <div class="grid size-8 shrink-0 place-items-center rounded-full"
        :style="{ background: 'conic-gradient(#6ee7b7 ' + progress + '%, #334155 0)' }">
        <span class="grid size-6 place-items-center rounded-full bg-slate-900 text-emerald-300">✓</span>
      </div>
      <span class="text-[11px] font-semibold tabular-nums">{{ summary.completed }}/{{ summary.total }}</span>
    </template>
    <span class="shrink-0 bg-white/15" :class="top ? 'h-4 w-px' : 'h-px w-6'" />
    <span v-if="time" class="size-1.5 shrink-0 rounded-full"
      :class="minutes <= 0 ? 'bg-rose-400' : minutes <= 15 ? 'bg-amber-300' : 'bg-sky-300'" />
    <span class="truncate" :class="top ? 'min-w-0 flex-1' : 'min-h-0 [writing-mode:vertical-rl]'">{{ title }}</span>
    <span v-if="time" class="shrink-0 text-[11px] tabular-nums text-slate-300">{{ time }}</span>
  </div>
</template>
