import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { call, errMessage } from "../../lib/ipc";
import { fmtBytes } from "../../lib/format";
import { squarify, type Tile } from "../../lib/disk/squarify";
import { useUI } from "../../lib/ui";
import type { Child, ExtStats, ScanInfo, Volume } from "../../lib/types";
import { Icon } from "../Icon";
import TopFiles from "./TopFiles";

// Fixed hue per extension group; folders neutral. Teal/emerald/amber lead, no purple-pink.
const COLORS: Record<string, string> = { video: "#00F2FE", exe: "#10B981", dll: "#0EA5A4", img: "#F59E0B", arch: "#D97706", other: "#64748B" };
const GROUP: Record<string, string> = { mp4: "video", mkv: "video", mov: "video", exe: "exe", msi: "exe", dll: "dll", sys: "dll", jpg: "img", png: "img", jpeg: "img", zip: "arch", "7z": "arch", rar: "arch", iso: "arch" };
const colorOf = (c: Child) => (c.is_dir ? "#334155" : COLORS[GROUP[c.name.split(".").pop()?.toLowerCase() ?? ""] ?? "other"]);

type T = Tile<{ value: number; c: Child }>;
interface Crumb { id: number; name: string }

export default function DiskView() {
  const say = useUI((s) => s.say);
  const [vols, setVols] = useState<Volume[]>([]);
  const [root, setRoot] = useState("");
  const [info, setInfo] = useState<ScanInfo | null>(null);
  const [busy, setBusy] = useState(false);
  const [mode, setMode] = useState<"files" | "map">("files");
  const [trail, setTrail] = useState<Crumb[]>([]);
  const [kids, setKids] = useState<Child[]>([]);
  const [ext, setExt] = useState<ExtStats>({});
  const [tip, setTip] = useState<{ x: number; y: number; t: T } | null>(null);
  const cv = useRef<HTMLCanvasElement>(null);
  const wrap = useRef<HTMLDivElement>(null);
  const tiles = useRef<T[]>([]);

  useEffect(() => {
    void call<Volume[]>("volumes").then((v) => (setVols(v), v[0] && setRoot(v[0].path)));
  }, []);

  const scan = async () => {
    setBusy(true);
    try {
      const i = await call<ScanInfo>("disk_scan", { path: root });
      setInfo(i);
      setTrail([{ id: i.root, name: root }]);
      setExt(await call<ExtStats>("disk_ext", { scan: i.id }));
    } catch (e) {
      say(errMessage(e), true);
    }
    setBusy(false);
  };

  const cur = trail[trail.length - 1];
  useEffect(() => {
    if (info && cur) void call<Child[]>("disk_children", { scan: info.id, node: cur.id, limit: 200 }).then(setKids);
  }, [info, cur]);

  const draw = useCallback(() => {
    const c = cv.current, w = wrap.current;
    if (!c || !w) return;
    const dpr = devicePixelRatio || 1, W = w.clientWidth, H = w.clientHeight;
    c.width = W * dpr; c.height = H * dpr;
    const g = c.getContext("2d")!;
    g.scale(dpr, dpr);
    g.clearRect(0, 0, W, H);
    tiles.current = squarify(kids.map((k) => ({ value: k.size, c: k })), { x: 0, y: 0, w: W, h: H });
    for (const t of tiles.current) {
      // Cushion: flat fill plus a soft top-left light so tiles read as raised.
      g.fillStyle = colorOf(t.c);
      g.fillRect(t.x + 1, t.y + 1, t.w - 2, t.h - 2);
      const gr = g.createLinearGradient(t.x, t.y, t.x + t.w, t.y + t.h);
      gr.addColorStop(0, "rgba(255,255,255,.22)");
      gr.addColorStop(1, "rgba(0,0,0,.28)");
      g.fillStyle = gr;
      g.fillRect(t.x + 1, t.y + 1, t.w - 2, t.h - 2);
      if (t.w > 70 && t.h > 34) {
        g.fillStyle = t.c.is_dir ? "#E6EDF3" : "#04121A";
        g.font = "500 12px 'Geist Variable', system-ui, sans-serif";
        g.fillText(t.c.name.slice(0, Math.floor(t.w / 7.5)), t.x + 8, t.y + 20);
        g.fillText(fmtBytes(t.c.size), t.x + 8, t.y + 36);
      }
    }
  }, [kids]);

  useEffect(() => {
    draw();
    const ro = new ResizeObserver(draw);
    if (wrap.current) ro.observe(wrap.current);
    return () => ro.disconnect();
  }, [draw]);

  const hit = (e: React.MouseEvent) => {
    const r = cv.current!.getBoundingClientRect();
    const x = e.clientX - r.left, y = e.clientY - r.top;
    return tiles.current.find((t) => x >= t.x && x < t.x + t.w && y >= t.y && y < t.y + t.h);
  };

  const exts = useMemo(() => Object.entries(ext).sort((a, b) => b[1].bytes - a[1].bytes).slice(0, 8), [ext]);
  const total = info?.size ?? 0;

  return (
    <div className="view on">
      <div className="vhead">
        <div>
          <h1>Disk usage</h1>
          <p>{info ? `${info.nodes.toLocaleString()} items scanned in ${(info.millis / 1000).toFixed(1)} s` : "Pick a drive and scan it."}</p>
        </div>
        <span className="grow" />
        <select aria-label="Drive" className="btn" value={root} onChange={(e) => setRoot(e.target.value)}>
          {vols.map((v) => <option key={v.path} value={v.path}>{v.name} ({v.path})</option>)}
        </select>
        <button className="btn pri" disabled={busy || !root} onClick={scan}>{busy ? "Scanning…" : info ? "Rescan" : "Scan"}</button>
      </div>
      {info && (
        <div className="kpi">
          <div><b>{fmtBytes(info.size)}</b><span>Used</span></div>
          <div><b>{info.nodes.toLocaleString()}</b><span>Items</span></div>
          <div><b>{info.errors}</b><span>Unreadable</span></div>
        </div>
      )}
      {info && (
        <div className="seg" role="tablist" aria-label="Disk view" style={{ alignSelf: "flex-start", marginBottom: 16 }}>
          <button role="tab" aria-selected={mode === "files"} className={mode === "files" ? "on" : ""} onClick={() => setMode("files")}>Largest files</button>
          <button role="tab" aria-selected={mode === "map"} className={mode === "map" ? "on" : ""} onClick={() => setMode("map")}>Treemap</button>
        </div>
      )}
      {info && mode === "files" && <TopFiles scan={info.id} />}
      {info && mode === "map" && (
        <div className="disk">
          <div className="card glass" style={{ display: "flex", flexDirection: "column", minHeight: 0 }}>
            <div className="crumbs" style={{ height: 32, marginBottom: 8, flex: "none" }}>
              {trail.map((c, i) => (
                <span key={c.id} style={{ display: "flex", alignItems: "center" }}>
                  {i > 0 && <span className="sep">/</span>}
                  <button onClick={() => setTrail(trail.slice(0, i + 1))}>{c.name}</button>
                </span>
              ))}
            </div>
            <div className="tmwrap" ref={wrap} style={{ flex: 1 }}>
              <canvas
                id="tm" ref={cv} role="img" aria-label="Treemap of the largest items in this folder"
                onMouseMove={(e) => { const t = hit(e); setTip(t ? { x: e.nativeEvent.offsetX + 12, y: e.nativeEvent.offsetY + 12, t } : null); }}
                onMouseLeave={() => setTip(null)}
                onClick={(e) => { const t = hit(e); if (t?.c.is_dir) setTrail([...trail, { id: t.c.id, name: t.c.name }]); }}
              />
              {tip && (
                <div className="tmtip" style={{ display: "block", left: tip.x, top: tip.y }}>
                  {tip.t.c.name}<br />{fmtBytes(tip.t.c.size)} · {total ? ((tip.t.c.size / total) * 100).toFixed(1) : 0}%
                </div>
              )}
            </div>
          </div>
          <div className="card glass" style={{ overflow: "auto" }}>
            <div className="label">By file type</div>
            {exts.map(([k, v]) => (
              <div className="ext" key={k}>
                <i style={{ background: COLORS[GROUP[k] ?? "other"] }} />
                <span className="mono">.{k}</span>
                <span className="mono">{fmtBytes(v.bytes)}</span>
              </div>
            ))}
            <p className="hint" style={{ marginTop: 16 }}>
              <Icon name="info" size={14} style={{ verticalAlign: -2 }} /> Without administrator rights the scan walks folders in parallel. It is slower than the NTFS table reader but needs no elevation.
            </p>
          </div>
        </div>
      )}
    </div>
  );
}
