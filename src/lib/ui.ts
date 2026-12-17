import { create } from "zustand";

export type View = "explorer" | "remote" | "disk" | "cleaner" | "programs" | "tools";
export type Theme = "glass" | "mica" | "neu" | "obsidian" | "nordic" | "linear";
export const THEME_IDS: Theme[] = ["glass", "mica", "neu", "obsidian", "nordic", "linear"];
const THEME_KEY = "tidyx.theme.v1";
/** Saved theme, or the default look. */
export function loadTheme(): Theme {
  try {
    const t = localStorage.getItem(THEME_KEY) as Theme | null;
    return t && THEME_IDS.includes(t) ? t : "glass";
  } catch {
    return "glass";
  }
}

export interface Clip {
  paths: string[];
  dirs: boolean[];
  cut: boolean;
}

export interface ToastAction {
  label: string;
  run: () => void;
}

export interface Dialog {
  kind: "confirm" | "prompt";
  title: string;
  body?: string;
  initial?: string;
  ok: string;
  danger?: boolean;
  resolve: (v: unknown) => void;
}

interface UI {
  view: View;
  theme: Theme;
  toast: { msg: string; error?: boolean; id: number; action?: ToastAction } | null;
  dialog: Dialog | null;
  clip: Clip | null;
  quicklook: boolean;
  extract: { path: string; size: number } | null;
  /** Destination picker for Compress to… and Move to…. */
  /** Pending name-clash question; `answer` settles the promise in fsApi. */
  conflict: { names: string[]; answer: (p: "overwrite" | "skip" | "rename" | null) => void } | null;
  /** Files gathered from several folders, to copy or move together. */
  shelf: string[];
  dest: { kind: "zip" | "move"; paths: string[]; from: string } | null;
  props: string | null;
  refresh: number;
  settingsOpen: boolean;
  palette: boolean;
  /** Incremented to ask the address bar to enter edit mode. */
  addrEdit: number;
  /** Incremented to ask the focused pane to create a folder. */
  newFolderReq: number;
  requestNewFolder: () => void;
  setView: (v: View) => void;
  setTheme: (t: Theme) => void;
  say: (msg: string, error?: boolean, action?: ToastAction) => void;
  confirm: (o: { title: string; body?: string; ok: string; danger?: boolean }) => Promise<boolean>;
  prompt: (o: { title: string; initial?: string; ok: string }) => Promise<string | null>;
  closeDialog: () => void;
  setClip: (c: Clip | null) => void;
  setQuicklook: (b: boolean) => void;
  setExtract: (e: UI["extract"]) => void;
  setDest: (d: UI["dest"]) => void;
  addShelf: (paths: string[]) => void;
  clearShelf: () => void;
  setConflict: (c: UI["conflict"]) => void;
  setProps: (p: string | null) => void;
  bump: () => void;
  setSettingsOpen: (b: boolean) => void;
  setPalette: (b: boolean) => void;
  editAddress: () => void;
}

let toastId = 0;

export const useUI = create<UI>((set, get) => ({
  view: "explorer",
  theme: loadTheme(),
  toast: null,
  dialog: null,
  clip: null,
  quicklook: false,
  extract: null,
  dest: null,
  shelf: [],
  conflict: null,
  props: null,
  refresh: 0,
  settingsOpen: false,
  palette: false,
  addrEdit: 0,
  newFolderReq: 0,
  setView: (view) => set({ view }),
  setTheme: (theme) => {
    try {
      localStorage.setItem(THEME_KEY, theme);
    } catch {
      /* storage unavailable */
    }
    set({ theme });
  },
  say: (msg, error, action) => {
    const id = ++toastId;
    set({ toast: { msg, error, id, action } });
    setTimeout(() => get().toast?.id === id && set({ toast: null }), error ? 5000 : action ? 7000 : 2800);
  },
  confirm: (o) => new Promise((resolve) => set({ dialog: { kind: "confirm", ...o, resolve: (v) => resolve(!!v) } })),
  prompt: (o) => new Promise((resolve) => set({ dialog: { kind: "prompt", ...o, resolve: (v) => resolve(v as string | null) } })),
  closeDialog: () => set({ dialog: null }),
  setClip: (clip) => set({ clip }),
  setQuicklook: (quicklook) => set({ quicklook }),
  setExtract: (extract) => set({ extract }),
  setDest: (dest) => set({ dest }),
  addShelf: (paths) => set((s) => ({ shelf: [...s.shelf, ...paths.filter((p) => !s.shelf.includes(p))] })),
  clearShelf: () => set({ shelf: [] }),
  setConflict: (conflict) => set({ conflict }),
  setProps: (props) => set({ props }),
  bump: () => set((s) => ({ refresh: s.refresh + 1 })),
  setSettingsOpen: (settingsOpen) => set({ settingsOpen }),
  setPalette: (palette) => set({ palette }),
  requestNewFolder: () => set((s) => ({ newFolderReq: s.newFolderReq + 1 })),
  editAddress: () => set((s) => ({ view: "explorer", addrEdit: s.addrEdit + 1 })),
}));
