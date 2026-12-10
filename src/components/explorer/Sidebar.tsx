import { useEffect, useState } from "react";
import { useTabs, activeTab } from "../../lib/explorer/tabStore";
import { call } from "../../lib/ipc";
import { fmtBytes, joinPath } from "../../lib/format";
import { useDevices } from "../../lib/remote/deviceStore";
import { useUI } from "../../lib/ui";
import type { Entry, Volume } from "../../lib/types";
import { Icon } from "../Icon";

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
      <div className={`node ${cur === path ? "on" : ""} ${open ? "open" : ""}`} style={{ paddingLeft: depth * 16 }} onClick={() => go(path)} onDoubleClick={toggle}>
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

export function Sidebar() {
  const [vols, setVols] = useState<Volume[]>([]);
  const [home, setHome] = useState("");
  const devices = useDevices((s) => s.devices);
  const cur = useTabs((s) => activeTab(s).path);
  const go = (p: string) => useTabs.getState().navigate("L", p);
  const setView = useUI((s) => s.setView);
  useEffect(() => {
    void call<Volume[]>("volumes").then(setVols);
    void call<string>("home_dir").then(setHome);
  }, []);
  return (
    <nav className="side" aria-label="Locations">
      <h3>This PC</h3>
      <div className="tree">
        {home && (
          <div className={`node ${cur === home ? "on" : ""}`} onClick={() => go(home)}>
            <span className="chev none" />
            <Icon name="folder" className="ic-folder" size={16} />
            <span>Home</span>
          </div>
        )}
        {vols.map((v) => (
          <div key={v.path}>
            <Node path={v.path} name={`${v.name} (${v.path.replace(/[\\/]$/, "")})`} depth={0} cur={cur} go={go} />
            <div className="drivebar" title={`${fmtBytes(v.total - v.free)} of ${fmtBytes(v.total)} used`}>
              <i style={{ width: `${v.total ? ((v.total - v.free) / v.total) * 100 : 0}%` }} />
            </div>
          </div>
        ))}
        <h3 style={{ paddingLeft: 8 }}>Devices</h3>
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
      </div>
    </nav>
  );
}
