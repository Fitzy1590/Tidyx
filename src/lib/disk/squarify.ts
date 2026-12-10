export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}
export type Tile<T> = T & Rect;

const sum = (a: number[]) => a.reduce((s, v) => s + v, 0);

function worst(row: number[], side: number): number {
  const s = sum(row);
  return Math.max((side * side * Math.max(...row)) / (s * s), (s * s) / (side * side * Math.min(...row)));
}

/** Squarified treemap (Bruls et al.). Tile area is proportional to `value`. Non-positive values are dropped. */
export function squarify<T extends { value: number }>(items: T[], rect: Rect): Tile<T>[] {
  const list = items.filter((i) => i.value > 0).sort((a, b) => b.value - a.value);
  const total = sum(list.map((i) => i.value));
  if (!list.length || rect.w <= 0 || rect.h <= 0) return [];
  const k = (rect.w * rect.h) / total;
  const out: Tile<T>[] = [];
  let { x, y, w, h } = rect;
  let row: T[] = [];

  const flush = () => {
    if (!row.length) return;
    const areas = row.map((r) => r.value * k);
    const s = sum(areas);
    if (w >= h) {
      const colW = s / h;
      let cy = y;
      row.forEach((r, i) => {
        const th = areas[i] / colW;
        out.push({ ...r, x, y: cy, w: colW, h: th });
        cy += th;
      });
      x += colW;
      w -= colW;
    } else {
      const rowH = s / w;
      let cx = x;
      row.forEach((r, i) => {
        const tw = areas[i] / rowH;
        out.push({ ...r, x: cx, y, w: tw, h: rowH });
        cx += tw;
      });
      y += rowH;
      h -= rowH;
    }
    row = [];
  };

  for (const it of list) {
    const side = Math.min(w, h);
    const cur = row.map((r) => r.value * k);
    if (!row.length || worst([...cur, it.value * k], side) <= worst(cur, side)) row.push(it);
    else {
      flush();
      row.push(it);
    }
  }
  flush();
  return out;
}
