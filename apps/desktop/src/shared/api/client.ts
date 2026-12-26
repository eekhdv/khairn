import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function callIpc<T>(
  command: string,
  args?: Record<string, unknown>,
  fallback?: () => T | Promise<T>,
): Promise<T> {
  if (isTauriRuntime()) {
    return invoke<T>(command, args);
  }
  if (fallback) {
    return fallback();
  }
  throw new Error(`Tauri runtime unavailable for IPC command: ${command}`);
}

export async function subscribeIpc<T>(
  event: string,
  handler: (payload: T) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<T>(event, (evt) => handler(evt.payload));
}
