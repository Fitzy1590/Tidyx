import { useEffect, useRef, useState } from "react";
import { useTabs, paneTab } from "../../lib/explorer/tabStore";
import { listPath } from "../../lib/explorer/fsApi";
import { normalizePath } from "../../lib/format";
import { errMessage } from "../../lib/ipc";
import { useUI } from "../../lib/ui";

export function crumbs(p: string): { label: string; path: string }[] {
  const m = /^(adb:\/\/[^/]+)(\/.*)?$/.exec(p);
  if (m) {
    const parts = (m[2] ?? "").split("/").filter(Boolean);
    return [{ label: m[1].slice(6), path: `${m[1]}/` }, ...parts.map((x, i) => ({ label: x, path: `${m[1]}/${parts.slice(0, i + 1).join("/")}` }))];
  }
  const sep = p.includes("\\") ? "\\" : "/";
  const parts = p.split(/[\\/]/).filter(Boolean);
  return parts.map((x, i) => ({ label: x, path: (sep === "/" ? "/" : "") + parts.slice(0, i + 1).join(sep) + (i === 0 && /^[A-Za-z]:$/.test(x) ? "\\" : "") }));
}

/** Breadcrumbs that turn into a text box on click, so the path can be copied or typed. */
export function AddressBar() {
  const focus = useTabs((s) => s.focus);
  const path = useTabs((s) => paneTab(s, s.focus).path);
  const navigate = useTabs((s) => s.navigate);
  const edit = useUI((s) => s.addrEdit);
  const [editing, setEditing] = useState(false);
  const [val, setVal] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const seen = useRef(edit);

  const start = () => {
    setVal(path);
    setEditing(true);
  };
  useEffect(() => {
    if (edit !== seen.current) {
      seen.current = edit;
      start();
    }
    // start() only reads path; re-running on path would reopen the box after every navigation
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [edit]);
  useEffect(() => {
    if (editing) input.current?.select();
  }, [editing]);

  const go = async () => {
    const p = normalizePath(val);
    if (!p || p === path) return setEditing(false);
    try {
      await listPath(p); // validate before leaving the current folder
      navigate(focus, p);
      setEditing(false);
    } catch (e) {
      useUI.getState().say(errMessage(e), true);
      input.current?.focus();
    }
  };

  if (editing)
    return (
      <div className="crumbs addr edit glass">
        <input
          ref={input}
          value={val}
          spellCheck={false}
          aria-label="Folder path"
          onChange={(e) => setVal(e.target.value)}
          onBlur={() => setEditing(false)}
          onKeyDown={(e) => {
            if (e.key === "Enter") void go();
            else if (e.key === "Escape") setEditing(false);
          }}
        />
      </div>
    );
  return (
    <div className="crumbs addr glass" aria-label="Path" onClick={(e) => e.target === e.currentTarget && start()}>
      {crumbs(path).map((c, i) => (
        <span key={c.path} style={{ display: "flex", alignItems: "center" }}>
          {i > 0 && <span className="sep">/</span>}
          <button onClick={(e) => (e.stopPropagation(), navigate(focus, c.path))}>{c.label}</button>
        </span>
      ))}
      <span className="fill" onClick={start} title="Click to edit or copy the path" />
    </div>
  );
}
