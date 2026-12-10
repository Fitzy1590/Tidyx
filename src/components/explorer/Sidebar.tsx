import { useEffect, useState, type ReactNode } from "react";
import { useTabs, paneTab } from "../../lib/explorer/tabStore";
import { call } from "../../lib/ipc";
import { fmtBytes, joinPath } from "../../lib/format";
import { useDevices } from "../../lib/remote/deviceStore";
import { useUI } from "../../lib/ui";
import { usePlaces } from "../../lib/explorer/places";
import type { Entry, Place, Volume } from "../../lib/types";
import { Icon } from "../Icon";
import { ContextMenu } from "./ContextMenu";

function Node({ path, name, depth, cur, go }: { path: string; name: string; depth: number; cur: string; go: (p: string) => void }) {
  const [open, setOpen] = useState(false);
  const [kids, setKids] = useState<Entry[] | null>(null);
  const toggle = async () => {
    if (!open && !kids) {
      try {
        const l = await call<Entry[]>("list_dir", { path });
        setKids(l.filter((e) => e.is_dir && !e.is_symlink));
      } catch {
        setKids([]);
      }
    }
    setOpen(!open);
  };
  return (
    <>
      <div data-path={path} className={`node ${cur === path ? "on" : ""} ${open ? "open" : ""}`} style={{ paddingLeft: depth * 16 }} onClick={() => go(path)} onDoubleClick={toggle}>
        <button className="chev" aria-label={open ? "Collapse" : "Expand"} onClick={(e) => (e.stopPropagation(), void toggle())}>
          <Icon name="chev" size={14} />
        </button>
        <Icon name="folder" className="ic-folder" size={16} />
        <span className="mono" style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{name}</span>
      </div>
      {open && kids?.map((k) => <Node key={k.name} path={joinPath(path, k.name)} name={k.name} depth={depth + 1} cur={cur} go={go} />)}
    </>
  );
}

const leaf = (p: string) => p.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || p;

function Section({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  const shut = usePlaces((s) => s.collapsed[id]);
  const fold = usePlaces((s) => s.fold);
  return (
    <section className={`sgroup ${shut ? "shut" : ""}`}>
      <button className="shead" aria-expanded={!shut} onClick={() => fold(id)}>
        <Icon name="chev" size={12} />
        {title}
      </button>
      {!shut && children}
    </section>
  );
}

function Row({ icon, label, path, cur, go, title }: { icon: "folder" | "clock" | "bookmark"; label: string; path: string; cur: string; go: (p: string) => void; title?: string }) {
  return (
    <div data-path={path} className={`node ${cur === path ? "on" : ""}`} title={title ?? path} onClick={() => go(path)}>
      <span className="chev none" />
      <Icon name={icon} className={icon === "folder" ? "ic-folder" : undefined} size={16} />
      <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{label}</span>
    </div>
  );
}

export function Sidebar() {
  const [vols, setVols] = useState<Volume[]>([]);
  const [home, setHome] = useState("");
  const [places, setPlaces] = useState<Place[]>([]);
  const devices = useDevices((s) => s.devices);
  const { bookmarks, recents, visit, bookmark } = usePlaces();
  const cur = useTabs((s) => paneTab(s, s.focus).path);
  const go = (p: string) => useTabs.getState().navigate(useTabs.getState().focus, p);
  const setView = useUI((s) => s.setView);
  useEffect(() => {
    void call<Volume[]>("volumes").then(setVols);
    void call<string>("home_dir").then(setHome);
    void call<Place[]>("known_folders").then(setPlaces).catch(() => setPlaces([]));
  }, []);
  useEffect(() => {
    if (cur && !/^[a-z]+:\/\//i.test(cur)) visit(cur);
  }, [cur, visit]);
  const [menu, setMenu] = useState<{ x: number; y: number; path: string } | null>(null);
  const onMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    const path = (e.target as HTMLElement).closest<HTMLElement>("[data-path]")?.dataset.path;
    setMenu(path ? { x: e.clientX, y: e.clientY, path } : null);
  };
  const recent = recents.filter((p) => p !== cur).slice(0, 6);
  return (
    <nav className="side" aria-label="Locations" onContextMenu={onMenu}>
      <div className="tree">
        {recent.length > 0 && (
          <Section id="recents" title="Recents">
            {recent.map((p) => <Row key={p} icon="clock" label={leaf(p)} path={p} cur={cur} go={go} />)}
          </Section>
        )}
        <Section id="bookmarks" title="Bookmarks">
          {bookmarks.map((p) => <Row key={p} icon="folder" label={leaf(p)} path={p} cur={cur} go={go} />)}
          {!bookmarks.length && <p className="muted shint">Right-click a folder and choose Pin to bookmarks.</p>}
        </Section>
        <Section id="storage" title="Storage">
          {vols.map((v) => (
            <div key={v.path}>
              <Node path={v.path} name={`${v.name || "Local disk"} (${v.path.replace(/[\\/]$/, "")})`} depth={0} cur={cur} go={go} />
              <div className="drivebar" title={`${fmtBytes(v.total - v.free)} of ${fmtBytes(v.total)} used`}>
                <i style={{ width: `${v.total ? ((v.total - v.free) / v.total) * 100 : 0}%` }} />
              </div>
            </div>
          ))}
        </Section>
        <Section id="places" title="Places">
          {home && <Row icon="folder" label="Home" path={home} cur={cur} go={go} />}
          {places.map((p) => <Row key={p.path} icon="folder" label={p.name} path={p.path} cur={cur} go={go} />)}
        </Section>
        <Section id="devices" title="Devices">
          {devices.filter((d) => d.connected).map((d) => (
            <div key={d.addr} className={`node ${cur.startsWith(`adb://${d.addr}`) ? "on" : ""}`} onClick={() => go(`adb://${d.addr}/sdcard`)}>
              <span className="chev none" />
              <Icon name="phone" size={16} />
              <span>{d.name}</span>
            </div>
          ))}
          {!devices.some((d) => d.connected) && (
            <button className="node" onClick={() => setView("remote")}>
              <span className="chev none" />
              <Icon name="plus" size={16} />
              <span>Connect a device</span>
            </button>
          )}
        </Section>
      </div>
      {menu && (
        <ContextMenu x={menu.x} y={menu.y} onClose={() => setMenu(null)} items={[
          { label: "Open", icon: "folder", run: () => go(menu.path) },
          { sep: true },
          bookmarks.includes(menu.path)
            ? { label: "Remove from bookmarks", icon: "bookmark", run: () => bookmark(menu.path) }
            : { label: "Pin to bookmarks", icon: "bookmark", run: () => bookmark(menu.path) },
        ]} />
      )}
    </nav>
  );
}
