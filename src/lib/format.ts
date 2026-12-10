const UNITS = ["B", "KiB", "MiB", "GiB", "TiB"];

/** Binary units, one decimal above bytes (SPEC: explorer rules). */
export function fmtBytes(n: number): string {
  let i = 0;
  while (n >= 1024 && i < UNITS.length - 1) {
    n /= 1024;
    i++;
  }
  return `${i ? n.toFixed(1) : Math.round(n)} ${UNITS[i]}`;
}

export function fmtDate(unixSecs: number | null | undefined): string {
  if (unixSecs == null) return "";
  return new Date(unixSecs * 1000).toISOString().slice(0, 16).replace("T", " ");
}

export function fmtRate(bytesPerSec: number): string {
  return `${(bytesPerSec / 1e6).toFixed(1)} MB/s`;
}

export const joinPath = (dir: string, name: string): string =>
  dir.endsWith("\\") || dir.endsWith("/") ? dir + name : dir + (dir.includes("\\") ? "\\" : "/") + name;

const DRIVE = /^[A-Za-z]:$/;

const REMOTE = /^(adb:\/\/[^/]+)(\/.*)?$/;

export function parentPath(p: string): string | null {
  const r = REMOTE.exec(p);
  if (r) {
    const rest = (r[2] ?? "/").replace(/\/+$/, "");
    if (!rest) return null;
    const i = rest.lastIndexOf("/");
    return i <= 0 ? `${r[1]}/` : r[1] + rest.slice(0, i);
  }
  const trimmed = p.length > 1 ? p.replace(/[\\/]+$/, "") : p;
  if (/^[A-Za-z]:/.test(p) || p.includes("\\")) {
    if (DRIVE.test(trimmed)) return null;
    const i = trimmed.lastIndexOf("\\");
    if (i < 0) return null;
    const head = trimmed.slice(0, i);
    return DRIVE.test(head) ? head + "\\" : head;
  }
  if (trimmed === "/") return null;
  const i = trimmed.lastIndexOf("/");
  return i <= 0 ? "/" : trimmed.slice(0, i);
}

export function leafName(p: string): string {
  const t = p.replace(/[\\/]+$/, "");
  return DRIVE.test(t) ? t + "\\" : t.split(/[\\/]/).pop() || p;
}
