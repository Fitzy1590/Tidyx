import { call, errMessage } from "../ipc";
import { useUI, type Clip } from "../ui";
import { leafName } from "../format";
import { pushUndo, undoLast } from "./undo";
import type { Entry, RemoteEntry, Summary } from "../types";

export const isRemote = (p: string) => p.startsWith("adb://");

export function splitRemote(p: string): { addr: string; path: string } {
  const m = /^adb:\/\/([^/]+)(\/.*)?$/.exec(p);
  return { addr: m?.[1] ?? "", path: m?.[2] ?? "/" };
}

export async function listPath(p: string): Promise<Entry[]> {
  if (!isRemote(p)) return call<Entry[]>("list_dir", { path: p });
  const r = await call<RemoteEntry[]>("remote_list", { path: splitRemote(p).path });
  return r
    .map((e) => ({ name: e.name, size: e.size, is_dir: e.is_dir, is_symlink: false, modified: e.modified }))
    .sort((a, b) => Number(b.is_dir) - Number(a.is_dir) || a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
}

const root = (p: string) => (/^[A-Za-z]:/.test(p) ? p.slice(0, 2).toUpperCase() : "/");

/** Windows Explorer rule: same volume moves, different volume copies. */
export const sameVolume = (a: string, b: string) => root(a) === root(b);

export interface DragItem {
  path: string;
  is_dir: boolean;
}

export async function dropItems(items: DragItem[], destDir: string, forceMove?: boolean): Promise<string> {
  const ui = useUI.getState();
  const srcRemote = isRemote(items[0].path);
  const dstRemote = isRemote(destDir);
  if (srcRemote && dstRemote) throw { code: "unsupported", message: "Copying between two devices is not supported yet" };
  let done = 0;
  if (!srcRemote && !dstRemote) {
    const move = forceMove ?? sameVolume(items[0].path, destDir);
    const srcs = items.map((i) => i.path);
    const clash = await call<string[]>("fs_conflicts", { srcs, dst: destDir });
    let policy: "overwrite" | "skip" | "rename" | null = "rename";
    if (clash.length) policy = await new Promise((answer) => ui.setConflict({ names: clash, answer }));
    if (!policy) return "Cancelled";
    const pairs = await call<[string, string][]>(move ? "fs_move" : "fs_copy", { srcs, dst: destDir, policy_name: policy });
    done = pairs.length;
    const what = `${done} item${done === 1 ? "" : "s"}`;
    if (done)
      pushUndo(
        move
          ? { label: `Move ${what}`, run: () => call("fs_undo_move", { pairs }) }
          : { label: `Copy ${what}`, run: () => call("fs_trash", { items: pairs.map((p) => p[1]) }) },
      );
    ui.bump();
    return `${move ? "Moved" : "Copied"} ${what}`;
  }
  let bytes = 0;
  for (const it of items) {
    const s = dstRemote
      ? await call<Summary>("remote_push", { local: it.path, remote_dir: splitRemote(destDir).path })
      : await call<Summary>("remote_pull", { remote_path: splitRemote(it.path).path, is_dir: it.is_dir, local_dir: destDir });
    bytes += s.bytes;
    done += s.files;
  }
  ui.bump();
  return `${dstRemote ? "Sent" : "Received"} ${done} file${done === 1 ? "" : "s"}`;
}

export async function paste(clip: Clip, destDir: string): Promise<string> {
  const items = clip.paths.map((path, i) => ({ path, is_dir: clip.dirs[i] }));
  return dropItems(items, destDir, clip.cut); // copy never moves; a remote side always copies
}

export const label = (items: DragItem[]) => (items.length === 1 ? leafName(items[0].path) : `${items.length} items`);

/** Undoes the newest reversible action and reports the result in a toast. */
export async function undoWithToast(): Promise<void> {
  const ui = useUI.getState();
  try {
    ui.say(await undoLast());
  } catch (e) {
    ui.say(errMessage(e), true);
  }
  ui.bump();
}
