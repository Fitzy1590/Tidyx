import { paneTab, useTabs } from "../../lib/explorer/tabStore";
import { dropItems } from "../../lib/explorer/fsApi";
import { errMessage } from "../../lib/ipc";
import { useUI } from "../../lib/ui";
import { Icon } from "../Icon";

/** Shelf: items collected from many folders. Copy or move them into the focused folder. */
export function ShelfBar() {
  const shelf = useUI((s) => s.shelf);
  const dest = useTabs((s) => paneTab(s, s.focus).path);
  if (!shelf.length) return null;
  const go = async (move: boolean) => {
    const ui = useUI.getState();
    try {
      ui.say(await dropItems(shelf.map((path) => ({ path, is_dir: false })), dest, move));
      if (move) ui.clearShelf();
      ui.bump();
    } catch (e) {
      ui.say(errMessage(e));
    }
  };
  return (
    <div className="shelf glass" role="region" aria-label="Shelf" style={{ display: "flex", alignItems: "center", gap: 8, padding: "6px 12px", borderTop: "1px solid var(--line)" }}>
      <Icon name="archive" size={16} />
      <span>Shelf: {shelf.length} item{shelf.length === 1 ? "" : "s"}</span>
      <span className="faint" style={{ flex: 1, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>→ {dest}</span>
      <button className="btn" style={{ minHeight: 44 }} disabled={!dest} onClick={() => go(false)}>Copy here</button>
      <button className="btn" style={{ minHeight: 44 }} disabled={!dest} onClick={() => go(true)}>Move here</button>
      <button className="btn" style={{ minHeight: 44 }} onClick={() => useUI.getState().clearShelf()}>Clear</button>
    </div>
  );
}
