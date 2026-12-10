import type { Leftover, Program } from "../types";

export type ProgSort = "name" | "size" | "date";

/** Case-insensitive search over name and publisher, then the chosen order. Missing dates and sizes sort last. */
export function filterSort(list: Program[], query: string, sort: ProgSort): Program[] {
  const q = query.trim().toLowerCase();
  const out = q ? list.filter((p) => p.name.toLowerCase().includes(q) || p.publisher.toLowerCase().includes(q)) : [...list];
  if (sort === "size") out.sort((a, b) => b.size - a.size || a.name.localeCompare(b.name));
  else if (sort === "date") out.sort((a, b) => (b.install_date ?? "").localeCompare(a.install_date ?? "") || a.name.localeCompare(b.name));
  else out.sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" }));
  return out;
}

/** Only entries the scan is confident about start ticked. */
export const likelyIds = (items: Leftover[]): Set<string> => new Set(items.filter((l) => l.confidence === "likely").map((l) => l.id));

export const selectedBytes = (items: Leftover[], on: Set<string>): number => items.reduce((a, l) => a + (on.has(l.id) ? l.size : 0), 0);

export const MODE_NOTE: Record<"safe" | "moderate" | "advanced", string> = {
  safe: "Install folder and exact name matches only.",
  moderate: "Also names that contain the program name, and a vendor folder nothing else uses.",
  advanced: "Also loose matches on distinctive words. Everything it adds needs your check.",
};
