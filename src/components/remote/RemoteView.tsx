import { useState } from "react";
import { call, errMessage } from "../../lib/ipc";
import { useTabs } from "../../lib/explorer/tabStore";
import { deviceName, useDevices } from "../../lib/remote/deviceStore";
import { useUI } from "../../lib/ui";
import type { Found } from "../../lib/types";
import { Icon } from "../Icon";

export default function RemoteView() {
  const { devices, upsert } = useDevices();
  const say = useUI((s) => s.say);
  const setView = useUI((s) => s.setView);
  const [found, setFound] = useState<Found[]>([]);
  const [looking, setLooking] = useState(false);
  const [pairAddr, setPairAddr] = useState("");
  const [code, setCode] = useState("");
  const [addr, setAddr] = useState("");
  const [busy, setBusy] = useState(false);

  const connect = async (a: string, name?: string) => {
    setBusy(true);
    try {
      await call("remote_connect", { addr: a });
      upsert({ addr: a, name: name ?? a, connected: true });
      say(`Connected to ${name ?? a}`);
      useTabs.getState().newTab(`adb://${a}/sdcard`);
      setView("explorer");
    } catch (e) {
      say(errMessage(e), true);
    }
    setBusy(false);
  };
  const discover = async () => {
    setLooking(true);
    try { setFound(await call<Found[]>("remote_discover", { timeout_ms: 3000 })); } catch (e) { say(errMessage(e), true); }
    setLooking(false);
  };
  const pair = async () => {
    setBusy(true);
    try { await call("remote_pair", { pairing_addr: pairAddr, code }); say("Paired. Now connect."); setCode(""); } catch (e) { say(errMessage(e), true); }
    setBusy(false);
  };

  return (
    <div className="view on">
      <div className="vhead">
        <div><h1>Devices</h1><p>Phones and TVs over Wi-Fi debugging. Both must be on the same network.</p></div>
        <span className="grow" />
        <button className="btn" disabled={looking} onClick={discover}>{looking ? "Searching…" : "Find devices"}</button>
      </div>
      <div className="grid2">
        <div className="card glass">
          <div className="label">Nearby</div>
          {found.length === 0 && <p className="muted">{looking ? "Searching the network…" : "No devices found yet."}</p>}
          {found.map((f) => (
            <div key={f.addr} className="dev" role="button" tabIndex={0} onClick={() => { setAddr(f.addr); setPairAddr(f.addr); }}>
              <Icon name={/tv|bravia|shield/i.test(f.name) ? "tv" : "phone"} />
              <div className="meta"><div>{deviceName(f.name)}</div><div className="mono muted">{f.addr}</div></div>
              <button className="btn" disabled={busy} onClick={(e) => (e.stopPropagation(), void connect(f.addr, deviceName(f.name)))}>Connect</button>
            </div>
          ))}
          <div className="label" style={{ marginTop: 24 }}>Connected</div>
          {devices.filter((d) => d.connected).map((d) => (
            <div key={d.addr} className="dev" onClick={() => { useTabs.getState().newTab(`adb://${d.addr}/sdcard`); setView("explorer"); }}>
              <span className="dot" /><div className="meta"><div>{d.name}</div><div className="mono muted">{d.addr}</div></div>
            </div>
          ))}
        </div>
        <div className="card glass">
          <div className="label">Pair with a code</div>
          <p className="muted" style={{ marginBottom: 12 }}>On the device open Developer options, Wireless debugging, Pair device with pairing code.</p>
          <div className="field"><label className="label" htmlFor="pa">Pairing address</label><input id="pa" value={pairAddr} onChange={(e) => setPairAddr(e.target.value)} placeholder="192.168.1.42:37115" /></div>
          <div className="field"><label className="label" htmlFor="pc">Six-digit code</label><input id="pc" inputMode="numeric" maxLength={6} value={code} onChange={(e) => setCode(e.target.value.replace(/\D/g, ""))} placeholder="482916" /></div>
          <button className="btn pri" disabled={busy || !pairAddr || code.length !== 6} onClick={pair}>Pair</button>
          <div className="label" style={{ marginTop: 32 }}>Connect by address</div>
          <div className="field"><input aria-label="Device address" value={addr} onChange={(e) => setAddr(e.target.value)} placeholder="192.168.1.57:5555" /></div>
          <button className="btn" disabled={busy || !addr} onClick={() => void connect(addr)}>Connect</button>
          <p className="hint" style={{ marginTop: 16 }}>Drag files between a device tab and a local tab to copy them. Transfers show in the status bar.</p>
        </div>
      </div>
    </div>
  );
}
