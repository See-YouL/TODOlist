<script setup lang="ts">
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

const appWindow = getCurrentWindow();
const alwaysOnTop = ref(true);

onMounted(async () => {
  try {
    alwaysOnTop.value = await appWindow.isAlwaysOnTop();
  } catch {
    alwaysOnTop.value = true;
  }
});

async function toggleAlwaysOnTop() {
  const next = !alwaysOnTop.value;
  await appWindow.setAlwaysOnTop(next);
  alwaysOnTop.value = next;
}

async function hideToTray() {
  await appWindow.hide();
}

async function quitApp() {
  await invoke("quit_app");
}
</script>

<template>
  <div class="h-screen w-screen bg-transparent p-2">
    <div
      class="flex h-full w-full flex-col overflow-hidden rounded-2xl border border-white/15 bg-slate-900/90 text-slate-100 shadow-2xl backdrop-blur-md"
    >
      <!-- 自定义可拖拽标题栏 -->
      <header
        data-tauri-drag-region
        class="flex h-11 shrink-0 items-center justify-between border-b border-white/10 px-3.5"
      >
        <div data-tauri-drag-region class="flex items-center gap-2">
          <span
            data-tauri-drag-region
            class="h-2.5 w-2.5 rounded-full bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.8)]"
          ></span>
          <span
            data-tauri-drag-region
            class="text-sm font-semibold tracking-wide text-slate-100"
          >
            TODOlist
          </span>
        </div>

        <div class="flex items-center gap-1">
          <button
            type="button"
            :title="alwaysOnTop ? '取消置顶' : '窗口置顶'"
            class="flex h-7 items-center rounded-lg px-2 text-xs transition-colors"
            :class="
              alwaysOnTop
                ? 'bg-emerald-500/20 text-emerald-300 hover:bg-emerald-500/30'
                : 'text-slate-400 hover:bg-white/10 hover:text-slate-200'
            "
            @click="toggleAlwaysOnTop"
          >
            {{ alwaysOnTop ? "已置顶" : "未置顶" }}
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

      <!-- 主内容区（Phase 0 最小验证视图） -->
      <main class="flex flex-1 flex-col justify-between p-4">
        <div class="space-y-3">
          <div class="rounded-xl border border-white/10 bg-white/5 p-3.5">
            <p class="text-xs font-medium text-emerald-300">Phase 0 已就绪</p>
            <h1 class="mt-1 text-base font-semibold text-white">
              轻量化置顶 Todo 窗口
            </h1>
            <p class="mt-1.5 text-xs leading-relaxed text-slate-300">
              当前窗口已启用无边框透明圆角、默认置顶、隐藏任务栏图标、单实例防多开与系统托盘常驻。
            </p>
          </div>

          <ul class="space-y-2 text-xs text-slate-300">
            <li class="flex items-center gap-2 rounded-lg bg-white/5 px-3 py-2">
              <span class="text-emerald-400">&#10003;</span>
              <span>按住顶部标题栏可自由拖拽窗口</span>
            </li>
            <li class="flex items-center gap-2 rounded-lg bg-white/5 px-3 py-2">
              <span class="text-emerald-400">&#10003;</span>
              <span>点击系统托盘图标可快速显示 / 隐藏</span>
            </li>
            <li class="flex items-center gap-2 rounded-lg bg-white/5 px-3 py-2">
              <span class="text-emerald-400">&#10003;</span>
              <span>右键系统托盘菜单或点击右上角可退出</span>
            </li>
          </ul>
        </div>

        <footer
          class="flex items-center justify-between border-t border-white/10 pt-3 text-[11px] text-slate-400"
        >
          <span>Tauri v2 · Vue 3 · Tailwind CSS</span>
          <span>v0.1.0</span>
        </footer>
      </main>
    </div>
  </div>
</template>
