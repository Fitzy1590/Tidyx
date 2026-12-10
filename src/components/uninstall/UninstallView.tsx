import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { call, errMessage } from "../../lib/ipc";
import { fmtBytes } from "../../lib/format";
import { MODE_NOTE, filterSort, likelyIds, nextSort, selectedBytes, type ProgSort } from "../../lib/uninstall/programs";
import { useUI } from "../../lib/ui";
import type { Leftover, LeftoverReport, Program, ScanMode } from "../../lib/types";
import { Icon } from "../Icon";

const ROW = 48;
const MODES: ScanMode[] = ["safe", "moderate", "advanced"];
const label = (m: string) => m[0].toUpperCase() + m.slice(1);

/** Own component so the virtualizer is created with its scroll container. A shared one kept the old scroll offset after the review screen. */
function ProgRows({ rows, pick, setPick }: { rows: Program[]; pick: string | null; setPick: (id: string) => void }) {
  const scroller = useRef<HTMLDivElement>(null);
  const v = useVirtualizer({ count: rows.length, getScrollElement: () => scroller.current, estimateSize: () => ROW, overscan: 10 });
  return (
    <div className="pglist" ref={scroller} role="listbox" aria-label="Installed programs">
      <div style={{ height: v.getTotalSize(), position: "relative" }}>
        {v.getVirtualItems().map((r) => {
          const p = rows[r.index];
          return (
            <div key={p.id} role="option" aria-selected={pick === p.id} tabIndex={0} className={`pgrow ${pick === p.id ? "sel" : ""}`} style={{ position: "absolute", top: 0, left: 0, right: 0, height: ROW, transform: `translateY(${r.start}px)` }}
              onClick={() => setPick(p.id)} onKeyDown={(e) => e.key === "Enter" && setPick(p.id)}>
              <span className="pgico" />
              <span className="pgname">{p.name}</span>
              <span className="muted pgpub">{p.publisher || "-"}</span>
              <span className="mono sz" style={{ width: 88, textAlign: "right" }}>{p.size ? fmtBytes(p.size) : "-"}</span>
              <span className="mono sz" style={{ width: 104, textAlign: "right" }}>{p.install_date ?? "-"}</span>
            </div>
          );
        })}
      </div>
    </div>
  );
}

export default function UninstallView() {
  const say = useUI((s) => s.say);
  const [list, setList] = useState<Program[] | null>(null);
  const [q, setQ] = useState("");
  const [order, setOrder] = useState<{ sort: ProgSort; rev: boolean }>({ sort: "name", rev: false });
  const [pick, setPick] = useState<string | null>(null);
  const [mode, setMode] = useState<ScanMode>("moderate");
  const [restore, setRestore] = useState(false);
  const [busy, setBusy] = useState("");
  const [review, setReview] = useState<{ prog: Program; items: Leftover[]; note: string } | null>(null);
  const [on, setOn] = useState<Set<string>>(new Set());

  const load = useCallback(() => {
    setList(null);
    call<Program[]>("programs_list").then(setList).catch((e) => { setList([]); say(errMessage(e), true); });
  }, [say]);
  useEffect(load, [load]);

  const rows = useMemo(() => filterSort(list ?? [], q, order.sort, order.rev), [list, q, order]);
  const prog = rows.find((p) => p.id === pick) ?? null;

  const scanLeftovers = async (p: Program, note: string) => {
    setBusy("Looking for leftovers…");
    try {
      const items = await call<Leftover[]>("leftovers_scan", { id: p.id, mode });
      setReview({ prog: p, items, note });
      setOn(likelyIds(items));
    } catch (e) {
      say(errMessage(e), true);
    }
    setBusy("");
  };

  const uninstall = async (p: Program) => {
    if (!(await useUI.getState().confirm({ title: `Uninstall ${p.name}?`, body: `${p.name}'s own uninstaller opens next. When it finishes, TidyX looks for leftovers and lets you review them.`, ok: "Uninstall" }))) return;
    setBusy("Running the uninstaller…");
    try {
      const code = await call<number>("program_uninstall", { id: p.id, quiet: false, restore_point: restore });
      await scanLeftovers(p, code === 0 ? "The uninstaller finished." : `The uninstaller exited with code ${code}.`);
    } catch (e) {
      say(errMessage(e), true);
      setBusy("");
    }
  };

  const forced = async (p: Program) => {
    if (!(await useUI.getState().confirm({ title: `Remove ${p.name} without its uninstaller?`, body: "Use this only when the normal uninstaller is broken or missing. TidyX skips it and lists the files and registry entries it can find. You review them before anything is deleted.", ok: "Scan for leftovers", danger: true }))) return;
    await scanLeftovers(p, "No uninstaller was run.");
  };

  const remove = async () => {
    if (!review) return;
    const ids = review.items.filter((l) => on.has(l.id)).map((l) => l.id);
    const keys = review.items.filter((l) => on.has(l.id) && l.kind === "registry").length;
    if (!ids.length) return;
    if (!(await useUI.getState().confirm({ title: `Delete ${ids.length} leftover${ids.length === 1 ? "" : "s"}?`, body: `Files and folders go to the Recycle Bin.${keys ? ` ${keys} registry key${keys === 1 ? " is" : "s are"} saved to a .reg backup first.` : ""}`, ok: "Delete", danger: true }))) return;
    setBusy("Deleting…");
    try {
      let r = await call<LeftoverReport>("leftovers_delete", { ids });
      if (r.needs_admin.length) {
        const n = r.needs_admin.length;
        const go = await useUI.getState().confirm({
          title: `${n} registry key${n === 1 ? " needs" : "s need"} administrator rights`,
          body: "Windows will ask for permission. Only those registry keys are deleted in that step, and each is saved to a .reg backup first. If you decline, they stay where they are.",
          ok: "Continue",
        });
        if (go) {
          setBusy("Waiting for administrator approval…");
          try {
            const e = await call<LeftoverReport>("leftovers_delete_elevated", { ids: r.needs_admin });
            r = { deleted: [...r.deleted, ...e.deleted], failed: [...r.failed, ...e.failed], needs_admin: [] };
          } catch (err) {
            say(errMessage(err), true);
          }
        }
      }
      const left = r.needs_admin.length;
      say(r.failed.length ? `Deleted ${r.deleted.length}, ${r.failed.length} failed: ${r.failed[0][1]}` : left ? `Deleted ${r.deleted.length}, ${left} still need administrator rights` : `Deleted ${r.deleted.length} leftover${r.deleted.length === 1 ? "" : "s"}`, r.failed.length > 0);
      setReview((cur) => (cur ? { ...cur, items: cur.items.filter((l) => !r.deleted.includes(l.id)) } : cur));
      setOn((s) => new Set([...s].filter((i) => !r.deleted.includes(i))));
    } catch (e) {
      say(errMessage(e), true);
    }
    setBusy("");
  };

  if (review) {
    const { items } = review;
    return (
      <div className="view on">
        <div className="vhead">
          <div><h1>Leftovers from {review.prog.name}</h1><p>{review.note} {items.length ? `${items.length} found, ${fmtBytes(items.reduce((a, l) => a + l.size, 0))}.` : "Nothing left to remove."}</p></div>
          <span className="grow" />
          <button className="btn" onClick={() => { setReview(null); load(); }}>Done</button>
        </div>
        <div className="glass pgreview">
          <div className="pgh"><span style={{ width: 44 }} /><span style={{ width: 88 }}>Kind</span><span style={{ flex: 1 }}>Location</span><span style={{ width: 88, textAlign: "right" }}>Size</span><span style={{ width: 120, textAlign: "right" }}>Confidence</span></div>
          <div className="pglist">
            {items.map((l) => (
              <div className="crow pgl" key={l.id}>
                <button className={`chk ${on.has(l.id) ? "on" : ""}`} role="checkbox" aria-checked={on.has(l.id)} aria-label={l.path} onClick={() => setOn((s) => { const n = new Set(s); if (!n.delete(l.id)) n.add(l.id); return n; })}><i /></button>
                <span className="muted" style={{ width: 88 }}>{l.kind === "registry" ? "Registry" : l.kind === "folder" ? "Folder" : "File"}</span>
                <span className="mono pgpath">{l.path}</span>
                <span className="mono sz" style={{ width: 88, textAlign: "right" }}>{l.kind === "registry" ? "-" : fmtBytes(l.size)}</span>
                <span style={{ width: 120, textAlign: "right", color: l.confidence === "likely" ? "var(--emerald)" : "var(--amber)" }}>{l.confidence === "likely" ? "Likely leftover" : "Check first"}</span>
              </div>
            ))}
          </div>
        </div>
        <div className="pgfoot">
          <span className="muted" style={{ flex: 1 }}>Registry entries are exported to a .reg backup before deletion. Files go to the Recycle Bin.</span>
          <button className="btn" onClick={() => setOn(likelyIds(items))}>Select likely only</button>
          <button className="btn warn" disabled={!!busy || !on.size} onClick={remove}>{busy || `Delete ${on.size} selected (${fmtBytes(selectedBytes(items, on))})`}</button>
        </div>
      </div>
    );
  }

  return (
    <div className="view on">
      <div className="vhead">
        <div><h1>Programs</h1><p>{list ? `${list.length} installed programs` : "Reading installed programs…"}</p></div>
        <span className="grow" />
        <button className="btn" onClick={load} aria-label="Reload programs"><Icon name="refresh" size={16} /> Reload</button>
      </div>
      <div className="pg">
        <div className="pgmain glass">
          <div className="pgtools">
            <input className="pgsearch" aria-label="Search programs" placeholder="Search programs" value={q} onChange={(e) => setQ(e.target.value)} />
          </div>
          <div className="pgh" role="row">
            <span style={{ width: 28 }} />
            {(
              [["name", "Name", { flex: 1 }], ["publisher", "Publisher", { width: 160 }], ["size", "Size", { width: 88, justifyContent: "flex-end" }], ["date", "Installed", { width: 104, justifyContent: "flex-end" }]] as [ProgSort, string, React.CSSProperties][]
            ).map(([k, text, st]) => {
              const active = order.sort === k;
              const asc = (k === "name" || k === "publisher") !== order.rev;
              return (
                <button key={k} role="columnheader" className={`pgsort ${active ? "on" : ""}`} style={st} aria-sort={active ? (asc ? "ascending" : "descending") : "none"} onClick={() => setOrder((o) => nextSort(o, k))}>
                  {text}{active && <Icon name="up" size={12} style={{ transform: asc ? undefined : "rotate(180deg)" }} />}
                </button>
              );
            })}
          </div>
          {list && !rows.length && <p className="muted" style={{ padding: 16 }}>{list.length ? "No program matches." : "No programs found."}</p>}
          <ProgRows rows={rows} pick={pick} setPick={setPick} />
        </div>
        <aside className="pgside glass" aria-label="Selected program">
          {prog ? (
            <>
              <div className="pginfo">
                <h2>{prog.name}</h2>
                {prog.install_location && <div className="mono sz muted" style={{ wordBreak: "break-all" }}>{prog.install_location}</div>}
                <dl className="tfdl">
                  <dt>Publisher</dt><dd>{prog.publisher || "-"}</dd>
                  <dt>Version</dt><dd className="sz">{prog.version || "-"}</dd>
                  <dt>Size</dt><dd className="sz">{prog.size ? fmtBytes(prog.size) : "-"}</dd>
                </dl>
                <div className="muted">After uninstall, scan for leftovers</div>
                <div className="seg" role="radiogroup" aria-label="Scan depth">
                  {MODES.map((m) => <button key={m} role="radio" aria-checked={mode === m} className={mode === m ? "on" : ""} style={{ flex: 1 }} onClick={() => setMode(m)}>{label(m)}</button>)}
                </div>
                <div className="muted" style={{ fontSize: 13 }}>{MODE_NOTE[mode]}</div>
                <label className="pgchk"><input type="checkbox" checked={restore} onChange={(e) => setRestore(e.target.checked)} /> Create a restore point first. Needs administrator rights.</label>
              </div>
              <div className="tfact">
                <button className="btn pri" disabled={!!busy} onClick={() => uninstall(prog)}>{busy || "Uninstall"}</button>
                <button className="btn" disabled={!!busy} onClick={() => forced(prog)}>Forced uninstall</button>
              </div>
            </>
          ) : <p className="muted">Pick a program to uninstall it and clean up what it leaves behind.</p>}
        </aside>
      </div>
    </div>
  );
}
