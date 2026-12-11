import { call } from "../ipc";

const cache = new Map<string, string>();
const tried = new Set<string>();
const pending = new Map<string, Promise<void>>();

/** Fetches icons for paths not seen yet and returns everything cached.
 *  Calls that overlap share one request per path, so a newer call waits for an older one still in flight.
 *  A missing icon is remembered so it is not asked for again. */
export async function loadIcons(paths: string[]): Promise<Map<string, string>> {
  const todo = paths.filter((p) => !tried.has(p) && !pending.has(p));
  if (todo.length) {
    const req = call<(string | null)[]>("file_icons", { paths: todo })
      .then((got) => todo.forEach((p, i) => {
        tried.add(p);
        if (got[i]) cache.set(p, got[i]!);
      }))
      .catch(() => undefined)
      .finally(() => todo.forEach((p) => pending.delete(p)));
    todo.forEach((p) => pending.set(p, req));
  }
  await Promise.all(paths.map((p) => pending.get(p)));
  return cache;
}
