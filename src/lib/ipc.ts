import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { AppError } from "./types";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Tauri maps Rust snake_case parameter names to camelCase keys on the JS side. */
export const camelArgs = (a: Record<string, unknown>): Record<string, unknown> =>
  Object.fromEntries(Object.entries(a).map(([k, v]) => [k.replace(/_([a-z])/g, (_, c: string) => c.toUpperCase()), v]));

/** Calls a Rust command. Outside Tauri (browser dev, Playwright) an in-memory mock answers instead. */
export async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (inTauri) return invoke<T>(cmd, camelArgs(args));
  const { mockCall } = await import("./mock");
  return mockCall(cmd, camelArgs(args)) as Promise<T>;
}

export async function onEvent<T>(name: string, fn: (p: T) => void): Promise<() => void> {
  if (inTauri) return listen<T>(name, (e) => fn(e.payload));
  const { mockListen } = await import("./mock");
  return mockListen(name, fn as (p: unknown) => void);
}

export function errMessage(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as AppError).message);
  return String(e);
}
