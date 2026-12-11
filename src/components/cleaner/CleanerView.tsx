import { useEffect, useMemo, useState } from "react";
import { call, errMessage } from "../../lib/ipc";
import { fmtBytes } from "../../lib/format";
import { reclaim } from "../../lib/cleaner/reclaim";
import { initialOn, KEY, loadSaved } from "../../lib/cleaner/selection";
import { useUI } from "../../lib/ui";
import type { CleanReport, CleanScan, Target } from "../../lib/types";
import { Icon } from "../Icon";

type Row = Target & { bytes: number; files: number; blocked: string | null; on: boolean };
const RISK = { Safe: "safe", Caution: "caution", Advanced: "adv" } as const;

export default function CleanerView() {
  const ui = useUI.getState;
  const [rows, setRows] = useState<Row[]>([]);
  const [scanned, setScanned] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const saved = loadSaved(localStorage.getItem(KEY));
    void call<Target[]>("cleaner_targets").then((t) => setRows(t.map((x) => ({ ...x, bytes: 0, files: 0, blocked: null, on: initialOn(x, saved) }))));
  }, []);

  const toggle = (id: string) => {
    setRows((rs) => {
      const next = rs.map((x) => (x.id === id ? { ...x, on: !x.on } : x));
      const remembered = Object.fromEntries(next.filter((x) => x.risk !== "Advanced").map((x) => [x.id, x.on]));
      localStorage.setItem(KEY, JSON.stringify(remembered));
      return next;
    });
  };

  const scan = async () => {
    setBusy(true);
    try {
      const r = await call<CleanScan[]>("cleaner_scan", { ids: rows.map((x) => x.id) });
      const m = new Map(r.map((x) => [x[0], x]));
      setRows((rs) => rs.map((x) => ({ ...x, bytes: m.get(x.id)?.[1] ?? 0, files: m.get(x.id)?.[2] ?? 0, blocked: m.get(x.id)?.[3] ?? null })));
      setScanned(true);
    } catch (e) {
      ui().say(errMessage(e), true);
    }
    setBusy(false);
  };

  const total = useMemo(() => reclaim(rows.map((r) => ({ id: r.id, bytes: r.bytes, selected: r.on, risk: r.risk, blocked: !!r.blocked }))), [rows]);
  const groups = useMemo(() => (["Windows", "Android"] as const).map((p) => [p, rows.filter((r) => r.platform === p)] as const).filter(([, l]) => l.length), [rows]);

  const clean = async () => {
    const pick = rows.filter((r) => r.on && !r.blocked);
    const ok = await ui().confirm({
      title: `Delete ${fmtBytes(total.bytes)} from ${pick.length} locations?`,
      body: "Files go through the same list you just scanned. This cannot be undone.",
      ok: "Clean",
      danger: true,
    });
    if (!ok) return;
    if (pick.some((r) => r.needs_second_confirm) && !(await ui().confirm({ title: "Windows Update cache", body: "Windows will ask for administrator permission. Windows Update stops for a moment, its download folder is emptied, then it starts again. Pending updates download again. Continue?", ok: "Continue", danger: true }))) return;
    setBusy(true);
    try {
      const plain = pick.filter((x) => !x.needs_admin);
      const admin = pick.some((x) => x.needs_admin);
      const r: CleanReport = { deleted: 0, bytes: 0, skipped: 0 };
      const add = (x: CleanReport) => {
        r.deleted += x.deleted;
        r.bytes += x.bytes;
        r.skipped += x.skipped;
      };
      if (plain.length) add(await call<CleanReport>("cleaner_clean", { ids: plain.map((x) => x.id) }));
      if (admin) add(await call<CleanReport>("cleaner_clean_elevated"));
      ui().say(`Cleaned ${fmtBytes(r.bytes)} (${r.deleted} files${r.skipped ? `, ${r.skipped} skipped` : ""})`);
      await scan();
    } catch (e) {
      ui().say(errMessage(e), true);
    }
    setBusy(false);
  };

  return (
    <div className="view on">
      <div className="vhead">
        <div><h1>Cleaner</h1><p>Scan first. Nothing is deleted until you confirm.</p></div>
        <span className="grow" />
        <button className="btn pri" disabled={busy || !rows.length} onClick={scan}>{busy ? "Working…" : scanned ? "Rescan" : "Scan"}</button>
      </div>
      {groups.map(([p, list]) => (
        <section className="cgroup glass" key={p}>
          <h4><Icon name={p === "Android" ? "phone" : "drive"} size={16} />{p}</h4>
          {list.map((r) => (
            <div className="crow" key={r.id}>
              <button className={`chk ${r.on && !r.blocked ? "on" : ""}`} role="checkbox" aria-checked={r.on && !r.blocked} aria-label={r.label} disabled={!!r.blocked} onClick={() => toggle(r.id)}><i /></button>
              <div>
                <div>{r.label}</div>
                <div className="p">{r.blocked ? `Close ${r.blocked} to clean this` : r.note ?? (scanned ? `${r.files.toLocaleString()} files` : "Not scanned")}</div>
              </div>
              <span className="mono muted" style={{ textAlign: "right" }}>{scanned ? fmtBytes(r.bytes) : ""}</span>
              <span className={`risk ${RISK[r.risk]}`}>{r.risk === "Advanced" ? "Advanced" : r.risk}</span>
            </div>
          ))}
        </section>
      ))}
      <div className="reclaim glass">
        <div><div className="label" style={{ margin: 0 }}>Reclaimable</div><b>{fmtBytes(total.bytes)}</b></div>
        <span className="grow" style={{ flex: 1 }} />
        {total.includesAdvanced && <span className="risk adv">Includes advanced items</span>}
        <button className="btn pri" disabled={busy || !scanned || !total.count} onClick={clean}>Clean selected</button>
      </div>
    </div>
  );
}
