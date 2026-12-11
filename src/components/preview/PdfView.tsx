import { useEffect, useRef, useState } from "react";
import * as pdfjs from "pdfjs-dist";
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;
const MAX_PAGES = 30;

/** Renders the first pages of a PDF to canvases at the width of the preview pane. */
export default function PdfView({ src }: { src: string }) {
  const host = useRef<HTMLDivElement>(null);
  const [state, setState] = useState<{ pages: number; total: number; err: string }>({ pages: 0, total: 0, err: "" });

  useEffect(() => {
    let alive = true;
    const el = host.current;
    if (!el) return;
    el.replaceChildren();
    const task = pdfjs.getDocument({ url: src });
    (async () => {
      try {
        const doc = await task.promise;
        const n = Math.min(doc.numPages, MAX_PAGES);
        setState({ pages: 0, total: doc.numPages, err: "" });
        const width = el.clientWidth || 800;
        for (let i = 1; i <= n && alive; i++) {
          const page = await doc.getPage(i);
          const base = page.getViewport({ scale: 1 });
          const dpr = window.devicePixelRatio || 1;
          const vp = page.getViewport({ scale: (width / base.width) * dpr });
          const c = document.createElement("canvas");
          c.width = Math.floor(vp.width);
          c.height = Math.floor(vp.height);
          c.style.width = "100%";
          c.setAttribute("aria-label", `Page ${i}`);
          el.appendChild(c);
          await page.render({ canvas: c, viewport: vp }).promise;
          if (alive) setState((s) => ({ ...s, pages: i }));
        }
      } catch (e) {
        if (alive) setState((s) => ({ ...s, err: e instanceof Error ? e.message : "Could not read this PDF" }));
      }
    })();
    return () => { alive = false; void task.destroy(); };
  }, [src]);

  return (
    <div className="pdf">
      {state.err ? <p className="muted">{state.err}</p> : <div ref={host} className="pdfpages" />}
      {!state.err && state.total > MAX_PAGES && <p className="muted pdfnote">Showing the first {MAX_PAGES} of {state.total} pages</p>}
    </div>
  );
}
