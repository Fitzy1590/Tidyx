import { useEffect, useState } from "react";
import { call } from "../../lib/ipc";
import { fmtBytes, joinPath } from "../../lib/format";
import type { Entry, Volume } from "../../lib/types";
import { Icon } from "../Icon";

const norm = (p: string) => p.replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();
/** True when `path` is `root` or inside it. */
export const within = (root: string, path: string) => norm(path) === norm(root) || norm(path).startsWith(norm(root) + "\\");

function Node({ path, name, depth, sel, pick, want }: { path: string; name: string; depth: number; sel: string; pick: (p: string) => void; want: string }) {
  const onTrail = within(path, want);
  const [open, setOpen] = useState(onTrail && norm(path) !== norm(want));
  const [kids, setKids] = useState<Entry[] | null>(null);
  useEffect(() => {
    if (!open || kids) return;
    let alive = true;
    call<Entry[]>("list_dir", { path })
      .then((l) => alive && setKids(l.filter((e) => e.is_dir && !e.is_symlink)))
      .catch(() => alive && setKids([]));
    return () => { alive = false; };
  }, [open, kids, path]);
  return (
    <>
      <div className={`node ${norm(sel) === norm(path) ? "on" : ""} ${open ? "open" : ""}`} style={{ paddingLeft: depth * 16, minHeight: 36 }} role="treeitem" aria-expanded={open} aria-selected={norm(sel) === norm(path)} onClick={() => pick(path)} onDoubleClick={() => setOpen(!open)}>
        <button className="chev" aria-label={open ? "Collapse" : "Expand"} onClick={(e) => (e.stopPropagation(), setOpen(!open))}>
          <Icon name="chev" size={14} />
        </button>
        <Icon name="folder" className="ic-folder" size={16} />
        <span className="mono" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{name}</span>
      </div>
      {open && kids?.map((k) => <Node key={k.name} path={joinPath(path, k.name)} name={k.name} depth={depth + 1} sel={sel} pick={pick} want={want} />)}
      {open && kids && !kids.length && <p className="muted faint" style={{ paddingLeft: (depth + 1) * 16 + 28, margin: 0 }}>No subfolders</p>}
    </>
  );
}

/** All drives with expandable folders. Click a folder to choose it. Opens along the path in `want`. */
export function FolderTree({ sel, pick, want }: { sel: string; pick: (p: string) => void; want: string }) {
  const [vols, setVols] = useState<Volume[]>([]);
  useEffect(() => {
    void call<Volume[]>("volumes").then(setVols).catch(() => setVols([]));
  }, []);
  return (
    <div role="tree" aria-label="Folders" style={{ maxHeight: 260, overflow: "auto", border: "1px solid var(--line)", borderRadius: "var(--r2)", padding: 4, margin: "8px 0" }}>
      {vols.map((v) => (
        <Node key={v.path} path={v.path} name={`${v.name || "Local disk"} (${v.path.replace(/[\\/]$/, "")}) · ${fmtBytes(v.free)} free`} depth={0} sel={sel} pick={pick} want={want} />
      ))}
    </div>
  );
}
