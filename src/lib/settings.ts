import { create } from "zustand";

const KEY = "tidyx.settings.v1";

interface Settings {
  /** Open files and folders with one click instead of two. */
  singleClick: boolean;
  /** Check for a new release when TidyX starts. */
  autoUpdate: boolean;
  set: (patch: Partial<Omit<Settings, "set">>) => void;
}

function load(): Pick<Settings, "singleClick" | "autoUpdate"> {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return { singleClick: v.singleClick === true, autoUpdate: v.autoUpdate !== false };
  } catch {
    return { singleClick: false, autoUpdate: true };
  }
}

export const useSettings = create<Settings>((set, get) => ({
  ...load(),
  set: (patch) => {
    set(patch);
    try {
      localStorage.setItem(KEY, JSON.stringify({ singleClick: get().singleClick, autoUpdate: get().autoUpdate }));
    } catch {
      /* storage unavailable */
    }
  },
}));
