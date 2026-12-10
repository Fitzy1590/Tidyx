import { useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { convertFileSrc } from "@tauri-apps/api/core";
import { call, errMessage, inTauri } from "../../lib/ipc";
import { fmtBytes, parentPath } from "../../lib/format";
import { CAT, withoutFile } from "../../lib/disk/top";
import { useUI } from "../../lib/ui";
import type { Category, TopFile, TopReport } from "../../lib/types";
import { Icon, extOf, isAudio, isImage, isVideo } from "../Icon";

const PER_CAT = 100;
const ROW = 56;

function Preview({ f }: { f: TopFile }) {
  const [src, setSrc] = useState("");
  useEffect(() => {
    setSrc("");
    if (!(isImage(f.name) || isVideo(f.name) || isAudio(f.name))) return;
    let alive = true;
    void call("preview_allow", { path: f.path }).then(() => alive && setSrc(inTauri ? convertFileSrc(f.path) : "")).catch(() => {});
    return () => { alive = false; };
  }, [f.path, f.name]);
  const c = CAT[f.category].color;
  return (
    <div className="tfprev" style={{ borderColor: `${c}55` }}>
      {src && isImage(f.name) ? <img src={src} alt={f.name} />
        : src && isVideo(f.name) ? <video src={`${src}#t=0.1`} controls preload="metadata" />
        : src && isAudio(f.name) ? <audio src={src} controls />
        : <span className="muted">No preview for this file type</span>}
    </div>
  );
}

export default function TopFiles({ scan }: { scan: number }) {
  const say = useUI((s) => s.say);
  const [rep, setRep] = useState<TopReport | null>(null);
  const [cat, setCat] = useState<Category | "all">("all");
  const [pick, setPick] = useState<number | null>(null);
  const scroller = useRef<HTMLDivElement>(null);

  useEffect(() => {
    setRep(null); setPick(null); setCat("all");
    void call<TopReport>("disk_top", { scan, per_cat: PER_CAT }).then(setRep).catch((e) => say(errMessage(e), true));
  }, [scan, say]);

  const rows = useMemo(() => (rep ? rep.files.filter((f) => cat === "all" || f.category === cat) : []), [rep, cat]);
  const total = useMemo(() => (rep ? rep.totals.reduce((a, t) => a + t.bytes, 0) : 0), [rep]);
  const sel = rows.find((f) => f.id === pick) ?? rows[0] ?? null;
  const v = useVirtualizer({ count: rows.length, getScrollElement: () => scroller.current, estimateSize: () => ROW, overscan: 10 });

  const remove = async (f: TopFile, permanent: boolean) => {
    if (permanent && !(await useUI.getState().confirm({ title: `Delete “${f.name}” permanently?`, body: `${fmtBytes(f.alloc)} will be removed without using the Recycle Bin. This cannot be undone.`, ok: "Delete", danger: true }))) return;
    try {
      await call(permanent ? "fs_delete" : "fs_trash", { items: [f.path] });
      const next = rows[rows.findIndex((x) => x.id === f.id) + 1] ?? rows[rows.findIndex((x) => x.id === f.id) - 1];
      setRep((r) => (r ? withoutFile(r, f) : r));
      setPick(next?.id ?? null);
      say(permanent ? `Deleted “${f.name}”` : `Moved “${f.name}” to the Recycle Bin`);
    } catch (e) {
      say(errMessage(e), true);
    }
  };

  if (!rep) return <p className="muted" style={{ padding: 16 }}>Finding the largest files…</p>;
  if (!rep.files.length) return <p className="muted" style={{ padding: 16 }}>No files over 64 MB on this drive.</p>;
  return (
    <div className="tf">
      <nav className="tfcats" aria-label="File types">
        <div className="muted tfh">Largest files by type</div>
        {[{ category: "all" as const, bytes: total, count: 0 }, ...rep.totals].map((t) => {
          const c = t.category === "all" ? "var(--t1)" : CAT[t.category].color;
          return (
            <button key={t.category} className={`tfcat ${cat === t.category ? "on" : ""}`} onClick={() => { setCat(t.category); setPick(null); }}>
              <span className="tfcat-r"><span><i className="dot" style={{ background: c }} />{t.category === "all" ? "All files" : CAT[t.category].label}</span><span className="mono sz">{fmtBytes(t.bytes)}</span></span>
              <span className="tfbar"><i style={{ width: `${total ? (t.bytes / total) * 100 : 0}%`, background: c }} /></span>
            </button>
          );
        })}
      </nav>
      <div className="tfmid">
        <div className="muted tfh">Files over 64 MB, <span className="mono">{fmtBytes(total)}</span> in total</div>
        <div ref={scroller} className="tflist" role="listbox" aria-label="Largest files">
          <div style={{ height: v.getTotalSize(), position: "relative" }}>
            {v.getVirtualItems().map((r) => {
              const f = rows[r.index];
              return (
                <div key={f.id} role="option" aria-selected={sel?.id === f.id} tabIndex={0} className={`tfrow ${sel?.id === f.id ? "sel" : ""}`}
                  style={{ position: "absolute", top: 0, left: 0, right: 0, height: ROW, transform: `translateY(${r.start}px)` }}
                  onClick={() => setPick(f.id)} onKeyDown={(e) => e.key === "Enter" && setPick(f.id)}>
                  <span className="tfth" style={{ background: CAT[f.category].color }}>{extOf(f.name).slice(0, 4).toUpperCase()}</span>
                  <span className="tfn"><b>{f.name}</b><span className="mono sz">{parentPath(f.path) ?? ""}</span></span>
                  <span className="tfk" style={{ color: CAT[f.category].color }}>{CAT[f.category].label}</span>
                  <span className="mono sz tfs">{fmtBytes(f.alloc)}</span>
                </div>
              );
            })}
          </div>
        </div>
      </div>
      {sel && (
        <aside className="tfside" aria-label="Selected file">
          <div className="tfinfo">
          <Preview f={sel} />
          <h2>{sel.name}</h2>
          <div className="mono sz muted" style={{ wordBreak: "break-all" }}>{sel.path}</div>
          <dl className="tfdl">
            <dt>On disk</dt><dd className="sz">{fmtBytes(sel.alloc)}</dd>
            <dt>Size</dt><dd className="sz">{fmtBytes(sel.size)}</dd>
            <dt>Type</dt><dd style={{ color: CAT[sel.category].color }}>{CAT[sel.category].label}</dd>
            <dt>Note</dt><dd>{CAT[sel.category].why}</dd>
          </dl>
          </div>
          <div className="tfact">
          {!sel.protected && <button className="btn warn" onClick={() => remove(sel, false)}><Icon name="trash" size={16} /> Send to Recycle Bin</button>}
          {!sel.protected && <button className="btn danger" onClick={() => remove(sel, true)}>Delete permanently</button>}
          <button className="btn" onClick={() => void call("open_path", { path: parentPath(sel.path) ?? sel.path })}>Show in folder</button>
          </div>
        </aside>
      )}
    </div>
  );
}
