import { Suspense, lazy, useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { activeTab, paneTab, useTabs } from "../../lib/explorer/tabStore";
import { call, errMessage, inTauri } from "../../lib/ipc";
import { fmtBytes, fmtDate, joinPath } from "../../lib/format";
import { isRemote } from "../../lib/explorer/fsApi";
import { useUI } from "../../lib/ui";
import { useSettings } from "../../lib/settings";
import type { Entry } from "../../lib/types";
import { Icon, extOf, isAudio, isCode, isImage, isText, isVideo } from "../Icon";

const PdfView = lazy(() => import("./PdfView"));

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");

/** Minimal Markdown: headings, paragraphs, inline code. Escapes first so file text cannot inject HTML. */
export function mdToHtml(src: string): string {
  return src
    .split(/\n{2,}/)
    .map((b) => {
      const t = esc(b.trim());
      const h = /^(#{1,3}) (.*)$/s.exec(t);
      const inline = (x: string) => x.replace(/`([^`]+)`/g, "<code>$1</code>");
      return h ? `<h${Math.min(h[1].length, 2)}>${inline(h[2])}</h${Math.min(h[1].length, 2)}>` : `<p>${inline(t)}</p>`;
    })
    .join("");
}

export function QuickLook() {
  const popup = useUI((s) => s.quicklook);
  const docked = useSettings((s) => s.dockPreview);
  const open = popup || docked;
  const set = useUI((s) => s.setQuicklook);
  const tab = useTabs((s) => paneTab(s, s.focus));
  const [entry, setEntry] = useState<Entry | null>(null);
  const [text, setText] = useState<string | null>(null);
  const [src, setSrc] = useState<string | null>(null);
  const [kids, setKids] = useState<Entry[] | null>(null);
  const [err, setErr] = useState("");
  const name = tab.selection[tab.selection.length - 1];
  const path = name ? joinPath(tab.path, name) : "";

  useEffect(() => {
    if (!open || !name) return;
    setText(null); setSrc(null); setErr(""); setEntry(null); setKids(null);
    if (isRemote(tab.path)) return setErr("Preview for device files is not available yet");
    let alive = true;
    (async () => {
      try {
        const l = await call<Entry[]>("list_dir", { path: tab.path });
        const e = l.find((x) => x.name === name) ?? null;
        if (!alive) return;
        setEntry(e);
        if (e?.is_dir) { const k = await call<Entry[]>("list_dir", { path }); if (alive) setKids(k); }
        if (!e || e.is_dir) return;
        if (isImage(name) || isVideo(name) || isAudio(name) || extOf(name) === "pdf") {
          await call("preview_allow", { path });
          if (alive) setSrc(inTauri ? convertFileSrc(path) : extOf(name) === "pdf" ? "/mock-sample.pdf" : "");
        } else if (isText(name)) {
          const t = await call<string>("preview_text", { path, max_bytes: 262144 });
          if (alive) setText(t);
        }
      } catch (e) {
        if (alive) setErr(errMessage(e));
      }
    })();
    return () => { alive = false; };
  }, [open, name, tab.path, path]);

  useEffect(() => {
    if (!open) return;
    const k = (e: KeyboardEvent) => e.key === "Escape" && set(false);
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  }, [open, set]);

  useEffect(() => {
    document.body.classList.toggle("dock-preview", docked && !popup && !!name);
    return () => document.body.classList.remove("dock-preview");
  }, [docked, popup, name]);

  if (!open || !name) return null;
  const ext = extOf(name);
  return (
    <div className={popup ? "scrim on" : "dockpv"} onMouseDown={(e) => popup && e.target === e.currentTarget && set(false)}>
      <div className="ql glass" role="dialog" aria-modal="true" aria-label={`Preview ${name}`}>
        <div className="qlh">
          <span className="nm mono">{name}</span>
          <button className="iconbtn" aria-label="Close preview" onClick={() => set(false)}><Icon name="x" /></button>
        </div>
        <div className="qlb">
          {err ? <p className="muted">{err}</p>
            : src && isImage(name) ? <img src={src} alt={name} style={{ maxWidth: "100%", maxHeight: "100%", objectFit: "contain" }} />
            : src && isVideo(name) ? <video src={src} controls style={{ maxWidth: "100%", maxHeight: "100%" }} />
            : src && isAudio(name) ? <audio src={src} controls />
            : src && ext === "pdf" ? <Suspense fallback={<p className="muted">Loading preview</p>}><PdfView src={src} /></Suspense>
            : text != null && ext === "md" ? <div className="md" dangerouslySetInnerHTML={{ __html: mdToHtml(text) }} />
            : text != null ? <pre aria-label={isCode(name) ? "Source" : "Text"}>{text}</pre>
            : entry?.is_dir ? (
              <div className="mono" style={{ width: "100%", overflow: "auto", maxHeight: "100%" }}>
                <p className="muted">{kids ? `${kids.length} item${kids.length === 1 ? "" : "s"}` : "Folder"}</p>
                {kids?.slice(0, 40).map((k) => <div key={k.name}>{k.is_dir ? "▸ " : "  "}{k.name}</div>)}
                {kids && kids.length > 40 && <p className="faint">and {kids.length - 40} more</p>}
              </div>
            )
            : <p className="muted">No preview for this file type</p>}
        </div>
        <div className="qlf">
          {entry && <><span>{fmtBytes(entry.size)}</span><span>{fmtDate(entry.modified)}</span></>}
          <span className="grow" style={{ flex: 1 }} />
          <span className="faint">Space or Esc to close</span>
        </div>
      </div>
    </div>
  );
}
export { activeTab };
