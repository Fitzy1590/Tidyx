import { useState } from "react";
import { call, errMessage } from "../../lib/ipc";
import { fmtBytes, leafName } from "../../lib/format";
import { useUI } from "../../lib/ui";
import type { Bench, DupGroup, RenamePlan } from "../../lib/types";
import { Icon, type IconName } from "../Icon";

type Tool = "rename" | "dupes" | "speed" | "shred" | "diag";
const TOOLS: { id: Tool; icon: IconName; title: string; text: string }[] = [
  { id: "rename", icon: "edit", title: "Batch rename", text: "Regex find and replace with a live preview." },
  { id: "dupes", icon: "hash", title: "Duplicate finder", text: "Matches by size, then SHA-256." },
  { id: "speed", icon: "gauge", title: "Disk speed", text: "Sequential and 4K random test." },
  { id: "shred", icon: "shred", title: "Secure delete", text: "Overwrite files before removing them." },
  { id: "diag", icon: "info", title: "Diagnostics", text: "Off by default. Export a redacted log." },
];
const lines = (s: string) => s.split(/\r?\n/).map((x) => x.trim()).filter(Boolean);

export default function ToolsView() {
  const ui = useUI.getState;
  const [tool, setTool] = useState<Tool>("rename");
  const [files, setFiles] = useState("");
  const [find, setFind] = useState("");
  const [repl, setRepl] = useState("");
  const [plan, setPlan] = useState<RenamePlan[]>([]);
  const [groups, setGroups] = useState<DupGroup[] | null>(null);
  const [bench, setBench] = useState<Bench | null>(null);
  const [busy, setBusy] = useState(false);
  const [diag, setDiag] = useState(false);

  const guard = async (fn: () => Promise<void>) => {
    setBusy(true);
    try { await fn(); } catch (e) { ui().say(errMessage(e), true); }
    setBusy(false);
  };
  const clash = plan.some((p) => p.conflict);

  return (
    <div className="view on">
      <div className="vhead"><div><h1>Tools</h1><p>Small utilities. Anything that deletes asks first.</p></div></div>
      <div className="tools">
        {TOOLS.map((t) => (
          <button key={t.id} className={`tool glass ${tool === t.id ? "on" : ""}`} onClick={() => setTool(t.id)}>
            <Icon name={t.icon} /><div><h5>{t.title}</h5><p>{t.text}</p></div>
          </button>
        ))}
      </div>

      {(tool === "rename" || tool === "dupes" || tool === "shred") && (
        <div className="field">
          <label className="label" htmlFor="files">{tool === "dupes" ? "Folders to search, one path per line" : "Files, one path per line"}</label>
          <textarea id="files" className="glass mono" rows={4} value={files} onChange={(e) => setFiles(e.target.value)} style={{ borderRadius: "var(--r2)", padding: 12, color: "inherit", resize: "vertical" }} />
        </div>
      )}

      {tool === "rename" && (
        <div className="card glass">
          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr auto", gap: 12, alignItems: "end" }}>
            <div className="field" style={{ margin: 0 }}><label className="label" htmlFor="f">Find (regex)</label><input id="f" value={find} onChange={(e) => setFind(e.target.value)} /></div>
            <div className="field" style={{ margin: 0 }}><label className="label" htmlFor="r">Replace with</label><input id="r" value={repl} onChange={(e) => setRepl(e.target.value)} /></div>
            <button className="btn" disabled={busy || !files.trim()} onClick={() => guard(async () => setPlan(await call<RenamePlan[]>("rename_plan", { files: lines(files), find, replace: repl })))}>Preview</button>
          </div>
          {plan.length > 0 && (
            <>
              <div className="ren" style={{ marginTop: 16 }}>
                <div className="h">Before</div><div className="h">After</div>
                {plan.flatMap((p) => [<div key={p.from + "a"}>{leafName(p.from)}</div>, <div key={p.from + "b"} className={p.conflict ? "clash" : p.changed ? "new" : ""}>{p.conflict ? `${leafName(p.to)} (${p.conflict})` : leafName(p.to)}</div>])}
              </div>
              <div className="actions"><button className="btn pri" disabled={busy || clash || !plan.some((p) => p.changed)} onClick={() => guard(async () => { const n = await call<number>("rename_apply", { plans: plan }); ui().say(`Renamed ${n} files`); setPlan([]); })}>Rename {plan.filter((p) => p.changed).length} files</button></div>
              {clash && <p className="hint">Fix the highlighted conflicts before renaming.</p>}
            </>
          )}
        </div>
      )}

      {tool === "dupes" && (
        <div className="card glass">
          <button className="btn pri" disabled={busy || !files.trim()} onClick={() => guard(async () => setGroups(await call<DupGroup[]>("find_dupes", { roots: lines(files) })))}>{busy ? "Hashing…" : "Find duplicates"}</button>
          {groups && (groups.length === 0 ? <p className="muted" style={{ marginTop: 16 }}>No duplicates found.</p> : groups.map((g) => (
            <div key={g.sha256} style={{ marginTop: 16 }}>
              <div className="mono muted">{fmtBytes(g.size)} · {g.sha256.slice(0, 16)}… · {g.paths.length} copies, {fmtBytes(g.size * (g.paths.length - 1))} wasted</div>
              {g.paths.map((p) => <div key={p} className="mono">{p}</div>)}
            </div>
          )))}
        </div>
      )}

      {tool === "speed" && (
        <div className="card glass">
          <button className="btn pri" disabled={busy} onClick={() => guard(async () => setBench(await call<Bench>("speed_bench", { dir: lines(files)[0] ?? "", size_mb: 256, ops: 2000 })))}>{busy ? "Testing…" : "Run test"}</button>
          <p className="hint" style={{ margin: "8px 0" }}>Tests the folder on the first path line, or the temp folder when empty. Results are approximate because the OS caches reads.</p>
          {bench && (
            <div className="kpi">
              <div><b>{bench.seq_read_mbps.toFixed(0)} MB/s</b><span>Sequential read</span></div>
              <div><b>{bench.seq_write_mbps.toFixed(0)} MB/s</b><span>Sequential write</span></div>
              <div><b>{bench.rand4k_read_iops.toFixed(0)}</b><span>4K read IOPS</span></div>
              <div><b>{bench.rand4k_write_iops.toFixed(0)}</b><span>4K write IOPS</span></div>
            </div>
          )}
        </div>
      )}

      {tool === "shred" && (
        <div className="card glass">
          <div className="shredwarn"><Icon name="alert" /><span>Overwriting is not reliable on SSDs, USB flash and phones: wear levelling can keep old copies. For those, encrypt the drive and delete normally.</span></div>
          <div className="actions"><button className="btn warn" disabled={busy || !files.trim()} onClick={() => guard(async () => {
            const list = lines(files);
            if (!(await ui().confirm({ title: `Overwrite and delete ${list.length} files?`, body: "3 passes. This cannot be undone and skips the Recycle Bin.", ok: "Shred", danger: true }))) return;
            await call("shred_files", { items: list, passes: 3 });
            ui().say(`Shredded ${list.length} files`);
            setFiles("");
          })}>Shred files</button></div>
        </div>
      )}

      {tool === "diag" && (
        <div className="card glass">
          <div className={`toggle ${diag ? "on" : ""}`} role="switch" aria-checked={diag} tabIndex={0} onClick={() => guard(async () => { await call("diag_set", { on: !diag }); setDiag(!diag); })}>
            <span className="sw" />Record diagnostic log (adds no overhead while off)
          </div>
          <div className="actions" style={{ justifyContent: "flex-start" }}>
            <button className="btn" onClick={() => guard(async () => {
              const text = await call<string>("diag_export", { settings: {} });
              const url = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
              const a = Object.assign(document.createElement("a"), { href: url, download: `tidyx-diagnostics-${Date.now()}.txt` });
              a.click();
              URL.revokeObjectURL(url);
            })}>Export diagnostic package</button>
          </div>
          <p className="hint">Tokens, pairing codes and cookies are replaced with [REDACTED] before export.</p>
        </div>
      )}
    </div>
  );
}
