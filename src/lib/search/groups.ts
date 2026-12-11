import type { SearchHit } from "../types";

export type Group = "app" | "program" | "folder" | "file";
export const GROUP_LABEL: Record<Group, string> = { app: "Apps", program: "Programs", folder: "Folders", file: "Files" };
const ORDER: Group[] = ["app", "program", "folder", "file"];

/** Apps first, then other programs, folders and files. Rank order is kept inside each group. */
export function groupHits(hits: SearchHit[]): SearchHit[] {
  return ORDER.flatMap((g) => hits.filter((h) => h.kind === g));
}

/** Start Menu shortcuts show without the .lnk extension, like the Start menu does. */
export const displayName = (h: SearchHit): string => (h.kind === "app" ? h.name.replace(/\.lnk$/i, "") : h.name);
