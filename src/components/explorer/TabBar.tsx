import { useTabs } from "../../lib/explorer/tabStore";
import { leafName } from "../../lib/format";
import { Icon } from "../Icon";

const title = (p: string) => (p.startsWith("adb://") ? `Device ${leafName(p) || p.slice(6)}` : leafName(p) || p || "Home");

export function TabBar() {
  const tabs = useTabs((s) => s.tabs);
  const active = useTabs((s) => s.active);
  const { activate, closeTab, newTab } = useTabs.getState();
  return (
    <div className="tabs" role="tablist" data-tauri-drag-region>
      {tabs.map((t) => (
        <div key={t.id} role="tab" aria-selected={t.id === active} tabIndex={0} className={`tab ${t.id === active ? "on" : ""}`} onClick={() => activate(t.id)} onAuxClick={() => closeTab(t.id)} onKeyDown={(e) => e.key === "Enter" && activate(t.id)}>
          <Icon name="folder" className="ic-folder" size={16} />
          <span className="mono">{title(t.path)}</span>
          {tabs.length > 1 && (
            <button className="x" aria-label="Close tab" onClick={(e) => (e.stopPropagation(), closeTab(t.id))}>
              <Icon name="x" size={14} />
            </button>
          )}
        </div>
      ))}
      <button className="iconbtn" aria-label="New tab" onClick={() => newTab(tabs.find((t) => t.id === active)?.path ?? "")}>
        <Icon name="plus" />
      </button>
    </div>
  );
}
