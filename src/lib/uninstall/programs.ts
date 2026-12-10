import type { Leftover, Program } from "../types";

export type ProgSort = "name" | "publisher" | "size" | "date";

/** Natural order: names A to Z, size and date largest or newest first. `rev` flips it. */
export function filterSort(list: Program[], query: string, sort: ProgSort, rev = false): Program[] {
  const q = query.trim().toLowerCase();
  const out = q ? list.filter((p) => p.name.toLowerCase().includes(q) || p.publisher.toLowerCase().includes(q)) : [...list];
  if (sort === "size") out.sort((a, b) => b.size - a.size || a.name.localeCompare(b.name));
  else if (sort === "date") out.sort((a, b) => (b.install_date ?? "").localeCompare(a.install_date ?? "") || a.name.localeCompare(b.name));
  else if (sort === "publisher") out.sort((a, b) => a.publisher.localeCompare(b.publisher, undefined, { sensitivity: "base" }) || a.name.localeCompare(b.name));
  else out.sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" }));
  return rev ? out.reverse() : out;
}

/** Header click: the active column flips, a new column starts in its natural order. */
export const nextSort = (cur: { sort: ProgSort; rev: boolean }, key: ProgSort) => (cur.sort === key ? { sort: key, rev: !cur.rev } : { sort: key, rev: false });

/** Only entries the scan is confident about start ticked. */
export const likelyIds = (items: Leftover[]): Set<string> => new Set(items.filter((l) => l.confidence === "likely").map((l) => l.id));

export const selectedBytes = (items: Leftover[], on: Set<string>): number => items.reduce((a, l) => a + (on.has(l.id) ? l.size : 0), 0);

export const MODE_NOTE: Record<"safe" | "moderate" | "advanced", string> = {
  safe: "Install folder and exact name matches only.",
  moderate: "Also names that contain the program name, and a vendor folder nothing else uses.",
  advanced: "Also loose matches on distinctive words. Everything it adds needs your check.",
};
