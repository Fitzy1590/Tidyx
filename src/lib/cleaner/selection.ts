/** Remembers which cleaner targets were ticked. Advanced targets are never remembered as ticked. */
export const KEY = "tidyx.cleaner.v1";

export type Saved = Record<string, boolean>;

export function loadSaved(raw: string | null): Saved {
  try {
    const v: unknown = JSON.parse(raw ?? "{}");
    if (!v || typeof v !== "object" || Array.isArray(v)) return {};
    return Object.fromEntries(Object.entries(v).filter(([, on]) => typeof on === "boolean")) as Saved;
  } catch {
    return {};
  }
}

export function initialOn(t: { id: string; risk: string; default_on: boolean }, saved: Saved): boolean {
  if (t.risk === "Advanced") return t.default_on;
  return typeof saved[t.id] === "boolean" ? saved[t.id] : t.default_on;
}
