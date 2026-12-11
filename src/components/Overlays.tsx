import { useEffect, useRef, useState } from "react";
import { useUI } from "../lib/ui";
import { call, errMessage } from "../lib/ipc";
import { fmtBytes } from "../lib/format";
import type { Properties } from "../lib/types";
import { Icon } from "./Icon";

export function Toast() {
  const t = useUI((s) => s.toast);
  return (
    <div className={`toast glass ${t ? "on" : ""}`} role="status" aria-live="polite" style={t?.error ? { borderColor: "rgba(239,68,68,.4)" } : undefined}>
      {t?.error && <Icon name="alert" style={{ color: "var(--red)" }} />}
      <span>{t?.msg}</span>
      {t?.action && (
        <button className="btn" style={{ height: 32, padding: "0 12px" }} onClick={t.action.run}>{t.action.label}</button>
      )}
    </div>
  );
}

export function DialogHost() {
  const d = useUI((s) => s.dialog);
  const close = useUI((s) => s.closeDialog);
  const [val, setVal] = useState("");
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (d?.kind === "prompt") {
      setVal(d.initial ?? "");
      setTimeout(() => {
        input.current?.focus();
        const dot = (d.initial ?? "").lastIndexOf(".");
        input.current?.setSelectionRange(0, dot > 0 ? dot : (d.initial ?? "").length);
      }, 0);
    }
  }, [d]);
  if (!d) return null;
  const done = (v: unknown) => (d.resolve(v), close());
  return (
    <div className="scrim on" role="presentation" onMouseDown={(e) => e.target === e.currentTarget && done(d.kind === "prompt" ? null : false)}>
      <form className="modal glass" role="dialog" aria-modal="true" aria-label={d.title} onSubmit={(e) => (e.preventDefault(), done(d.kind === "prompt" ? val.trim() || null : true))} onKeyDown={(e) => e.key === "Escape" && done(d.kind === "prompt" ? null : false)}>
        <h2>{d.title}</h2>
        {d.body && <p className="muted" style={{ marginTop: 8 }}>{d.body}</p>}
        {d.kind === "prompt" && (
          <div className="field" style={{ marginTop: 16 }}>
            <input ref={input} value={val} onChange={(e) => setVal(e.target.value)} aria-label={d.title} />
          </div>
        )}
        <div className="actions">
          <button type="button" className="btn" onClick={() => done(d.kind === "prompt" ? null : false)}>Cancel</button>
          <button type="submit" className={`btn ${d.danger ? "warn" : "pri"}`} autoFocus={d.kind === "confirm"}>{d.ok}</button>
        </div>
      </form>
    </div>
  );
}

export function PropsModal() {
  const p = useUI((s) => s.props);
  const set = useUI((s) => s.setProps);
  const [info, setInfo] = useState<Properties | null>(null);
  const [err, setErr] = useState("");
  useEffect(() => {
    setInfo(null);
    setErr("");
    if (p) call<Properties>("fs_properties", { path: p }).then(setInfo).catch((e) => setErr(errMessage(e)));
  }, [p]);
  if (!p) return null;
  return (
    <div className="scrim on" onMouseDown={(e) => e.target === e.currentTarget && set(null)}>
      <div className="modal glass" role="dialog" aria-modal="true" aria-label="Properties" onKeyDown={(e) => e.key === "Escape" && set(null)}>
        <h2>Properties</h2>
        <p className="mono muted" style={{ margin: "8px 0 16px", wordBreak: "break-all" }}>{p}</p>
        {err && <p style={{ color: "var(--red)" }}>{err}</p>}
        {info && (
          <div className="kpi">
            <div><b>{fmtBytes(info.size)}</b><span>Size</span></div>
            <div><b>{info.files}</b><span>Files</span></div>
            <div><b>{info.folders}</b><span>Folders</span></div>
            <div><b>{info.readonly ? "Yes" : "No"}</b><span>Read-only</span></div>
          </div>
        )}
        <div className="actions"><button className="btn pri" autoFocus onClick={() => set(null)}>Close</button></div>
      </div>
    </div>
  );
}
