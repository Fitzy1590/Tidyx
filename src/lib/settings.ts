import { create } from "zustand";

const KEY = "tidyx.settings.v1";

interface Settings {
  /** Open files and folders with one click instead of two. */
  singleClick: boolean;
  /** Check for a new release when TidyX starts. */
  autoUpdate: boolean;
  /** Interface zoom in percent, 80 to 150. Separate from Windows scaling. */
  uiScale: number;
  set: (patch: Partial<Omit<Settings, "set">>) => void;
}

export const clampScale = (n: unknown): number => (typeof n === "number" && isFinite(n) ? Math.min(150, Math.max(80, Math.round(n))) : 100);

function load(): Pick<Settings, "singleClick" | "autoUpdate" | "uiScale"> {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return { singleClick: v.singleClick === true, autoUpdate: v.autoUpdate !== false, uiScale: clampScale(v.uiScale) };
  } catch {
    return { singleClick: false, autoUpdate: true, uiScale: 100 };
  }
}

export const useSettings = create<Settings>((set, get) => ({
  ...load(),
  set: (patch) => {
    set(patch.uiScale === undefined ? patch : { ...patch, uiScale: clampScale(patch.uiScale) });
    try {
      localStorage.setItem(KEY, JSON.stringify({ singleClick: get().singleClick, autoUpdate: get().autoUpdate, uiScale: get().uiScale }));
    } catch {
      /* storage unavailable */
    }
  },
}));
