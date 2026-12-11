import { create } from "zustand";

const KEY = "tidyx.settings.v1";

interface Settings {
  /** Open files and folders with one click instead of two. */
  singleClick: boolean;
  set: (patch: Partial<Omit<Settings, "set">>) => void;
}

function load(): Pick<Settings, "singleClick"> {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return { singleClick: v.singleClick === true };
  } catch {
    return { singleClick: false };
  }
}

export const useSettings = create<Settings>((set, get) => ({
  ...load(),
  set: (patch) => {
    set(patch);
    try {
      localStorage.setItem(KEY, JSON.stringify({ singleClick: get().singleClick }));
    } catch {
      /* storage unavailable */
    }
  },
}));
