import type { SortKey } from "./tabStore";

export type View = "details" | "grid";
export interface Pref {
  sort: { key: SortKey; asc: boolean };
  view: View;
}

const KEY = "tidyx.folderprefs.v1";
const MAX = 500;
export const DEFAULT: Pref = { sort: { key: "name", asc: true }, view: "details" };

const all = (): Record<string, Pref> => {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}");
  } catch {
    return {};
  }
};

const norm = (p: string) => p.toLowerCase();

/** Remembered sort and view for a folder, or the defaults. */
export const getPref = (path: string): Pref => ({ ...DEFAULT, ...all()[norm(path)] });

/** Remembers sort and view for a folder. Oldest entries drop past 500 folders. */
export function setPref(path: string, pref: Pref): void {
  if (!path) return;
  const a = all();
  delete a[norm(path)];
  a[norm(path)] = pref;
  const keys = Object.keys(a);
  for (const k of keys.slice(0, Math.max(0, keys.length - MAX))) delete a[k];
  try {
    localStorage.setItem(KEY, JSON.stringify(a));
  } catch {
    /* storage unavailable */
  }
}
