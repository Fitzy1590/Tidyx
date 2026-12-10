import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { call, errMessage } from "../../lib/ipc";
import { fmtBytes } from "../../lib/format";
import { MODE_NOTE, allTicked, defaultTicks, filterSort, nextSort, selectedBytes, tickAll, tickRange, toggleOne, type ProgSort } from "../../lib/uninstall/programs";
import { useUI } from "../../lib/ui";
import type { LeftoverReport, Program, ProgramLeftovers, ScanMode } from "../../lib/types";
import { Icon } from "../Icon";

const ROW = 48;
const MODES: ScanMode[] = ["safe", "moderate", "advanced"];
const label = (m: string) => m[0].toUpperCase() + m.slice(1);
const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? "" : "s"}`;

interface Review {
  groups: ProgramLeftovers[];
  warnings: Record<string, string>;
  notes: string[];
}

/** Own component so the virtualizer is created with its scroll container. A shared one kept the old scroll offset after the review screen. */
function ProgRows({ rows, pick, checked, onPick, onCheck }: { rows: Program[]; pick: string | null; checked: Set<string>; onPick: (id: string, e: React.MouseEvent) => void; onCheck: (id: string, shift: boolean) => void }) {
  const scroller = useRef<HTMLDivElement>(null);
  const v = useVirtualizer({ count: rows.length, getScrollElement: () => scroller.current, estimateSize: () => ROW, overscan: 10 });
  return (
    <div className="pglist" ref={scroller} role="listbox" aria-label="Installed programs" aria-multiselectable>
      <div style={{ height: v.getTotalSize(), position: "relative" }}>
        {v.getVirtualItems().map((r) => {
          const p = rows[r.index];
          const on = checked.has(p.id);
          return (
            <div key={p.id} role="option" aria-selected={on || pick === p.id} tabIndex={0} className={`pgrow ${on || (!checked.size && pick === p.id) ? "sel" : ""}`} style={{ position: "absolute", top: 0, left: 0, right: 0, height: ROW, transform: `translateY(${r.start}px)` }}
              onClick={(e) => onPick(p.id, e)} onKeyDown={(e) => { if (e.key === "Enter") onCheck(p.id, false); }}>
              <button className={`chk pgchk-box ${on ? "on" : ""}`} role="checkbox" aria-checked={on} aria-label={`Select ${p.name}`} onClick={(e) => { e.stopPropagation(); onCheck(p.id, e.shiftKey); }}><i /></button>
              <span className="pgname">{p.name}</span>
              <span className="muted pgpub">{p.publisher || "-"}</span>
              <span className="sz" style={{ width: 88, textAlign: "right" }}>{p.size ? fmtBytes(p.size) : "-"}</span>
              <span className="sz" style={{ width: 104, textAlign: "right" }}>{p.install_date ?? "-"}</span>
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
  const [checked, setChecked] = useState<Set<string>>(new Set());
  const [anchor, setAnchor] = useState<string | null>(null);
  const [mode, setMode] = useState<ScanMode>("moderate");
  const [restore, setRestore] = useState(false);
  const [busy, setBusy] = useState("");
  const [batch, setBatch] = useState(false);
  const stop = useRef(false);
  const [review, setReview] = useState<Review | null>(null);
  const [on, setOn] = useState<Set<string>>(new Set());

  const load = useCallback(() => {
    setList(null);
    call<Program[]>("programs_list").then(setList).catch((e) => { setList([]); say(errMessage(e), true); });
  }, [say]);
  useEffect(load, [load]);

  const rows = useMemo(() => filterSort(list ?? [], q, order.sort, order.rev), [list, q, order]);
  const sel = useMemo(() => (list ?? []).filter((p) => checked.has(p.id)), [list, checked]);
  const prog = sel.length ? null : rows.find((p) => p.id === pick) ?? null;
  const targets = sel.length ? sel : prog ? [prog] : [];

  const onCheck = (id: string, shift: boolean) => {
    setChecked((c) => (shift ? tickRange(rows, c, anchor, id) : toggleOne(c, id)));
    setAnchor(id);
  };
  const onPick = (id: string, e: React.MouseEvent) => {
    if (e.shiftKey) onCheck(id, true);
    else if (e.ctrlKey || e.metaKey) onCheck(id, false);
    else if (checked.size) onCheck(id, false); // multi-select active: a plain click adds or removes the row
    else setPick(id);
  };

  /** Runs each uninstaller in turn (unless forced), then scans all of them for leftovers in one pass. */
  const run = async (progs: Program[], forced: boolean) => {
    const n = progs.length;
    const confirmed = await useUI.getState().confirm(
      forced
        ? { title: n === 1 ? `Remove ${progs[0].name} without its uninstaller?` : `Remove ${plural(n, "program")} without their uninstallers?`, body: "Use this only when the normal uninstaller is broken or missing. TidyX skips it and lists the files and registry entries it can find. You review them before anything is deleted.", ok: "Scan for leftovers", danger: true }
        : { title: n === 1 ? `Uninstall ${progs[0].name}?` : `Uninstall ${plural(n, "program")}?`, body: n === 1 ? `${progs[0].name}'s own uninstaller opens next. When it finishes, TidyX looks for leftovers and lets you review them.` : "Each program's own uninstaller opens in turn, so you may need to click through them. When they are done, TidyX looks for leftovers in all of them and lets you review everything together.", ok: "Uninstall" },
    );
    if (!confirmed) return;
    stop.current = false;
    setBatch(n > 1);
    const codes: Record<string, number | null> = {};
    const notes: string[] = [];
    const scanIds: string[] = [];
    if (forced) progs.forEach((p) => { codes[p.id] = null; scanIds.push(p.id); });
    else {
      for (const [i, p] of progs.entries()) {
        if (stop.current) { notes.push(`Stopped before ${plural(n - i, "program")}: ${progs.slice(i).map((x) => x.name).join(", ")}.`); break; }
        setBusy(n > 1 ? `Uninstalling ${i + 1} of ${n}: ${p.name}` : "Running the uninstaller…");
        try {
          // One restore point covers the whole batch: Windows allows only one a day by default.
          codes[p.id] = await call<number>("program_uninstall", { id: p.id, quiet: false, restore_point: restore && i === 0 });
          scanIds.push(p.id);
        } catch (e) {
          notes.push(`${p.name}: ${errMessage(e)}`);
        }
      }
    }
    if (!scanIds.length) { say(notes[0] ?? "Nothing was uninstalled", true); setBusy(""); setBatch(false); return; }
    setBusy("Looking for leftovers…");
    try {
      const groups = await call<ProgramLeftovers[]>("leftovers_scan", { ids: scanIds, mode });
      const ticks = new Set<string>();
      const warnings: Record<string, string> = {};
      for (const g of groups) {
        const d = defaultTicks(g, { forced, exitCode: codes[g.program] ?? null });
        d.ticked.forEach((i) => ticks.add(i));
        if (d.warning) warnings[g.program] = d.warning;
      }
      setReview({ groups, warnings, notes });
      setOn(ticks);
      setChecked(new Set());
    } catch (e) {
      say(errMessage(e), true);
    }
    setBusy("");
    setBatch(false);
  };

  const items = review ? review.groups.flatMap((g) => g.items) : [];

  const remove = async () => {
    if (!review) return;
    const ids = items.filter((l) => on.has(l.id)).map((l) => l.id);
    const keys = items.filter((l) => on.has(l.id) && l.kind === "registry").length;
    if (!ids.length) return;
    if (!(await useUI.getState().confirm({ title: `Delete ${plural(ids.length, "leftover")}?`, body: `Files and folders go to the Recycle Bin.${keys ? ` ${plural(keys, "registry key")} saved to a .reg backup first.` : ""}`, ok: "Delete", danger: true }))) return;
    setBusy("Deleting…");
    try {
      let r = await call<LeftoverReport>("leftovers_delete", { ids });
      if (r.needs_admin.length) {
        const n = r.needs_admin.length;
        const go = await useUI.getState().confirm({
          title: `${plural(n, "registry key")} ${n === 1 ? "needs" : "need"} administrator rights`,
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
      say(r.failed.length ? `Deleted ${r.deleted.length}, ${r.failed.length} failed: ${r.failed[0][1]}` : left ? `Deleted ${r.deleted.length}, ${left} still need administrator rights` : `Deleted ${plural(r.deleted.length, "leftover")}`, r.failed.length > 0);
      setReview((cur) => (cur ? { ...cur, groups: cur.groups.map((g) => ({ ...g, items: g.items.filter((l) => !r.deleted.includes(l.id)) })) } : cur));
      setOn((s) => new Set([...s].filter((i) => !r.deleted.includes(i))));
    } catch (e) {
      say(errMessage(e), true);
    }
    setBusy("");
  };

  if (review) {
    const { groups } = review;
    const multi = groups.length > 1;
    const likely = new Set(items.filter((l) => l.confidence === "likely" && !review.warnings[groups.find((g) => g.items.includes(l))!.program]).map((l) => l.id));
    return (
      <div className="view on">
        <div className="vhead">
          <div>
            <h1>{multi ? `Leftovers from ${groups.length} programs` : `Leftovers from ${groups[0].name}`}</h1>
            <p>{items.length ? `${items.length} found, ${fmtBytes(items.reduce((a, l) => a + l.size, 0))}.` : "Nothing left to remove."} {review.notes.join(" ")}</p>
          </div>
          <span className="grow" />
          <button className="btn" onClick={() => { setReview(null); load(); }}>Done</button>
        </div>
        <div className="glass pgreview">
          <div className="pgh"><span style={{ width: 44 }} /><span style={{ width: 88 }}>Kind</span><span style={{ flex: 1 }}>Location</span><span style={{ width: 88, textAlign: "right" }}>Size</span><span style={{ width: 120, textAlign: "right" }}>Confidence</span></div>
          <div className="pglist">
            {groups.map((g) => (
              <section key={g.program}>
                {(multi || review.warnings[g.program]) && (
                  <div className="pggroup">
                    <b>{g.name}</b>
                    <span className="muted">{plural(g.items.length, "item")}</span>
                    {review.warnings[g.program] && <span className="pgwarn">{review.warnings[g.program]}</span>}
                    <span style={{ flex: 1 }} />
                    {g.items.length > 0 && <button className="pglink" onClick={() => setOn((s) => { const all = g.items.every((l) => s.has(l.id)); const n = new Set(s); g.items.forEach((l) => (all ? n.delete(l.id) : n.add(l.id))); return n; })}>Toggle all</button>}
                  </div>
                )}
                {g.items.map((l) => (
                  <div className="crow pgl" key={l.id}>
                    <button className={`chk ${on.has(l.id) ? "on" : ""}`} role="checkbox" aria-checked={on.has(l.id)} aria-label={l.path} onClick={() => setOn((s) => toggleOne(s, l.id))}><i /></button>
                    <span className="muted" style={{ width: 88 }}>{l.kind === "registry" ? "Registry" : l.kind === "folder" ? "Folder" : "File"}</span>
                    <span className="pgpath">{l.path}</span>
                    <span className="sz" style={{ width: 88, textAlign: "right" }}>{l.kind === "registry" ? "-" : fmtBytes(l.size)}</span>
                    <span style={{ width: 120, textAlign: "right", color: l.confidence === "likely" ? "var(--emerald)" : "var(--amber)" }}>{l.confidence === "likely" ? "Likely leftover" : "Check first"}</span>
                  </div>
                ))}
              </section>
            ))}
          </div>
        </div>
        <div className="pgfoot">
          <span className="muted" style={{ flex: 1 }}>Registry entries are exported to a .reg backup before deletion. Files go to the Recycle Bin.</span>
          <button className="btn" onClick={() => setOn(likely)}>Select all likely</button>
          <button className="btn warn" disabled={!!busy || !on.size} onClick={remove}>{busy || `Delete ${on.size} selected (${fmtBytes(selectedBytes(items, on))})`}</button>
        </div>
      </div>
    );
  }

  const allOn = allTicked(rows, checked);
  return (
    <div className="view on">
      <div className="vhead">
        <div><h1>Programs</h1><p>{list ? `${list.length} installed programs${sel.length ? `, ${sel.length} selected` : ""}` : "Reading installed programs…"}</p></div>
        <span className="grow" />
        {busy && <span className="muted" role="status">{busy}</span>}
        {busy && batch && <button className="btn" onClick={() => { stop.current = true; }}>Stop after this one</button>}
        <button className="btn" onClick={load} disabled={!!busy} aria-label="Reload programs"><Icon name="refresh" size={16} /> Reload</button>
      </div>
      <div className="pg">
        <div className="pgmain glass">
          <div className="pgtools">
            <input className="pgsearch" aria-label="Search programs" placeholder="Search programs" value={q} onChange={(e) => setQ(e.target.value)} />
          </div>
          <div className="pgh" role="row">
            <button className={`chk pgchk-box ${allOn ? "on" : ""}`} role="checkbox" aria-checked={allOn} aria-label="Select all shown programs" disabled={!rows.length} onClick={() => setChecked((c) => tickAll(rows, c, !allOn))}><i /></button>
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
          <ProgRows rows={rows} pick={pick} checked={checked} onPick={onPick} onCheck={onCheck} />
        </div>
        <aside className="pgside glass" aria-label="Selected programs">
          {targets.length ? (
            <>
              <div className="pginfo">
                {sel.length ? (
                  <>
                    <h2>{plural(sel.length, "program")} selected</h2>
                    <div className="muted">{fmtBytes(sel.reduce((a, p) => a + p.size, 0)) || "0 B"} recorded in total</div>
                    <ul className="pgnames">{sel.slice(0, 6).map((p) => <li key={p.id}>{p.name}</li>)}{sel.length > 6 && <li className="muted">and {sel.length - 6} more</li>}</ul>
                    <button className="pglink" onClick={() => setChecked(new Set())}>Clear selection</button>
                  </>
                ) : (
                  <>
                    <h2>{targets[0].name}</h2>
                    {targets[0].install_location && <div className="sz muted" style={{ wordBreak: "break-all" }}>{targets[0].install_location}</div>}
                    <dl className="tfdl">
                      <dt>Publisher</dt><dd>{targets[0].publisher || "-"}</dd>
                      <dt>Version</dt><dd className="sz">{targets[0].version || "-"}</dd>
                      <dt>Size</dt><dd className="sz">{targets[0].size ? fmtBytes(targets[0].size) : "-"}</dd>
                    </dl>
                  </>
                )}
                <div className="muted">After uninstall, scan for leftovers</div>
                <div className="seg" role="radiogroup" aria-label="Scan depth">
                  {MODES.map((m) => <button key={m} role="radio" aria-checked={mode === m} className={mode === m ? "on" : ""} style={{ flex: 1 }} onClick={() => setMode(m)}>{label(m)}</button>)}
                </div>
                <div className="muted" style={{ fontSize: 13 }}>{MODE_NOTE[mode]}</div>
                <label className="pgchk"><input type="checkbox" checked={restore} onChange={(e) => setRestore(e.target.checked)} /> Create a restore point first. Needs administrator rights.</label>
              </div>
              <div className="tfact">
                <button className="btn pri" disabled={!!busy} onClick={() => run(targets, false)}>{busy ? "Working…" : targets.length > 1 ? `Uninstall ${targets.length} programs` : "Uninstall"}</button>
                <button className="btn" disabled={!!busy} onClick={() => run(targets, true)}>{targets.length > 1 ? `Forced uninstall ${targets.length}` : "Forced uninstall"}</button>
              </div>
            </>
          ) : <p className="muted">Pick a program to uninstall it and clean up what it leaves behind. Tick several to uninstall them in one go.</p>}
        </aside>
      </div>
    </div>
  );
}
