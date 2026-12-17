import { create } from "zustand";
import { joinPath, leafName, parentPath } from "../format";
import { getPref, setPref, type View } from "./folderPrefs";

export type Pane = "L" | "R";
export type SortKey = "name" | "size" | "modified";

export interface Tab {
  id: number;
  path: string;
  back: string[];
  fwd: string[];
  sort: { key: SortKey; asc: boolean };
  /** Missing in tabs saved before views existed: treat as details. */
  view?: View;
  selection: string[];
  scroll: number;
}

interface State {
  tabs: Tab[];
  active: number;
  dual: boolean;
  right: Tab;
  focus: Pane;
  nextId: number;
  /** Dual pane: back, forward, up and opening a subfolder move both panes together. */
  sync: boolean;
  /** Dual pane: mark items that are missing or different in the other pane. */
  compare: boolean;
  setSync: (on: boolean) => void;
  setCompare: (on: boolean) => void;
  newTab: (path: string) => void;
  closeTab: (id: number) => void;
  activate: (id: number) => void;
  navigate: (pane: Pane, path: string) => void;
  goBack: (pane: Pane) => void;
  goForward: (pane: Pane) => void;
  goUp: (pane: Pane) => void;
  setSort: (pane: Pane, key: SortKey) => void;
  setView: (pane: Pane, view: View) => void;
  setSelection: (pane: Pane, names: string[]) => void;
  setScroll: (pane: Pane, y: number) => void;
  toggleDual: () => void;
  setFocus: (pane: Pane) => void;
}

const mk = (id: number, path: string): Tab => ({ id, path, back: [], fwd: [], sort: { key: "name", asc: true }, view: "details", selection: [], scroll: 0 });

/** Moves a tab to `path` and applies that folder's remembered sort and view. */
const enter = (t: Tab, path: string): Tab => ({ ...t, path, ...getPref(path), selection: [], scroll: 0 });

/** Applies `fn` to the tab behind a pane. */
function patch(s: State, pane: Pane, fn: (t: Tab) => Tab): Partial<State> {
  if (pane === "R") return { right: fn(s.right) };
  return { tabs: s.tabs.map((t) => (t.id === s.active ? fn(t) : t)) };
}

/** Applies `fn` to a pane, and to the other pane too when sync is on. */
function both(s: State, pane: Pane, fn: (t: Tab) => Tab): Partial<State> {
  const r = patch(s, pane, fn);
  if (s.sync && s.dual) Object.assign(r, patch({ ...s, ...r } as State, pane === "L" ? "R" : "L", fn));
  return r;
}

const KEY = "tidyx.tabs.v1";

export const useTabs = create<State>((set) => ({
  tabs: [mk(1, "")],
  active: 1,
  dual: false,
  right: mk(0, ""),
  focus: "L",
  nextId: 2,
  sync: false,
  compare: false,
  setSync: (sync) => set({ sync }),
  setCompare: (compare) => set({ compare }),
  newTab: (path) => set((s) => ({ tabs: [...s.tabs, mk(s.nextId, path)], active: s.nextId, nextId: s.nextId + 1, focus: "L" })),
  closeTab: (id) =>
    set((s) => {
      if (s.tabs.length === 1) return s;
      const i = s.tabs.findIndex((t) => t.id === id);
      const tabs = s.tabs.filter((t) => t.id !== id);
      return { tabs, active: s.active === id ? tabs[Math.max(0, i - 1)].id : s.active };
    }),
  activate: (id) => set({ active: id, focus: "L" }),
  navigate: (pane, path) =>
    set((s) => {
      const from = (pane === "R" ? s.right : activeTab(s)).path;
      const go = (t: Tab, p: string): Tab => (t.path === p ? t : { ...enter(t, p), back: t.path ? [...t.back, t.path] : t.back, fwd: [] });
      const r = patch(s, pane, (t) => go(t, path));
      // Synced: opening a direct subfolder opens the same-named subfolder in the other pane.
      if (s.sync && s.dual && from && parentPath(path) === from) {
        const o: Pane = pane === "L" ? "R" : "L";
        Object.assign(r, patch({ ...s, ...r } as State, o, (t) => (t.path ? go(t, joinPath(t.path, leafName(path))) : t)));
      }
      return r;
    }),
  goBack: (pane) => set((s) => both(s, pane, (t) => (t.back.length ? { ...enter(t, t.back[t.back.length - 1]), back: t.back.slice(0, -1), fwd: [...t.fwd, t.path] } : t))),
  goForward: (pane) => set((s) => both(s, pane, (t) => (t.fwd.length ? { ...enter(t, t.fwd[t.fwd.length - 1]), fwd: t.fwd.slice(0, -1), back: [...t.back, t.path] } : t))),
  goUp: (pane) =>
    set((s) =>
      both(s, pane, (t) => {
        const p = parentPath(t.path);
        return p ? { ...enter(t, p), back: t.path ? [...t.back, t.path] : t.back, fwd: [] } : t;
      }),
    ),
  setSort: (pane, key) =>
    set((s) =>
      patch(s, pane, (t) => {
        const n = { ...t, sort: { key, asc: t.sort.key === key ? !t.sort.asc : true } };
        setPref(n.path, { sort: n.sort, view: n.view ?? "details" });
        return n;
      }),
    ),
  setView: (pane, view) =>
    set((s) =>
      patch(s, pane, (t) => {
        setPref(t.path, { sort: t.sort, view });
        return { ...t, view };
      }),
    ),
  setSelection: (pane, names) => set((s) => patch(s, pane, (t) => ({ ...t, selection: names }))),
  setScroll: (pane, y) => set((s) => patch(s, pane, (t) => ({ ...t, scroll: y }))),
  toggleDual: () => set((s) => ({ dual: !s.dual, focus: "L", right: s.dual ? s.right : s.right.path ? s.right : { ...s.right, path: s.tabs.find((t) => t.id === s.active)!.path } })),
  setFocus: (focus) => set({ focus }),
}));

export const activeTab = (s: State): Tab => s.tabs.find((t) => t.id === s.active)!;
export const paneTab = (s: State, pane: Pane): Tab => (pane === "R" ? s.right : activeTab(s));

/** Saves tab paths, history and sort. Selection and scroll are not persisted. */
export function saveTabs(): void {
  const s = useTabs.getState();
  const slim = (t: Tab) => ({ ...t, selection: [], scroll: 0 });
  try {
    localStorage.setItem(KEY, JSON.stringify({ tabs: s.tabs.map(slim), active: s.active, dual: s.dual, right: slim(s.right), nextId: s.nextId }));
  } catch {
    /* storage unavailable */
  }
}

/** Restores saved tabs. Returns false when nothing valid was stored. */
export function loadTabs(): boolean {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return false;
    const v = JSON.parse(raw);
    if (!Array.isArray(v.tabs) || !v.tabs.length || !v.tabs.some((t: Tab) => t.id === v.active)) return false;
    useTabs.setState({ tabs: v.tabs, active: v.active, dual: !!v.dual, right: v.right ?? mk(0, ""), nextId: v.nextId ?? v.tabs.length + 1, focus: "L" });
    return true;
  } catch {
    return false;
  }
}

export function resetTabs(): void {
  useTabs.setState({ tabs: [mk(1, "")], active: 1, dual: false, right: mk(0, ""), focus: "L", nextId: 2 });
}
