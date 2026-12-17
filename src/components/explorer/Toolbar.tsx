import { activeTab, paneTab, useTabs } from "../../lib/explorer/tabStore";
import { parentPath } from "../../lib/format";
import { usePlaces } from "../../lib/explorer/places";
import { useUI } from "../../lib/ui";
import { Icon } from "../Icon";
import { AddressBar } from "./AddressBar";
import { clearSizeCache } from "./FilePane";

export function Toolbar({ filter, setFilter }: { filter: string; setFilter: (s: string) => void }) {
  const tab = useTabs((s) => paneTab(s, s.focus));
  const dual = useTabs((s) => s.dual);
  const focus = useTabs((s) => s.focus);
  const { goBack, goForward, goUp, toggleDual, setView } = useTabs.getState();
  const sync = useTabs((s) => s.sync);
  const compare = useTabs((s) => s.compare);
  const grid = tab.view === "grid";
  const bump = useUI((s) => s.bump);
  const marked = usePlaces((s) => s.bookmarks.includes(tab.path));
  const parent = parentPath(tab.path);
  return (
    <div className="toolbar">
      <button className="iconbtn" aria-label="Back" disabled={!tab.back.length} onClick={() => goBack(focus)}><Icon name="back" /></button>
      <button className="iconbtn" aria-label="Forward" disabled={!tab.fwd.length} onClick={() => goForward(focus)}><Icon name="fwd" /></button>
      <button className="iconbtn" aria-label="Up one level" disabled={!parent} onClick={() => goUp(focus)}><Icon name="up" /></button>
      <AddressBar />
      <button className="iconbtn" aria-label="New folder" title="New folder (Ctrl+Shift+N)" disabled={!tab.path || /^[a-z]+:\/\//i.test(tab.path)} onClick={() => useUI.getState().requestNewFolder()}><Icon name="folderplus" /></button>
      <button className={`iconbtn ${marked ? "on" : ""}`} aria-label={marked ? "Remove bookmark" : "Bookmark this folder"} aria-pressed={marked} title={marked ? "Remove bookmark" : "Bookmark this folder"} disabled={!tab.path || /^[a-z]+:\/\//i.test(tab.path)} onClick={() => usePlaces.getState().bookmark(tab.path)}><Icon name="bookmark" /></button>
      <button className="iconbtn" aria-label="Search this computer" title="Search this computer (Ctrl+K)" onClick={() => useUI.getState().setPalette(true)}><Icon name="search" /></button>
      <label className="search glass" style={{ display: "flex", alignItems: "center", gap: 8, height: 40, padding: "0 12px", borderRadius: "var(--r2)" }}>
        <Icon name="search" size={16} />
        <input value={filter} onChange={(e) => setFilter(e.target.value)} placeholder="Filter this folder" aria-label="Filter this folder" style={{ background: "none", border: 0, outline: 0, width: 160 }} />
      </label>
      <button className="iconbtn" aria-label="Refresh" title="Refresh" onClick={() => (clearSizeCache(), bump(), useUI.getState().say("Refreshed"))}><Icon name="refresh" /></button>
      <button className={`iconbtn ${grid ? "on" : ""}`} aria-label="Icon grid view" aria-pressed={grid} title="Icon grid view" onClick={() => setView(focus, grid ? "details" : "grid")}><Icon name="grid" /></button>
      <button className={`iconbtn ${dual ? "on" : ""}`} aria-label="Dual pane" aria-pressed={dual} onClick={toggleDual}><Icon name="split" /></button>
      {dual && <button className={`iconbtn ${sync ? "on" : ""}`} aria-label="Sync browsing" aria-pressed={sync} title="Sync browsing: both panes follow back, up and subfolders" onClick={() => useTabs.getState().setSync(!sync)}><Icon name="link" /></button>}
      {dual && <button className={`iconbtn ${compare ? "on" : ""}`} aria-label="Compare folders" aria-pressed={compare} title="Compare folders: mark items missing or different in the other pane" onClick={() => useTabs.getState().setCompare(!compare)}><Icon name="compare" /></button>}
    </div>
  );
}
export { activeTab };
