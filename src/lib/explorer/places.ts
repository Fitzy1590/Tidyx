import { create } from "zustand";

const KEY = "tidyx.places.v1";
const MAX_RECENT = 8;

/** Newest first, no duplicates, capped. */
export function pushRecent(list: string[], path: string, max = MAX_RECENT): string[] {
  return [path, ...list.filter((p) => p !== path)].slice(0, max);
}

export function toggleBookmark(list: string[], path: string): string[] {
  return list.includes(path) ? list.filter((p) => p !== path) : [...list, path];
}

interface Places {
  bookmarks: string[];
  recents: string[];
  collapsed: Record<string, boolean>;
  visit: (path: string) => void;
  bookmark: (path: string) => void;
  fold: (section: string) => void;
}

function load(): Pick<Places, "bookmarks" | "recents" | "collapsed"> {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return { bookmarks: Array.isArray(v.bookmarks) ? v.bookmarks : [], recents: Array.isArray(v.recents) ? v.recents : [], collapsed: v.collapsed ?? {} };
  } catch {
    return { bookmarks: [], recents: [], collapsed: {} };
  }
}

export const usePlaces = create<Places>((set, get) => {
  const save = () => {
    try {
      const { bookmarks, recents, collapsed } = get();
      localStorage.setItem(KEY, JSON.stringify({ bookmarks, recents, collapsed }));
    } catch {
      /* storage unavailable */
    }
  };
  return {
    ...load(),
    visit: (path) => { set((s) => ({ recents: pushRecent(s.recents, path) })); save(); },
    bookmark: (path) => { set((s) => ({ bookmarks: toggleBookmark(s.bookmarks, path) })); save(); },
    fold: (section) => { set((s) => ({ collapsed: { ...s.collapsed, [section]: !s.collapsed[section] } })); save(); },
  };
});
