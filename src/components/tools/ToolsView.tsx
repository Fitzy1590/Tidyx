import { useEffect, useState } from "react";
import { call, errMessage } from "../../lib/ipc";
import { fmtBytes, leafName } from "../../lib/format";
import { useUI } from "../../lib/ui";
import type { DiskReport, DupGroup, RenamePlan, Volume } from "../../lib/types";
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
  const [vols, setVols] = useState<Volume[]>([]);
  const [vol, setVol] = useState("");
  const [report, setReport] = useState<DiskReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [diag, setDiag] = useState(false);
  const [exported, setExported] = useState("");

  const guard = async (fn: () => Promise<void>) => {
    setBusy(true);
    try { await fn(); } catch (e) { ui().say(errMessage(e), true); }
    setBusy(false);
  };
  useEffect(() => {
    if (tool !== "speed" || vols.length) return;
    void call<Volume[]>("volumes").then((v) => {
      setVols(v);
      setVol(v[0]?.path ?? "");
    });
  }, [tool, vols.length]);
  useEffect(() => {
    void call<boolean>("diag_get").then(setDiag).catch(() => {});
  }, []);
  const pickVol = (p: string) => {
    setVol(p);
    setReport(null);
  };
  const runSpeed = (test: boolean) => guard(async () => {
    const v = vols.find((x) => x.path === vol);
    setReport(await call<DiskReport>("disk_report", { volume: vol, free_pct: v && v.total ? (v.free / v.total) * 100 : null, run_test: test }));
  });
  const act = (a: NonNullable<DiskReport["recs"][number]["action"]>) => (a === "cleaner" ? ui().setView("cleaner") : guard(async () => { await call("open_tool", { action: a }); }));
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
          <div className="seg" role="group" aria-label="Drive to test" style={{ alignSelf: "flex-start", marginBottom: 16 }}>
            {vols.map((v) => <button key={v.path} className={v.path === vol ? "on" : ""} onClick={() => pickVol(v.path)}>{v.path.replace(/\\$/, "")} {v.name}</button>)}
          </div>
          <button className="btn pri" disabled={busy || !vol} onClick={() => runSpeed(true)}>{busy ? "Testing…" : "Run test"}</button>
          <p className="hint" style={{ margin: "8px 0" }}>Writes a 256 MiB scratch file on the selected drive, then removes it. Read speed is inflated because the OS caches reads, so judge the drive by the write figures.</p>
          {report && (
            <>
              <p className="hint" style={{ marginBottom: 16 }}>{[report.facts.model, report.facts.kind !== "unknown" ? report.facts.kind.toUpperCase() : null, report.facts.fs, report.facts.free_pct != null ? `${report.facts.free_pct.toFixed(0)}% free` : null].filter(Boolean).join(" · ") || "Device type could not be read"}</p>
              {report.bench && (
                <div className="kpi">
                  <div><b>{report.bench.seq_write_mbps.toFixed(0)} MB/s</b><span>Sequential write</span></div>
                  <div><b>{report.bench.rand4k_write_iops.toFixed(0)}</b><span>4K write IOPS</span></div>
                  <div><b>{report.bench.seq_read_mbps.toFixed(0)} MB/s</b><span>Sequential read (cached)</span></div>
                  <div><b>{report.bench.rand4k_read_iops.toFixed(0)}</b><span>4K read IOPS</span></div>
                </div>
              )}
              <ul className="recs">
                {report.recs.map((r) => (
                  <li key={r.id} className={`rec ${r.level}`}>
                    <span className="recdot" />
                    <div><b>{r.title}</b><p>{r.detail}</p></div>
                    {r.action && <button className="btn" disabled={busy} onClick={() => act(r.action!)}>{{ optimize_drives: "Open Optimize Drives", storage_settings: "Open Storage settings", cleaner: "Open Cleaner" }[r.action]}</button>}
                  </li>
                ))}
              </ul>
            </>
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
              setExported(await call<string>("diag_export", { settings: {} }));
            })}>Export diagnostic package</button>
          </div>
          {exported && (
            <p className="hint">Saved to <span className="mono">{exported}</span> <button className="btn" onClick={() => guard(async () => { await call("reveal_path", { path: exported }); })}>Show in folder</button></p>
          )}
          <p className="hint">Tokens, pairing codes and cookies are replaced with [REDACTED] before export.</p>
        </div>
      )}
    </div>
  );
}
