import { useSettings } from "../lib/settings";
import { useUI, type Theme } from "../lib/ui";
import { checkForUpdate } from "../lib/updater";

const THEMES: { id: Theme; label: string }[] = [
  { id: "glass", label: "Glass" },
  { id: "mica", label: "Mica" },
  { id: "neu", label: "Soft" },
  { id: "obsidian", label: "Obsidian Glass" },
  { id: "nordic", label: "Nordic Slate" },
  { id: "linear", label: "Linear Dark" },
];

function Switch({ on, label, hint, onChange }: { on: boolean; label: string; hint?: string; onChange: (v: boolean) => void }) {
  return (
    <div className={`toggle ${on ? "on" : ""}`} role="switch" aria-checked={on} tabIndex={0} onClick={() => onChange(!on)} onKeyDown={(e) => (e.key === " " || e.key === "Enter") && (e.preventDefault(), onChange(!on))}>
      <span className="sw" />
      <span>
        {label}
        {hint && <span className="hint" style={{ display: "block" }}>{hint}</span>}
      </span>
    </div>
  );
}

export function SettingsModal() {
  const open = useUI((s) => s.settingsOpen);
  const close = () => useUI.getState().setSettingsOpen(false);
  const theme = useUI((s) => s.theme);
  const setTheme = useUI((s) => s.setTheme);
  const { singleClick, autoUpdate, uiScale, dockPreview, set } = useSettings();
  if (!open) return null;
  return (
    <div className="scrim on" onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div className="modal glass" role="dialog" aria-modal="true" aria-label="Settings" onKeyDown={(e) => e.key === "Escape" && close()}>
        <h2>Settings</h2>
        <div className="label" style={{ marginTop: 16 }}>Files</div>
        <Switch on={singleClick} label="Open items with a single click" hint="Ctrl-click or Shift-click still selects without opening." onChange={(v) => set({ singleClick: v })} />
        <Switch on={dockPreview} label="Dock the preview on the right" hint="Shows a preview of the selected item beside the list. Space still opens the pop-up." onChange={(v) => set({ dockPreview: v })} />
        <div className="label" style={{ marginTop: 16 }}>Updates</div>
        <Switch on={autoUpdate} label="Check for updates when TidyX starts" hint="Asks before installing. Downloads come from the GitHub releases page." onChange={(v) => set({ autoUpdate: v })} />
        <div className="actions" style={{ justifyContent: "flex-start" }}><button className="btn" onClick={() => checkForUpdate(true)}>Check now</button></div>
        <div className="label" style={{ marginTop: 16 }}>Appearance</div>
        <div className="field">
          <label className="label" htmlFor="uis">Interface scale: {uiScale}%</label>
          <input id="uis" type="range" min={80} max={150} step={10} value={uiScale} onChange={(e) => set({ uiScale: Number(e.target.value) })} style={{ width: "100%", minHeight: 44 }} />
        </div>
        <div className="seg" role="radiogroup" aria-label="Theme" style={{ width: "fit-content", flexWrap: "wrap", maxWidth: "100%" }}>
          {THEMES.map((t) => (
            <button key={t.id} role="radio" aria-checked={theme === t.id} className={theme === t.id ? "on" : ""} onClick={() => setTheme(t.id)}>{t.label}</button>
          ))}
        </div>
        <div className="actions"><button className="btn pri" autoFocus onClick={close}>Done</button></div>
      </div>
    </div>
  );
}
