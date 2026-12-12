import { useCallback, useEffect, useRef, useState } from "react";
import { useTabs } from "../../lib/explorer/tabStore";
import { call, errMessage } from "../../lib/ipc";
import { parentPath } from "../../lib/format";
import { useUI } from "../../lib/ui";
import { GROUP_LABEL, displayName, groupHits } from "../../lib/search/groups";
import { loadIcons } from "../../lib/search/icons";
import type { SearchHit } from "../../lib/types";
import { FileTypeIcon, Icon, kindClass } from "../Icon";

type Filter = "all" | "folder" | "program" | "file";
const FILTERS: [Filter, string][] = [["all", "All"], ["folder", "Folders"], ["program", "Programs"], ["file", "Files"]];
const KIND_LABEL = { app: "App", folder: "Folder", program: "Program", file: "File" } as const;

export function SearchPalette() {
  const open = useUI((s) => s.palette);
  const set = useUI((s) => s.setPalette);
  const [q, setQ] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [at, setAt] = useState(0);
  const [status, setStatus] = useState({ indexed: 0, running: false });
  const [ms, setMs] = useState<number | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const seq = useRef(0);

  // Only the newest query may write results, so a slow old reply cannot overwrite a newer one.
  const run = useCallback(async (text: string) => {
    const id = ++seq.current;
    if (!text.trim()) { setHits([]); setMs(null); return; }
    const t0 = performance.now();
    try {
      const found = await call<SearchHit[]>("search_query", { q: text, limit: 200 });
      if (id !== seq.current) return;
      setHits(found);
      setMs(performance.now() - t0);
    } catch (e) {
      useUI.getState().say(errMessage(e), true);
    }
  }, []);

  // Open: focus, and start the index the first time it is needed.
  useEffect(() => {
    if (!open) return;
    setQ(""); setHits([]); setMs(null); setAt(0); setFilter("all");
    requestAnimationFrame(() => input.current?.focus());
    void call<{ indexed: number; running: boolean }>("search_status").then(async (s) => {
      if (!s.indexed && !s.running) await call("search_start");
      setStatus(await call("search_status"));
    });
  }, [open]);

  // While the walk runs, show progress and refresh the results.
  useEffect(() => {
    if (!open || !status.running) return;
    const t = setInterval(async () => {
      setStatus(await call("search_status"));
      void run(q);
    }, 800);
    return () => clearInterval(t);
  }, [open, status.running, q, run]);

  useEffect(() => {
    if (open) void run(q);
  }, [open, q, run]);

  const [icons, setIcons] = useState<Map<string, string>>(new Map());
  const wanted = filter === "program" ? ["app", "program"] : filter === "all" ? ["app", "program", "folder", "file"] : [filter];
  const shown = groupHits(hits.filter((h) => wanted.includes(h.kind)));
  const iconKey = shown.filter((h) => h.kind === "app" || h.kind === "program").slice(0, 12).map((h) => h.path).join("\n");
  useEffect(() => {
    if (!iconKey) return;
    let alive = true;
    void loadIcons(iconKey.split("\n")).then((m) => {
      if (alive) setIcons(new Map(m));
    });
    return () => {
      alive = false;
    };
  }, [iconKey]);
  useEffect(() => {
    setAt(0);
  }, [q, filter]);
  useEffect(() => {
    document.getElementById(`sp-${at}`)?.scrollIntoView({ block: "nearest" });
  }, [at]);

  if (!open) return null;

  const go = async (h: SearchHit, reveal: boolean) => {
    set(false);
    const tabs = useTabs.getState();
    useUI.getState().setView("explorer");
    if (h.is_dir && !reveal) return tabs.navigate(tabs.focus, h.path);
    if (!h.is_dir && !reveal) {
      try { await call("open_path", { path: h.path }); } catch (e) { useUI.getState().say(errMessage(e), true); }
      return;
    }
    const dir = parentPath(h.path);
    if (dir) {
      tabs.navigate(tabs.focus, dir);
      tabs.setSelection(tabs.focus, [h.name]);
    }
  };

  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") return set(false);
    if (e.key === "ArrowDown") { e.preventDefault(); setAt((i) => Math.min(i + 1, shown.length - 1)); }
    else if (e.key === "ArrowUp") { e.preventDefault(); setAt((i) => Math.max(i - 1, 0)); }
    else if (e.key === "Tab") { e.preventDefault(); setFilter((f) => FILTERS[(FILTERS.findIndex(([k]) => k === f) + (e.shiftKey ? FILTERS.length - 1 : 1)) % FILTERS.length][0]); }
    else if (e.key === "Enter" && shown[at]) { e.preventDefault(); void go(shown[at], e.ctrlKey || e.metaKey || e.shiftKey); }
  };

  return (
    <div className="scrim on" onMouseDown={(e) => e.target === e.currentTarget && set(false)}>
      <div className="sp glass" role="dialog" aria-modal="true" aria-label="Search this computer" onKeyDown={onKey}>
        <div className="sph">
          <Icon name="search" size={18} />
          <input ref={input} value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search files, folders and programs" role="combobox" aria-expanded aria-controls="sp-list" aria-activedescendant={shown[at] ? `sp-${at}` : undefined} aria-label="Search" />
          <div className="seg" role="radiogroup" aria-label="Result type">
            {FILTERS.map(([k, label]) => <button key={k} role="radio" aria-checked={filter === k} className={filter === k ? "on" : ""} onClick={() => { setFilter(k); input.current?.focus(); }}>{label}</button>)}
          </div>
        </div>
        <div className="spl" id="sp-list" role="listbox" aria-label="Results">
          {shown.map((h, i) => (
            <div key={h.path}>
              {(i === 0 || shown[i - 1].kind !== h.kind) && <div className="sph2">{GROUP_LABEL[h.kind]}</div>}
              <div id={`sp-${i}`} role="option" aria-selected={i === at} className={`spr ${h.kind === "app" ? "app" : ""} ${i === at ? "on" : ""}`} onMouseMove={() => setAt(i)} onClick={() => void go(h, false)}>
                {icons.get(h.path) ? <img className="spico" src={icons.get(h.path)} alt="" /> : h.kind === "app" ? <span className="spico ph"><Icon name="file" size={16} /></span> : <FileTypeIcon name={h.name} dir={h.is_dir} />}
                {h.kind === "app" ? (
                  <span className="spn2"><span className="spn">{displayName(h)}</span><span className="muted">App</span></span>
                ) : (
                  <>
                    <span className="spn">{displayName(h)}</span>
                    <span className="spp muted" title={h.path}>{parentPath(h.path) ?? h.path}</span>
                    <span className={`spk ${kindClass(h.name, h.is_dir)}`}>{KIND_LABEL[h.kind]}</span>
                  </>
                )}
              </div>
            </div>
          ))}
          {q.trim() && !shown.length && <p className="muted spe">{status.running ? "Nothing yet. Still indexing." : "No matches."}</p>}
          {!q.trim() && <p className="muted spe">Type to search every drive by name.</p>}
        </div>
        <div className="spf">
          <span className="muted">{status.running ? `Indexing, ${status.indexed.toLocaleString()} items so far` : `${status.indexed.toLocaleString()} items indexed`}</span>
          <span style={{ flex: 1 }} />
          {q.trim() && ms !== null && <span className="muted" style={{ fontVariantNumeric: "tabular-nums" }}>{shown.length} results in {ms < 10 ? ms.toFixed(1) : Math.round(ms)} ms</span>}
          <button className="pglink" onClick={async () => { await call("search_start"); setStatus(await call("search_status")); }}>Rebuild index</button>
          <span className="faint">Enter open · Ctrl+Enter show in folder · Tab type · Esc close</span>
        </div>
      </div>
    </div>
  );
}
