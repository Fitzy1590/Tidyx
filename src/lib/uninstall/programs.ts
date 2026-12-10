import type { Leftover, Program, ProgramLeftovers } from "../types";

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

export const toggleOne = (set: Set<string>, id: string): Set<string> => {
  const n = new Set(set);
  if (!n.delete(id)) n.add(id);
  return n;
};

/** Shift-click: tick every row from the anchor to the target in the current order. Falls back to a plain toggle. */
export function tickRange(rows: Program[], set: Set<string>, anchor: string | null, target: string): Set<string> {
  const a = rows.findIndex((r) => r.id === anchor);
  const b = rows.findIndex((r) => r.id === target);
  if (a < 0 || b < 0) return toggleOne(set, target);
  const n = new Set(set);
  for (let i = Math.min(a, b); i <= Math.max(a, b); i++) n.add(rows[i].id);
  return n;
}

export const allTicked = (rows: Program[], set: Set<string>): boolean => rows.length > 0 && rows.every((r) => set.has(r.id));

export function tickAll(rows: Program[], set: Set<string>, on: boolean): Set<string> {
  const n = new Set(set);
  for (const r of rows) (on ? n.add(r.id) : n.delete(r.id));
  return n;
}

/**
 * Items that start ticked for one program. After a normal uninstall nothing is ticked when the uninstaller
 * did not exit cleanly or the program's own Uninstall key is still there: it may still be installed, and
 * its install folder would then show up as a leftover. A forced removal asked for exactly that, so it ticks the likely items.
 */
export function defaultTicks(g: ProgramLeftovers, o: { forced: boolean; exitCode: number | null }): { ticked: Set<string>; warning: string | null } {
  if (!o.forced) {
    if (o.exitCode !== 0) return { ticked: new Set(), warning: `The uninstaller exited with code ${o.exitCode}. Nothing is ticked.` };
    if (g.items.some((l) => l.path === g.program)) return { ticked: new Set(), warning: "Still listed as installed, its uninstaller may still be running. Nothing is ticked." };
  }
  return { ticked: likelyIds(g.items), warning: null };
}
