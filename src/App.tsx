import { lazy, Suspense, useEffect, useState } from "react";
import { loadTabs, saveTabs, useTabs } from "./lib/explorer/tabStore";
import { call, onEvent } from "./lib/ipc";
import { undoWithToast } from "./lib/explorer/fsApi";
import { fmtBytes, fmtRate } from "./lib/format";
import { useDevices } from "./lib/remote/deviceStore";
import { useSettings } from "./lib/settings";
import { checkForUpdate } from "./lib/updater";
import { useUI, type View } from "./lib/ui";
import type { Progress } from "./lib/types";
import { Icon, type IconName } from "./components/Icon";
import { FilePane } from "./components/explorer/FilePane";
import { Sidebar } from "./components/explorer/Sidebar";
import { TabBar } from "./components/explorer/TabBar";
import { Toolbar } from "./components/explorer/Toolbar";
import { DialogHost, PropsModal, Toast } from "./components/Overlays";
import { ExtractModal } from "./components/archive/ExtractModal";
import { ShelfBar } from "./components/explorer/ShelfBar";
import { DestModal } from "./components/archive/DestModal";
import { ConflictModal } from "./components/explorer/ConflictModal";
import { QuickLook } from "./components/preview/QuickLook";
import { SearchPalette } from "./components/search/SearchPalette";
import { SettingsModal } from "./components/Settings";
import { WindowControls } from "./components/WindowControls";

const DiskView = lazy(() => import("./components/disk/DiskView"));
const CleanerView = lazy(() => import("./components/cleaner/CleanerView"));
const RemoteView = lazy(() => import("./components/remote/RemoteView"));
const UninstallView = lazy(() => import("./components/uninstall/UninstallView"));
const ToolsView = lazy(() => import("./components/tools/ToolsView"));

const RAIL: { v: View; icon: IconName; label: string }[] = [
  { v: "explorer", icon: "folder", label: "Files" },
  { v: "remote", icon: "remote", label: "Devices" },
  { v: "disk", icon: "disk", label: "Disk usage" },
  { v: "cleaner", icon: "cleaner", label: "Cleaner" },
  { v: "programs", icon: "uninstall", label: "Programs" },
  { v: "tools", icon: "tools", label: "Tools" },
];

export function App() {
  const view = useUI((s) => s.view);
  const theme = useUI((s) => s.theme);
  const setView = useUI((s) => s.setView);
  const dual = useTabs((s) => s.dual);
  const [filter, setFilter] = useState("");
  const [xfer, setXfer] = useState<Progress | null>(null);
  const [narrow, setNarrow] = useState(() => matchMedia("(max-width: 720px)").matches);
  const transfer = useDevices((s) => s.transfer);

  useEffect(() => {
    document.body.dataset.theme = theme;
  }, [theme]);

  const uiScale = useSettings((s) => s.uiScale);
  useEffect(() => {
    document.documentElement.style.zoom = String(uiScale / 100);
  }, [uiScale]);

  useEffect(() => {
    if (useSettings.getState().autoUpdate) void checkForUpdate(false);
  }, []);

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        useUI.getState().setPalette(!useUI.getState().palette);
        return;
      }
      if ((e.ctrlKey && e.key.toLowerCase() === "l") || e.key === "F4" || (e.altKey && e.key.toLowerCase() === "d")) {
        e.preventDefault();
        useUI.getState().editAddress();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === "z" && !/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName) && !useUI.getState().dialog) {
        e.preventDefault();
        void undoWithToast();
      }
    };
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  }, []);

  useEffect(() => {
    const mq = matchMedia("(max-width: 720px)");
    const h = () => setNarrow(mq.matches);
    mq.addEventListener("change", h);
    return () => mq.removeEventListener("change", h);
  }, []);

  useEffect(() => {
    const restored = loadTabs();
    if (!restored) void call<string>("home_dir").then((h) => useTabs.getState().navigate("L", h));
    const unsub = useTabs.subscribe(saveTabs);
    let off: (() => void) | undefined;
    void onEvent<Progress>("transfer://progress", (p) => setXfer(p.bytes_done >= p.bytes_total ? null : p)).then((f) => (off = f));
    return () => {
      unsub();
      off?.();
    };
  }, []);

  const p = xfer ?? transfer;
  return (
    <div id="app" className={narrow ? "phone" : view !== "explorer" ? "noside" : ""}>
      <header className="topbar" data-tauri-drag-region>
        <div className="brand" data-tauri-drag-region><b>X</b><span className="long">TidyX</span></div>
        {view === "explorer" ? <TabBar /> : <span className="grow" style={{ flex: 1 }} data-tauri-drag-region />}
        <WindowControls />
      </header>
      {!narrow && (
        <nav className="rail" aria-label="Sections">
          {RAIL.map((r) => (
            <button key={r.v} className={`iconbtn ${view === r.v ? "on" : ""}`} aria-label={r.label} title={r.label} aria-current={view === r.v} onClick={() => setView(r.v)}>
              <Icon name={r.icon} />
            </button>
          ))}
          <span className="sp" />
          <button className="iconbtn" aria-label="Settings" title="Settings" onClick={() => useUI.getState().setSettingsOpen(true)}><Icon name="settings" /></button>
        </nav>
      )}
      {view === "explorer" && <Sidebar />}
      <main className="main">
        {view === "explorer" ? (
          <>
            <Toolbar filter={filter} setFilter={setFilter} />
            <div className={`panes ${dual ? "dual" : ""}`}>
              <FilePane pane="L" filter={filter} />
              {dual && <FilePane pane="R" filter={filter} />}
            </div>
            <ShelfBar />
          </>
        ) : (
          <Suspense fallback={<div className="view on"><p className="muted">Loading…</p></div>}>
            {view === "disk" && <DiskView />}
            {view === "cleaner" && <CleanerView />}
            {view === "remote" && <RemoteView />}
            {view === "programs" && <UninstallView />}
            {view === "tools" && <ToolsView />}
          </Suspense>
        )}
      </main>
      <footer className="status">
        <span className="grow" />
        {p && (
          <span className="xfer">
            <span className="mini"><i style={{ width: `${p.bytes_total ? (p.bytes_done / p.bytes_total) * 100 : 0}%` }} /></span>
            <span>{fmtBytes(p.bytes_done)} / {fmtBytes(p.bytes_total)} · {fmtRate(p.bytes_per_sec)}</span>
          </span>
        )}
        {narrow && (
          <span className="navphone">
            {RAIL.map((r) => (
              <button key={r.v} className={`iconbtn ${view === r.v ? "on" : ""}`} aria-label={r.label} onClick={() => setView(r.v)}><Icon name={r.icon} /></button>
            ))}
          </span>
        )}
      </footer>
      <QuickLook />
      <SearchPalette />
      <ExtractModal />
      <DestModal />
      <ConflictModal />
      <PropsModal />
      <SettingsModal />
      <DialogHost />
      <Toast />
    </div>
  );
}
