import { call } from "../ipc";

const cache = new Map<string, string>();
const asked = new Set<string>();

/** Fetches icons for paths not seen yet and returns everything cached. A missing icon is remembered so it is not asked for again. */
export async function loadIcons(paths: string[]): Promise<Map<string, string>> {
  const todo = paths.filter((p) => !asked.has(p));
  if (todo.length) {
    todo.forEach((p) => asked.add(p));
    try {
      const got = await call<(string | null)[]>("file_icons", { paths: todo });
      todo.forEach((p, i) => got[i] && cache.set(p, got[i]!));
    } catch {
      todo.forEach((p) => asked.delete(p));
    }
  }
  return cache;
}
