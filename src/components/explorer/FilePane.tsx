import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { activeTab, paneTab, useTabs, type Pane, type SortKey } from "../../lib/explorer/tabStore";
import { dropItems, isRemote, listPath, paste, undoWithToast, type DragItem } from "../../lib/explorer/fsApi";
import { pushUndo, undoDepth } from "../../lib/explorer/undo";
import { call, errMessage, onEvent } from "../../lib/ipc";
import { fmtBytes, fmtDate, joinPath, leafName, parentPath } from "../../lib/format";
import { useUI } from "../../lib/ui";
import { useSettings } from "../../lib/settings";
import type { Entry } from "../../lib/types";
import { FileTypeIcon, Icon, isArchive, kindClass, kindOf } from "../Icon";
import { ContextMenu, type MenuItem } from "./ContextMenu";
import { uniqueName } from "../../lib/explorer/names";
import { usePlaces } from "../../lib/explorer/places";

export const DRAG_MIME = "application/x-tidyx";
const cache = new Map<string, Entry[]>();

/** Folder sizes by `path|modified`. A folder's mtime changes when its direct children do; Refresh clears all. */
const sizeCache = new Map<string, number>();
const SIZE_CACHE_MAX = 5000;
const sizeKey = (dir: string, e: Entry) => `${joinPath(dir, e.name)}|${e.modified ?? 0}`;
export const clearSizeCache = () => sizeCache.clear();

export function readDrag(e: React.DragEvent): DragItem[] | null {
  const raw = e.dataTransfer.getData(DRAG_MIME);
  try {
    return raw ? (JSON.parse(raw) as DragItem[]) : null;
  } catch {
    return null;
  }
}

const CELL_W = 112;
const CELL_H = 104;

export function sortEntries(list: Entry[], sort: { key: SortKey; asc: boolean }, sizeOf: (e: Entry) => number = (e) => e.size): Entry[] {
  const dir = sort.asc ? 1 : -1;
  const cmp = (a: Entry, b: Entry) =>
    sort.key === "size" ? sizeOf(a) - sizeOf(b) : sort.key === "modified" ? (a.modified ?? 0) - (b.modified ?? 0) : a.name.toLowerCase().localeCompare(b.name.toLowerCase());
  return [...list].sort((a, b) => Number(b.is_dir) - Number(a.is_dir) || cmp(a, b) * dir);
}

export function FilePane({ pane, filter }: { pane: Pane; filter: string }) {
  const tab = useTabs((s) => paneTab(s, pane));
  const dual = useTabs((s) => s.dual);
  const focus = useTabs((s) => s.focus);
  const st = useTabs.getState;
  const refresh = useUI((s) => s.refresh);
  const ui = useUI;
  const path = tab.path;

  const [entries, setEntries] = useState<Entry[]>(() => cache.get(path) ?? []);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(!cache.has(path));
  const [sizeTick, setSizeTick] = useState(0);
  const singleClick = useSettings((s) => s.singleClick);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const [dropOn, setDropOn] = useState<string | null>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const anchor = useRef(0);
  const coarse = typeof matchMedia !== "undefined" && matchMedia("(pointer: coarse)").matches;
  const rowH = coarse ? 44 : 36;

  // Stale-while-revalidate: show the cached listing at once, then refresh it.
  useEffect(() => {
    let alive = true;
    const hit = cache.get(path);
    if (hit) {
      setEntries(hit);
      setLoading(false);
    } else setLoading(true);
    setError(null);
    if (!path) return;
    listPath(path)
      .then((e) => {
        if (!alive) return;
        if (cache.size >= 100) cache.delete(cache.keys().next().value as string);
        cache.set(path, e);
        setEntries(e);
        setLoading(false);
      })
      .catch((err) => {
        if (!alive) return;
        setError(errMessage(err));
        setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, [path, refresh]);

  // Live refresh: Rust watches this folder and says when it changed. Bursts are merged there.
  useEffect(() => {
    if (!path || isRemote(path)) return;
    void call("watch_dir", { group: pane, path }).catch(() => {});
    let off: (() => void) | undefined;
    void onEvent<string>("fs://changed", (p) => p === path && ui.getState().bump()).then((f) => (off = f));
    return () => {
      off?.();
      void call("watch_dir", { group: pane, path: "" }).catch(() => {});
    };
  }, [path, pane]);

  // Folder sizes: up to 3 walks at a time, in display order. Leaving the folder cancels them in Rust.
  const remotePath = isRemote(path);
  useEffect(() => {
    if (remotePath || !path) return;
    const todo = entries.filter((e) => e.is_dir && !e.is_symlink && !sizeCache.has(sizeKey(path, e)));
    if (!todo.length) return;
    let alive = true;
    void (async () => {
      const epoch = await call<number>("dir_sizes_reset", { group: pane });
      let next = 0;
      const worker = async () => {
        while (alive && next < todo.length) {
          const e = todo[next++];
          try {
            const n = await call<number | null>("dir_size", { group: pane, path: joinPath(path, e.name), epoch });
            if (n == null) continue;
            if (sizeCache.size >= SIZE_CACHE_MAX) sizeCache.delete(sizeCache.keys().next().value as string);
            sizeCache.set(sizeKey(path, e), n);
            if (alive) setSizeTick((t) => t + 1);
          } catch {
            /* unreadable folder: leave the size blank */
          }
        }
      };
      await Promise.all([worker(), worker(), worker()]);
    })();
    return () => {
      alive = false;
      void call("dir_sizes_reset", { group: pane });
    };
  }, [entries, path, pane, remotePath, refresh]);

  const sizeOf = (e: Entry): number => (e.is_dir ? sizeCache.get(sizeKey(path, e)) ?? 0 : e.size);

  const rows = useMemo(() => {
    const q = filter.trim().toLowerCase();
    return sortEntries(q ? entries.filter((e) => e.name.toLowerCase().includes(q)) : entries, tab.sort, sizeOf);
    // sizeTick re-sorts when a folder size arrives
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [entries, filter, tab.sort, sizeTick, path]);

  const compare = useTabs((s) => s.compare && s.dual);
  const otherPath = useTabs((s) => paneTab(s, pane === "L" ? "R" : "L").path);
  const peer = compare ? new Map((cache.get(otherPath) ?? []).map((o) => [o.name.toLowerCase(), o])) : null;
  /** Compare mode: item is missing from the other pane, or is a file of a different size. */
  const differs = (e: Entry) => {
    const o = peer?.get(e.name.toLowerCase());
    return !!peer && peer.size > 0 && (!o || (!e.is_dir && o.size !== e.size));
  };
  const grid = (tab.view ?? "details") === "grid";
  const [width, setWidth] = useState(800);
  useEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setWidth(el.clientWidth));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const cols = grid ? Math.max(1, Math.floor(width / CELL_W)) : 1;
  const unit = grid ? CELL_H : rowH;
  const v = useVirtualizer({ count: Math.ceil(rows.length / cols), getScrollElement: () => scroller.current, estimateSize: () => unit, overscan: 8 });
  useEffect(() => v.measure(), [unit, v]);

  useLayoutEffect(() => {
    if (scroller.current) scroller.current.scrollTop = tab.scroll;
    // restore only when the folder changes
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [path, loading]);

  const selected = useMemo(() => new Set(tab.selection), [tab.selection]);
  const sel = rows.filter((r) => selected.has(r.name));
  const items = (list: Entry[]): DragItem[] => list.map((e) => ({ path: joinPath(path, e.name), is_dir: e.is_dir }));
  const remote = isRemote(path);

  const say = ui.getState().say;
  const run = async (p: Promise<string | unknown>, okMsg?: string) => {
    const before = undoDepth();
    try {
      const r = await p;
      say(okMsg ?? (typeof r === "string" ? r : "Done"), false, undoDepth() > before ? { label: "Undo", run: () => void undoWithToast() } : undefined);
      ui.getState().bump();
    } catch (e) {
      say(errMessage(e), true);
    }
  };

  const setSel = (names: string[]) => st().setSelection(pane, names);
  const open = (e: Entry) => {
    if (e.is_dir) st().navigate(pane, joinPath(path, e.name));
    else if (remote) ui.getState().setQuicklook(true);
    else if (isArchive(e.name)) ui.getState().setExtract({ path: joinPath(path, e.name), size: e.size });
    else void run(call("open_path", { path: joinPath(path, e.name) }), "Opening…");
  };

  const trash = async (permanent: boolean) => {
    if (!sel.length || remote) return;
    const names = items(sel).map((i) => i.path);
    const what = sel.length === 1 ? `“${sel[0].name}”` : `${sel.length} items`;
    if (permanent) {
      if (!(await ui.getState().confirm({ title: `Delete ${what} permanently?`, body: "This skips the Recycle Bin and cannot be undone.", ok: "Delete", danger: true }))) return;
      await run(call("fs_delete", { items: names }), `Deleted ${what}`);
    } else {
      await run(call("fs_trash", { items: names }).then(() => pushUndo({ label: `Delete ${what}`, run: () => call("fs_restore", { items: names }) })), `Moved ${what} to the Recycle Bin`);
    }
    setSel([]);
  };

  const rename = async () => {
    if (sel.length !== 1 || remote) return;
    const n = await ui.getState().prompt({ title: "Rename", initial: sel[0].name, ok: "Rename" });
    if (n && n !== sel[0].name) {
      const old = sel[0].name;
      await run(
        call<string>("fs_rename", { path: joinPath(path, old), new_name: n }).then((np) => {
          pushUndo({ label: `Rename “${old}”`, run: () => call("fs_rename", { path: np, new_name: old }) });
          return "Renamed";
        }),
      );
    }
  };

  /** Asks for a name, creates the folder or empty file in this folder, and selects it. Undo sends it to the Recycle Bin. */
  const createNew = async (isDir: boolean) => {
    if (remote) return;
    const initial = uniqueName(isDir ? "New folder" : "New text document.txt", rows.map((r) => r.name));
    const n = (await ui.getState().prompt({ title: isDir ? "New folder" : "New text document", initial, ok: "Create" }))?.trim();
    if (!n) return;
    await run(
      call<string>("fs_create", { dir: path, name: n, is_dir: isDir }).then((np) => {
        pushUndo({ label: `Create “${n}”`, run: () => call("fs_trash", { items: [np] }) });
        setSel([n]);
        return `Created “${n}”`;
      }),
    );
  };

  const newReq = useUI((s) => s.newFolderReq);
  const seenReq = useRef(newReq);
  useEffect(() => {
    if (newReq === seenReq.current) return;
    seenReq.current = newReq;
    if (st().focus === pane) void createNew(true);
    // createNew reads the current listing, so it must not be a dependency
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [newReq]);

  const other = (): string | null => (dual ? paneTab(st(), pane === "L" ? "R" : "L").path : null);
  const toOther = async (move: boolean) => {
    const dst = other();
    if (!dst || !sel.length) return;
    await run(dropItems(items(sel), dst, move));
  };

  const copyClip = (cut: boolean) => void (sel.length && ui.getState().setClip({ paths: items(sel).map((i) => i.path), dirs: items(sel).map((i) => i.is_dir), cut }));
  const doPaste = async (into = path) => {
    const c = ui.getState().clip;
    if (c) await run(paste(c, into));
    if (c?.cut) ui.getState().setClip(null);
  };

  const onKey = (e: React.KeyboardEvent) => {
    const mod = e.ctrlKey || e.metaKey;
    const cur = rows.findIndex((r) => r.name === tab.selection[tab.selection.length - 1]);
    const move = (i: number) => {
      const k = Math.max(0, Math.min(rows.length - 1, i));
      if (!rows[k]) return;
      anchor.current = k;
      setSel([rows[k].name]);
      v.scrollToIndex(Math.floor(k / cols));
    };
    if (e.key === "ArrowDown") (e.preventDefault(), move(cur + cols));
    else if (e.key === "ArrowUp") (e.preventDefault(), move(cur - cols));
    else if (grid && e.key === "ArrowRight") (e.preventDefault(), move(cur + 1));
    else if (grid && e.key === "ArrowLeft") (e.preventDefault(), move(cur - 1));
    else if (e.key === "Home") (e.preventDefault(), move(0));
    else if (e.key === "End") (e.preventDefault(), move(rows.length - 1));
    else if (e.key === "Enter" && sel[0]) open(sel[0]);
    else if (e.key === "Backspace") st().goUp(pane);
    else if (e.key === " " && sel[0]) (e.preventDefault(), ui.getState().setQuicklook(!ui.getState().quicklook));
    else if (e.key === "Delete") void trash(e.shiftKey);
    else if (e.key === "F2") void rename();
    else if (mod && e.shiftKey && e.key.toLowerCase() === "n") (e.preventDefault(), void createNew(true));
    else if (e.key === "F5") void toOther(false);
    else if (e.key === "F6") void toOther(true);
    else if (mod && e.key.toLowerCase() === "a") (e.preventDefault(), setSel(rows.map((r) => r.name)));
    else if (mod && e.key.toLowerCase() === "c") copyClip(false);
    else if (mod && e.key.toLowerCase() === "x") copyClip(true);
    else if (mod && e.key.toLowerCase() === "v") void doPaste();
  };

  /** Shift + hold ~1 s on a row opens the preview. */
  const hold = useRef<{ t?: number; fired: boolean }>({ fired: false });
  const holdStart = (ev: React.MouseEvent, name: string) => {
    hold.current.fired = false;
    if (!ev.shiftKey || ev.button !== 0) return;
    hold.current.t = window.setTimeout(() => {
      hold.current.fired = true;
      setSel([name]);
      ui.getState().setQuicklook(true);
    }, 1000);
  };
  const holdEnd = () => window.clearTimeout(hold.current.t);

  const onRowClick = (e: React.MouseEvent, i: number) => {
    if (hold.current.fired) return void (hold.current.fired = false); // the hold already opened the preview
    st().setFocus(pane);
    const name = rows[i].name;
    if (e.ctrlKey || e.metaKey) setSel(selected.has(name) ? tab.selection.filter((n) => n !== name) : [...tab.selection, name]);
    else if (e.shiftKey) setSel(rows.slice(Math.min(anchor.current, i), Math.max(anchor.current, i) + 1).map((r) => r.name));
    else {
      setSel([name]);
      anchor.current = i;
      if (singleClick) open(rows[i]);
    }
  };

  const menuItems = (): MenuItem[] => {
    const one = sel.length === 1 ? sel[0] : null;
    const arch = one && isArchive(one.name) && !remote;
    const base = joinPath(path, one?.name ?? "");
    const x = (mode: string) => run(call("archive_extract", { path: base, base: path, mode, password: null }).then((r) => `Extracted to ${(r as { dest: string }).dest}`));
    if (!sel.length)
      return [
        ...(remote ? [] : [
          { label: "New folder", icon: "folder", kb: "Ctrl+Shift+N", run: () => createNew(true) } as MenuItem,
          { label: "New text document", icon: "text", run: () => createNew(false) } as MenuItem,
          { sep: true } as MenuItem,
          { label: "Paste", icon: "paste", kb: "Ctrl+V", disabled: !ui.getState().clip, run: () => doPaste(path) } as MenuItem,
          { label: "Open in Windows Explorer", icon: "folder", run: () => run(call("open_path", { path })) } as MenuItem,
          { label: "Properties", icon: "info", run: async () => { if (!(await call<boolean>("show_properties", { path }).catch(() => false))) ui.getState().setProps(path); } } as MenuItem,
        ]),
      ];
    const m: MenuItem[] = [];
    m.push({ label: one?.is_dir ? "Open" : "Quick look", icon: "eye", kb: one?.is_dir ? "Enter" : "Space", run: () => { if (one) open(one); } });
    if (one?.is_dir && !remote) {
      const pinned = usePlaces.getState().bookmarks.includes(base);
      m.push({ label: pinned ? "Remove from bookmarks" : "Pin to bookmarks", icon: "bookmark", run: () => usePlaces.getState().bookmark(base) });
    }
    if (arch && one)
      m.push(
        { sep: true },
        { label: "Extract here", icon: "archive", run: () => x("here") },
        { label: `Extract to “${leafName(one.name).replace(/\.[^.]+$/, "")}\\”`, icon: "archive", run: () => x("folder") },
        { label: "Extract…", icon: "archive", run: () => ui.getState().setExtract({ path: base, size: one.size }) },
      );
    if (!remote)
      m.push(
        { sep: true },
        { label: "Compress to ZIP…", icon: "archive", run: () => ui.getState().setDest({ kind: "zip", paths: sel.map((e) => joinPath(path, e.name)), from: path }) },
        { label: "Add to shelf", icon: "archive", run: () => ui.getState().addShelf(sel.map((e) => joinPath(path, e.name))) },
        { label: "Move to…", icon: "cut", run: () => ui.getState().setDest({ kind: "move", paths: sel.map((e) => joinPath(path, e.name)), from: path }) },
        { sep: true },
        { label: "Copy", icon: "copy", kb: "Ctrl+C", run: () => copyClip(false) },
        { label: "Cut", icon: "cut", kb: "Ctrl+X", run: () => copyClip(true) },
        { label: "Paste", icon: "paste", kb: "Ctrl+V", disabled: !ui.getState().clip, run: () => doPaste(one?.is_dir ? base : path) },
        { sep: true },
        { label: "Rename", icon: "edit", kb: "F2", disabled: !one, run: rename },
        { label: "Properties", icon: "info", disabled: !one, run: async () => { if (!(await call<boolean>("show_properties", { path: base }).catch(() => false))) ui.getState().setProps(base); } },
        { sep: true },
        { label: "Move to Recycle Bin", icon: "trash", kb: "Del", run: () => trash(false) },
        { label: "Delete permanently", icon: "trash", kb: "Shift+Del", danger: true, run: () => trash(true) },
      );
    return m;
  };

  const header = (key: SortKey, text: string, cls = "") => (
    <button className={cls} onClick={() => st().setSort(pane, key)} aria-label={`Sort by ${text}`} style={{ textAlign: cls === "r" ? "right" : "left", color: "inherit" }}>
      {text}
      {tab.sort.key === key ? (tab.sort.asc ? " ↑" : " ↓") : ""}
    </button>
  );

  const cell = (e: Entry, index: number, start: number) => {
              const isSel = selected.has(e.name);
              return (
                <div
                  key={e.name}
                  className={`${grid ? "cell" : "row"} ${differs(e) ? "diff" : ""} ${isSel ? "sel" : ""} ${dropOn === e.name ? "drop" : ""}`}
                  style={grid ? undefined : { height: rowH, transform: `translateY(${start}px)` }}
                  draggable
                  onMouseDown={(ev) => holdStart(ev, e.name)}
                  onMouseUp={holdEnd}
                  onMouseLeave={holdEnd}
                  onClick={(ev) => onRowClick(ev, index)}
                  onDoubleClick={() => !singleClick && open(e)}
                  onContextMenu={(ev) => {
                    ev.preventDefault();
                    if (!isSel) setSel([e.name]);
                    setMenu({ x: ev.clientX, y: ev.clientY });
                  }}
                  onDragStart={(ev) => {
                    const list = isSel ? sel : [e];
                    if (!isSel) setSel([e.name]);
                    ev.dataTransfer.setData(DRAG_MIME, JSON.stringify(items(list)));
                    ev.dataTransfer.effectAllowed = "copyMove";
                  }}
                  onDragOver={(ev) => e.is_dir && ev.dataTransfer.types.includes(DRAG_MIME) && (ev.preventDefault(), ev.stopPropagation(), setDropOn(e.name))}
                  onDrop={(ev) => {
                    if (!e.is_dir) return;
                    ev.preventDefault();
                    ev.stopPropagation();
                    setDropOn(null);
                    const d = readDrag(ev);
                    if (d?.length) void run(dropItems(d, joinPath(path, e.name), ev.shiftKey ? true : undefined));
                  }}
                >
                  <FileTypeIcon name={e.name} dir={e.is_dir} />
                  <span className="nm">{e.name}</span>
                  {!grid && <>
                  <span className={`sz ${e.is_dir && !remote && !sizeCache.has(sizeKey(path, e)) ? "pending" : ""}`}>
                    {e.is_dir ? (remote ? "" : sizeCache.has(sizeKey(path, e)) ? fmtBytes(sizeCache.get(sizeKey(path, e))!) : "…") : fmtBytes(e.size)}
                  </span>
                  <span className="dt">{fmtDate(e.modified)}</span>
                  <span className={`kd ${kindClass(e.name, e.is_dir)}`}>{kindOf(e.name, e.is_dir)}</span>
                  </>}
                </div>
              );
  };

  const parent = parentPath(path);

  return (
    <div
      className={`pane glass ${dual && focus === pane ? "focus" : ""}`}
      onMouseDown={() => st().setFocus(pane)}
      onDragOver={(e) => e.dataTransfer.types.includes(DRAG_MIME) && (e.preventDefault(), setDropOn("")) }
      onDragLeave={() => setDropOn(null)}
      onDrop={(e) => {
        e.preventDefault();
        setDropOn(null);
        const d = readDrag(e);
        if (d?.length) void run(dropItems(d, path, e.shiftKey ? true : undefined));
      }}
    >
      {dual && (
        <div className="plabel">
          <Icon name="folder" className="ic-folder" />
          {path}
        </div>
      )}
      {!grid && <div className="phead" role="row">
        <span />
        {header("name", "Name")}
        {header("size", "Size", "r")}
        {header("modified", "Modified", "dt")}
        <span className="kd r">Type</span>
      </div>}
      <div className="vlist" ref={scroller} tabIndex={0} onKeyDown={onKey} onScroll={(e) => st().setScroll(pane, e.currentTarget.scrollTop)} onContextMenu={(e) => { if (!(e.target as HTMLElement).closest(".row")) { e.preventDefault(); setSel([]); setMenu({ x: e.clientX, y: e.clientY }); } }}>
        {error ? (
          <div className="empty">
            <Icon name="alert" />
            <p>Can’t open this folder</p>
            <span className="muted">{/denied/i.test(error) ? "Windows keeps this folder private. TidyX is not running with administrator rights." : error}</span>
            {parent && <button className="btn" onClick={() => st().navigate(pane, parent)}>Go up</button>}
          </div>
        ) : !loading && rows.length === 0 ? (
          <div className="empty">
            <p>{filter ? "No items match the filter" : "This folder is empty"}</p>
          </div>
        ) : (
          <div className="vspacer" style={{ height: v.getTotalSize() }}>
            {v.getVirtualItems().map((vi) => {
              const cells = rows.slice(vi.index * cols, vi.index * cols + cols).map((e, c) => cell(e, vi.index * cols + c, vi.start));
              return grid ? (
                <div key={vi.index} className="grow-row" style={{ height: CELL_H, transform: `translateY(${vi.start}px)`, gridTemplateColumns: `repeat(${cols}, 1fr)` }}>{cells}</div>
              ) : (
                cells[0]
              );
            })}
          </div>
        )}
      </div>
      <div className="pfoot">
        {!remote && <button className="pfbtn" onClick={() => void createNew(true)}><Icon name="folderplus" size={16} /> New folder</button>}
        <span className="grow" style={{ flex: 1 }} />
        <span className="faint">{rows.length} item{rows.length === 1 ? "" : "s"}{filter ? ` match “${filter}”` : ""}</span>
      </div>
      {menu && menuItems().length > 0 && <ContextMenu x={menu.x} y={menu.y} items={menuItems()} onClose={() => setMenu(null)} />}
    </div>
  );
}

export { activeTab };
