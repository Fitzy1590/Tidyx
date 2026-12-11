import { describe, expect, it } from "vitest";
import { squarify } from "./squarify";

const items = [6, 6, 4, 3, 2, 2, 1].map((value, i) => ({ id: i, value }));
const R = { x: 0, y: 0, w: 600, h: 400 };

describe("squarify", () => {
  const tiles = squarify(items, R);
  it("keeps every tile inside the rectangle", () => {
    for (const t of tiles) {
      expect(t.x).toBeGreaterThanOrEqual(-1e-6);
      expect(t.y).toBeGreaterThanOrEqual(-1e-6);
      expect(t.x + t.w).toBeLessThanOrEqual(R.w + 1e-6);
      expect(t.y + t.h).toBeLessThanOrEqual(R.h + 1e-6);
    }
  });
  it("area is proportional to value and fills the rectangle", () => {
    const total = items.reduce((s, i) => s + i.value, 0);
    for (const t of tiles) expect((t.w * t.h) / (R.w * R.h)).toBeCloseTo(t.value / total, 6);
    expect(tiles.reduce((s, t) => s + t.w * t.h, 0)).toBeCloseTo(R.w * R.h, 4);
  });
  it("tiles do not overlap", () => {
    for (let i = 0; i < tiles.length; i++)
      for (let j = i + 1; j < tiles.length; j++) {
        const a = tiles[i], b = tiles[j];
        const ox = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x);
        const oy = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y);
        expect(ox > 1e-6 && oy > 1e-6).toBe(false);
      }
  });
  it("drops zero values and handles empty input", () => {
    expect(squarify([{ value: 0 }, { value: -3 }], R)).toEqual([]);
    expect(squarify([], R)).toEqual([]);
    expect(squarify([{ value: 5 }], R)[0]).toMatchObject({ x: 0, y: 0, w: 600, h: 400 });
  });
  it("keeps tiles reasonably square", () => {
    const worstRatio = Math.max(...tiles.map((t) => Math.max(t.w / t.h, t.h / t.w)));
    expect(worstRatio).toBeLessThan(3);
  });
});
