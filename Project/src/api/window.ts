import { computed, onMounted, onUnmounted, ref, watch, type Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { ExpandMode } from "../types/todo";

export type Edge = "Top" | "Left" | "Right";
type Dock = { edge: Edge | null; expanded: boolean; locked: boolean };
type Action = "layout" | "begin" | "step" | "end" | "cancel" | "hover" | "lock" | "collapse";

export function useDock(panelOpen: Ref<boolean>, expandMode: Ref<ExpandMode>) {
  const dock = ref<Dock>({ edge: null, expanded: false, locked: false });
  const bar = computed(() => (dock.value.expanded ? null : dock.value.edge));
  const isDocked = computed(() => dock.value.edge !== null);
  const focused = ref(false);
  const locked = computed(() => focused.value || panelOpen.value);
  let timer: number | undefined;
  let unlisten: UnlistenFn | undefined;
  let disposed = false;
  let queue = Promise.resolve();

  // Keep native geometry and the visible view in the same order across fast focus changes.
  function send(action: Action, value = false, start?: Record<string, number>, delta?: number[]) {
    queue = queue
      .then(async () => {
        if (disposed) return;
        if (action === "hover" && (pointer || (!value && locked.value))) return;
        dock.value =
          action === "lock"
            ? await invoke<Dock>("window_set_lock_expanded", { locked: value })
            : await invoke<Dock>("window_dock", { action, value, start, delta });
        if (
          expandMode.value === "hover" &&
          !pointer &&
          action !== "step" &&
          action !== "collapse" &&
          dock.value.expanded &&
          !locked.value &&
          !document.documentElement.matches(":hover")
        ) {
          leave();
        }
      })
      .catch((error) => console.error("窗口吸附失败", error));
  }

  let pointer: { id: number; x: number; y: number; moved: boolean } | undefined;
  let pending = false;

  function press(event: PointerEvent) {
    if (event.button !== 0 || !event.isPrimary || pointer) return;
    const target = event.target as HTMLElement;
    const grip = target.closest<HTMLElement>("[data-grip]")?.dataset.grip;
    if (!grip || target.closest("button, input, select, textarea, a")) return;
    event.preventDefault();
    window.clearTimeout(timer);
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    pointer = { id: event.pointerId, x: event.screenX, y: event.screenY, moved: false };
    send("begin", false, {
      x: event.clientX,
      y: event.clientY,
      horizontal: grip.includes("w") ? -1 : grip.includes("e") ? 1 : 0,
      vertical: grip.includes("n") ? -1 : grip.includes("s") ? 1 : 0,
    });
  }

  function move(event: PointerEvent) {
    if (!pointer || pointer.id !== event.pointerId) return;
    if (!(event.buttons & 1)) return finish(event);
    if (!pointer.moved && Math.hypot(event.screenX - pointer.x, event.screenY - pointer.y) < 3) return;
    pointer.moved = true;
    // Coalesce intermediate frames, but always commit the pointerup coordinates.
    if (pending) return;
    pending = true;
    send("step", false, undefined, [event.screenX - pointer.x, event.screenY - pointer.y]);
    void queue.finally(() => {
      pending = false;
    });
  }

  function finish(event: PointerEvent) {
    if (!pointer || pointer.id !== event.pointerId) return;
    const delta = [event.screenX - pointer.x, event.screenY - pointer.y];
    const moved = pointer.moved || Math.hypot(...delta) >= 3;
    pointer = undefined;
    const commit = moved && (event.type === "pointerup" || event.type === "pointermove");
    send(commit ? "end" : "cancel", false, undefined, delta);
    if (!moved && bar.value && event.type === "pointerup") {
      send("hover", true);
    }
  }

  function enter() {
    if (pointer) return;
    window.clearTimeout(timer);
    if (expandMode.value === "click") return;
    if (bar.value) timer = window.setTimeout(() => send("hover", true), 180);
  }

  function leave() {
    if (pointer) return;
    window.clearTimeout(timer);
    if (expandMode.value === "click") return;
    if (dock.value.edge && !locked.value) {
      timer = window.setTimeout(() => send("hover", false), 160);
    }
  }

  function handleWindowBlur() {
    syncFocus();
    if (expandMode.value === "click" && !pointer && dock.value.edge && dock.value.expanded && !panelOpen.value) {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        if (!document.hasFocus() && !panelOpen.value) {
          send("hover", false);
        }
      }, 120);
    }
  }

  function syncFocus() {
    focused.value =
      document.hasFocus() &&
      !!document.activeElement?.matches("input, textarea, select, [contenteditable=true]");
  }

  watch(locked, (value) => send("lock", value));
  watch(expandMode, (mode) => {
    window.clearTimeout(timer);
    if (mode === "hover" && dock.value.expanded && !locked.value && !document.documentElement.matches(":hover")) {
      leave();
    }
  });

  onMounted(async () => {
    window.addEventListener("focus", syncFocus);
    window.addEventListener("blur", handleWindowBlur);
    document.addEventListener("focusin", syncFocus);
    document.addEventListener("focusout", syncFocus);
    unlisten = await listen("dock-change", () => send("layout"));
    if (disposed) unlisten();
    else send("lock", locked.value);
  });

  onUnmounted(() => {
    disposed = true;
    unlisten?.();
    window.clearTimeout(timer);
    window.removeEventListener("focus", syncFocus);
    window.removeEventListener("blur", handleWindowBlur);
    document.removeEventListener("focusin", syncFocus);
    document.removeEventListener("focusout", syncFocus);
  });

  return {
    bar,
    isDocked,
    enter,
    leave,
    press,
    move,
    finish,
    expand: () => send("hover", true),
    collapse: () => send("collapse"),
  };
}
