import { useEffect, useState } from "react";
import { call, errMessage } from "../../lib/ipc";
import { leafName } from "../../lib/format";
import { useUI } from "../../lib/ui";
import { dropItems } from "../../lib/explorer/fsApi";
import { Icon } from "../Icon";
import { FolderTree } from "./FolderTree";

const KEY = "tidyx.moveto.v1";
const load = (): string[] => { try { return JSON.parse(localStorage.getItem(KEY) ?? "[]"); } catch { return []; } };

/** Compress to… and Move to…: pick any destination folder; last choices are remembered. */
export function DestModal() {
  const d = useUI((s) => s.dest);
  const set = useUI((s) => s.setDest);
  const [dest, setDest] = useState("");
  const [name, setName] = useState("");
  const [recent, setRecent] = useState<string[]>([]);
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState(false);
  const [start, setStart] = useState("");

  useEffect(() => {
    if (!d) return;
    const r = load();
    setRecent(r);
    const first = d.kind === "move" ? r[0] ?? d.from : d.from;
    setDest(first);
    setStart(first);
    setName(d.paths.length === 1 ? leafName(d.paths[0]).replace(/\.[^.]+$/, "") : leafName(d.from) || "Archive");
    setErr("");
    setBusy(false);
  }, [d]);

  if (!d) return null;
  const zip = d.kind === "zip";
  const go = async () => {
    setBusy(true);
    setErr("");
    try {
      const ui = useUI.getState();
      if (zip) {
        const r = await call<{ dest: string }>("archive_compress", { srcs: d.paths, dest, name: name.trim() });
        ui.say(`Created ${r.dest}`);
      } else {
        ui.say(await dropItems(d.paths.map((path) => ({ path, is_dir: false })), dest, true));
      }
      try { localStorage.setItem(KEY, JSON.stringify([dest, ...recent.filter((x) => x !== dest)].slice(0, 8))); } catch { /* ignore */ }
      ui.bump();
      set(null);
    } catch (e) {
      setErr(errMessage(e));
      setBusy(false);
    }
  };
  const title = zip ? "Compress to ZIP" : "Move to";
  return (
    <div className="scrim on" onMouseDown={(e) => e.target === e.currentTarget && !busy && set(null)}>
      <div className="modal glass" role="dialog" aria-modal="true" aria-label={title} onKeyDown={(e) => { if (e.key === "Escape" && !busy) set(null); if (e.key === "Enter" && dest && !busy) void go(); }}>
        <h2>{title}</h2>
        <p className="mono muted" style={{ margin: "4px 0 12px" }}>{d.paths.length === 1 ? leafName(d.paths[0]) : `${d.paths.length} items`}</p>
        {zip && (
          <div className="field">
            <label className="label" htmlFor="zn">Archive name</label>
            <input id="zn" value={name} onChange={(e) => setName(e.target.value)} />
          </div>
        )}
        <div className="label">Choose a folder</div>
        <FolderTree sel={dest} pick={setDest} want={start} />
        <div className="label">Selected folder (you can also type a path)</div>
        <div className="field" style={{ marginBottom: 0 }}>
          <input value={dest} autoFocus onChange={(e) => setDest(e.target.value)} aria-label="Destination folder" />
        </div>
        <div className="recent" role="listbox" aria-label="Recent destinations">
          {[d.from, ...recent].filter((p, i, a) => p && a.indexOf(p) === i).slice(0, 6).map((p) => (
            <button key={p} className={p === dest ? "on" : ""} onClick={() => setDest(p)}>
              <Icon name="folder" className="ic-folder" size={16} />
              {p}
            </button>
          ))}
        </div>
        {err && <p style={{ color: "var(--red)", marginTop: 12 }}>{err}</p>}
        <div className="actions">
          <button className="btn" disabled={busy} onClick={() => set(null)}>Cancel</button>
          <button className="btn pri" disabled={busy || !dest || (zip && !name.trim())} onClick={go}>{zip ? "Compress" : "Move"}</button>
        </div>
      </div>
    </div>
  );
}
