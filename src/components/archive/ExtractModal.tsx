import { useEffect, useState } from "react";
import { call, errMessage, onEvent } from "../../lib/ipc";
import { fmtBytes, fmtRate, leafName, parentPath } from "../../lib/format";
import { useUI } from "../../lib/ui";
import type { ArchiveInfo, Progress } from "../../lib/types";
import { Icon } from "../Icon";

/** Destination picker: recent paths, subfolder toggle, live progress. */
export function ExtractModal() {
  const ex = useUI((s) => s.extract);
  const set = useUI((s) => s.setExtract);
  const [info, setInfo] = useState<ArchiveInfo | null>(null);
  const [recent, setRecent] = useState<string[]>([]);
  const [dest, setDest] = useState("");
  const [sub, setSub] = useState(true);
  const [pw, setPw] = useState("");
  const [needPw, setNeedPw] = useState(false);
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState<Progress | null>(null);

  useEffect(() => {
    if (!ex) return;
    setInfo(null);
    setErr("");
    setNeedPw(false);
    setBusy(null);
    setDest(parentPath(ex.path) ?? "");
    void call<string[]>("recent_dests").then(setRecent);
    call<ArchiveInfo>("archive_list", { path: ex.path, password: null }).then(setInfo).catch((e) => {
      const m = errMessage(e);
      if (/password|encrypt/i.test(m)) setNeedPw(true);
      else setErr(m);
    });
  }, [ex]);

  if (!ex) return null;
  const run = async () => {
    setErr("");
    setBusy({ file: "", bytes_done: 0, bytes_total: info?.total_bytes ?? ex.size, bytes_per_sec: 0 });
    const off = await onEvent<Progress>("transfer://progress", setBusy);
    try {
      const r = await call<{ dest: string }>("archive_extract", { path: ex.path, base: dest, mode: sub ? "smart" : "here", password: pw || null });
      useUI.getState().say(`Extracted to ${r.dest}`);
      useUI.getState().bump();
      set(null);
    } catch (e) {
      setErr(errMessage(e));
      setBusy(null);
    } finally {
      off();
    }
  };
  const pct = busy && busy.bytes_total ? Math.min(100, (busy.bytes_done / busy.bytes_total) * 100) : 0;
  return (
    <div className="scrim on" onMouseDown={(e) => e.target === e.currentTarget && !busy && set(null)}>
      <div className="modal glass" role="dialog" aria-modal="true" aria-label="Extract" onKeyDown={(e) => e.key === "Escape" && !busy && set(null)}>
        <h2>Extract</h2>
        <p className="mono muted" style={{ margin: "4px 0 12px" }}>
          {leafName(ex.path)}{info ? ` · ${info.items.length} items · ${fmtBytes(info.total_bytes)}` : ""}
        </p>
        {needPw && (
          <div className="field">
            <label className="label" htmlFor="pw">Password</label>
            <input id="pw" type="password" value={pw} onChange={(e) => setPw(e.target.value)} />
          </div>
        )}
        <div className="label">Destination</div>
        <div className="field" style={{ marginBottom: 0 }}>
          <input value={dest} onChange={(e) => setDest(e.target.value)} aria-label="Destination folder" />
        </div>
        <div className="recent" role="listbox" aria-label="Recent destinations">
          {[parentPath(ex.path) ?? "", ...recent].filter((p, i, a) => p && a.indexOf(p) === i).slice(0, 5).map((p) => (
            <button key={p} className={p === dest ? "on" : ""} onClick={() => setDest(p)}>
              <Icon name="folder" className="ic-folder" size={16} />
              {p}
            </button>
          ))}
        </div>
        <div className={`toggle ${sub ? "on" : ""}`} role="switch" aria-checked={sub} tabIndex={0} onClick={() => setSub(!sub)} onKeyDown={(e) => e.key === " " && setSub(!sub)}>
          <span className="sw" />
          Put files in a new folder (Smart: skipped when the archive has one top folder)
        </div>
        {err && <p style={{ color: "var(--red)", marginTop: 12 }}>{err}</p>}
        {busy && (
          <div style={{ marginTop: 16 }}>
            <div className="bar"><i style={{ width: `${pct}%` }} /></div>
            <p className="mono muted" style={{ marginTop: 8 }}>{fmtBytes(busy.bytes_done)} / {fmtBytes(busy.bytes_total)} · {fmtRate(busy.bytes_per_sec)}</p>
          </div>
        )}
        <div className="actions">
          <button className="btn" onClick={() => (busy ? void call("transfer_cancel") : set(null))}>Cancel</button>
          <button className="btn pri" disabled={!!busy || !dest || (!info && !needPw)} onClick={run}>Extract</button>
        </div>
      </div>
    </div>
  );
}
