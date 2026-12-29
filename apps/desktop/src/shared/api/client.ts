import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { IpcErrorInfo } from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function parseIpcError(err: unknown, fallback: string): IpcErrorInfo {
  if (typeof err === "string" && err.trim().length > 0) {
    return { message: err.trim(), retryable: false };
  }
  if (err instanceof Error && err.message.trim().length > 0) {
    return { message: err.message.trim(), retryable: false };
  }
  if (typeof err === "object" && err !== null) {
    const record = err as { code?: unknown; message?: unknown; retryable?: unknown };
    const message =
      typeof record.message === "string" && record.message.trim().length > 0
        ? record.message.trim()
        : fallback;
    const code = typeof record.code === "string" ? record.code : undefined;
    const retryable = typeof record.retryable === "boolean" ? record.retryable : false;
    return { code, message, retryable };
  }
  return { message: fallback, retryable: false };
}

export function formatIpcError(err: unknown, fallback: string): string {
  return parseIpcError(err, fallback).message;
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
