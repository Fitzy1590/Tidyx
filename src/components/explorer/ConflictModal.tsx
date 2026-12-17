import { useUI } from "../../lib/ui";

/** Asked when a copy or move would hit existing names. Replace cannot be undone. */
export function ConflictModal() {
  const c = useUI((s) => s.conflict);
  const set = useUI((s) => s.setConflict);
  if (!c) return null;
  const pick = (p: "overwrite" | "skip" | "rename" | null) => (set(null), c.answer(p));
  return (
    <div className="scrim on" onMouseDown={(e) => e.target === e.currentTarget && pick(null)}>
      <div className="modal glass" role="dialog" aria-modal="true" aria-label="Name conflict" onKeyDown={(e) => e.key === "Escape" && pick(null)}>
        <h2>{c.names.length === 1 ? "An item with this name exists" : `${c.names.length} items already exist`}</h2>
        <p className="mono muted" style={{ margin: "8px 0 12px", maxHeight: 120, overflow: "auto" }}>
          {c.names.slice(0, 8).join(", ")}{c.names.length > 8 ? ` and ${c.names.length - 8} more` : ""}
        </p>
        <p className="muted">Applies to all. Replace cannot be undone.</p>
        <div className="actions">
          <button className="btn" onClick={() => pick(null)}>Cancel</button>
          <button className="btn" onClick={() => pick("skip")}>Skip</button>
          <button className="btn" autoFocus onClick={() => pick("rename")}>Keep both</button>
          <button className="btn pri" style={{ background: "var(--red)" }} onClick={() => pick("overwrite")}>Replace</button>
        </div>
      </div>
    </div>
  );
}
