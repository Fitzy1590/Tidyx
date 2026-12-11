import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { inTauri } from "../lib/ipc";
import { Icon } from "./Icon";

/** Minimize / maximize / close for the frameless window. Renders nothing outside Tauri. */
export function WindowControls() {
  const [max, setMax] = useState(false);
  useEffect(() => {
    if (!inTauri) return;
    const w = getCurrentWindow();
    const sync = () => void w.isMaximized().then(setMax);
    sync();
    const off = w.onResized(sync);
    return () => void off.then((f) => f());
  }, []);
  if (!inTauri) return null;
  const w = getCurrentWindow();
  return (
    <div className="wc">
      <button aria-label="Minimize" onClick={() => void w.minimize()}><Icon name="min" size={16} /></button>
      <button aria-label={max ? "Restore" : "Maximize"} onClick={() => void w.toggleMaximize()}><Icon name={max ? "copy" : "max"} size={14} /></button>
      <button aria-label="Close" className="close" onClick={() => void w.close()}><Icon name="x" size={16} /></button>
    </div>
  );
}
