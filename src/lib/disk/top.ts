import type { Category, TopFile, TopReport } from "../types";

export const CAT: Record<Category, { label: string; color: string; why: string }> = {
  games: { label: "Games", color: "#10B981", why: "Part of a game. Uninstall the game from its launcher so nothing breaks." },
  movies: { label: "Movies", color: "#00F2FE", why: "Video file. Safe to remove if you no longer watch it." },
  music: { label: "Music", color: "#FB923C", why: "Audio file. Safe to remove if you have another copy." },
  photos: { label: "Photos", color: "#A3E635", why: "Image file. Check you have a backup before deleting." },
  archives: { label: "Archives", color: "#F59E0B", why: "Archive or disk image. Often a leftover download you can remove." },
  virtual_machines: { label: "Virtual machines", color: "#38BDF8", why: "Virtual disk. Removing it deletes that machine." },
  documents: { label: "Documents", color: "#94A3B8", why: "Document. Check you have a backup before deleting." },
  apps: { label: "Apps", color: "#2DD4BF", why: "Program file. Uninstall the program instead of deleting it." },
  system: { label: "System", color: "#64748B", why: "Windows needs this file. TidyX will not delete it." },
  other: { label: "Other", color: "#64748B", why: "Unknown file type. Check what it is before deleting." },
};

/** Drops one file from the report and reduces its category total. Pure, so the UI never rescans after a delete. */
export function withoutFile(r: TopReport, f: TopFile): TopReport {
  const totals = r.totals
    .map((t) => (t.category === f.category ? { ...t, bytes: t.bytes - f.alloc, count: t.count - 1 } : t))
    .filter((t) => t.count > 0);
  return { totals, files: r.files.filter((x) => x.id !== f.id) };
}
