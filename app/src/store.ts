import { reactive } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Command, State } from "./types";

interface Store {
  state: State | null;
  linked: boolean;
  linkError: string | null;
  busy: boolean;
  toast: { text: string; error: boolean } | null;
}

export const store = reactive<Store>({
  state: null,
  linked: false,
  linkError: "Connecting to quantumd …",
  busy: false,
  toast: null,
});

let toastTimer: number | undefined;
export function notify(text: string, error = false) {
  store.toast = { text, error };
  clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => (store.toast = null), error ? 6000 : 2500);
}

// In a regular browser (without Tauri) start with sample data, for designing the GUI.
const demo = !("__TAURI_INTERNALS__" in window);

export async function call(command: Command): Promise<boolean> {
  if (demo) {
    notify(`Demo: ${JSON.stringify(command)}`);
    return true;
  }
  store.busy = true;
  try {
    store.state = await invoke<State>("call", { command });
    return true;
  } catch (e) {
    notify(String(e), true);
    return false;
  } finally {
    store.busy = false;
  }
}

export async function init() {
  if (demo) {
    store.state = (await import("./demo-state.json")).default as unknown as State;
    store.linked = true;
    store.linkError = null;
    return;
  }
  await listen<State>("state", (e) => (store.state = e.payload));
  await listen<{ connected: boolean; error: string | null }>("link", (e) => {
    store.linked = e.payload.connected;
    store.linkError = e.payload.error;
    if (e.payload.connected) call({ cmd: "get_state" });
  });
  // In case the connection was already up before subscribing.
  call({ cmd: "get_state" }).then((ok) => {
    if (ok) {
      store.linked = true;
      store.linkError = null;
    }
  });
}

/** Calls fn only once no further call came for ms milliseconds. */
export function debounce<A extends unknown[]>(fn: (...a: A) => void, ms: number) {
  let t: number | undefined;
  return (...a: A) => {
    clearTimeout(t);
    t = window.setTimeout(() => fn(...a), ms);
  };
}
