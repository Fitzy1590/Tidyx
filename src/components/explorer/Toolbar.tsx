import { activeTab, paneTab, useTabs } from "../../lib/explorer/tabStore";
import { parentPath } from "../../lib/format";
import { useUI } from "../../lib/ui";
import { Icon } from "../Icon";

function crumbs(p: string): { label: string; path: string }[] {
  const m = /^(adb:\/\/[^/]+)(\/.*)?$/.exec(p);
  if (m) {
    const parts = (m[2] ?? "").split("/").filter(Boolean);
    return [{ label: m[1].slice(6), path: `${m[1]}/` }, ...parts.map((x, i) => ({ label: x, path: `${m[1]}/${parts.slice(0, i + 1).join("/")}` }))];
  }
  const sep = p.includes("\\") ? "\\" : "/";
  const parts = p.split(/[\\/]/).filter(Boolean);
  return parts.map((x, i) => ({ label: x, path: (sep === "/" ? "/" : "") + parts.slice(0, i + 1).join(sep) + (i === 0 && /^[A-Za-z]:$/.test(x) ? "\\" : "") }));
}

export function Toolbar({ filter, setFilter }: { filter: string; setFilter: (s: string) => void }) {
  const tab = useTabs((s) => paneTab(s, s.focus));
  const dual = useTabs((s) => s.dual);
  const focus = useTabs((s) => s.focus);
  const { goBack, goForward, goUp, navigate, toggleDual } = useTabs.getState();
  const bump = useUI((s) => s.bump);
  const parent = parentPath(tab.path);
  return (
    <div className="toolbar">
      <button className="iconbtn" aria-label="Back" disabled={!tab.back.length} onClick={() => goBack(focus)}><Icon name="back" /></button>
      <button className="iconbtn" aria-label="Forward" disabled={!tab.fwd.length} onClick={() => goForward(focus)}><Icon name="fwd" /></button>
      <button className="iconbtn" aria-label="Up one level" disabled={!parent} onClick={() => goUp(focus)}><Icon name="up" /></button>
      <div className="crumbs glass" aria-label="Path">
        {crumbs(tab.path).map((c, i) => (
          <span key={c.path} style={{ display: "flex", alignItems: "center" }}>
            {i > 0 && <span className="sep">/</span>}
            <button onClick={() => navigate(focus, c.path)}>{c.label}</button>
          </span>
        ))}
      </div>
      <label className="search glass" style={{ display: "flex", alignItems: "center", gap: 8, height: 40, padding: "0 12px", borderRadius: "var(--r2)" }}>
        <Icon name="search" size={16} />
        <input value={filter} onChange={(e) => setFilter(e.target.value)} placeholder="Filter this folder" aria-label="Filter this folder" style={{ background: "none", border: 0, outline: 0, width: 160 }} />
      </label>
      <button className="iconbtn" aria-label="Refresh" title="Refresh" onClick={() => (bump(), useUI.getState().say("Refreshed"))}><Icon name="refresh" /></button>
      <button className={`iconbtn ${dual ? "on" : ""}`} aria-label="Dual pane" aria-pressed={dual} onClick={toggleDual}><Icon name="split" /></button>
    </div>
  );
}
export { activeTab };
