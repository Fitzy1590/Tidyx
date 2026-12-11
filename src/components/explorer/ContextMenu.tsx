import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Icon, type IconName } from "../Icon";

export type MenuItem =
  | { sep: true }
  | { label: string; icon?: IconName; kb?: string; danger?: boolean; disabled?: boolean; run: () => void | Promise<unknown> };

export function ContextMenu({ x, y, items, onClose }: { x: number; y: number; items: MenuItem[]; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ x, y });

  useLayoutEffect(() => {
    const r = ref.current?.getBoundingClientRect();
    if (r) setPos({ x: Math.min(x, innerWidth - r.width - 8), y: Math.min(y, innerHeight - r.height - 8) });
  }, [x, y]);

  useEffect(() => {
    const close = (e: Event) => {
      if (e instanceof KeyboardEvent && e.key !== "Escape") return;
      if (e instanceof MouseEvent && ref.current?.contains(e.target as Node)) return;
      onClose();
    };
    addEventListener("mousedown", close);
    addEventListener("keydown", close);
    addEventListener("blur", onClose);
    return () => {
      removeEventListener("mousedown", close);
      removeEventListener("keydown", close);
      removeEventListener("blur", onClose);
    };
  }, [onClose]);

  // Portal: a backdrop-filter ancestor would otherwise become the containing block for position:fixed.
  return createPortal(
    <div className="ctx glass" ref={ref} style={{ display: "block", left: pos.x, top: pos.y, width: "max-content" }} role="menu">
      {items.map((it, i) =>
        "sep" in it ? (
          <hr key={i} />
        ) : (
          <button
            key={i}
            role="menuitem"
            disabled={it.disabled}
            style={it.danger ? { color: "var(--red)" } : undefined}
            onClick={() => {
              onClose();
              void it.run();
            }}
          >
            {it.icon && <Icon name={it.icon} />}
            {it.label}
            {it.kb && <span className="kb">{it.kb}</span>}
          </button>
        ),
      )}
    </div>,
    document.body,
  );
}
