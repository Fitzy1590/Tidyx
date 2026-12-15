import { describe, expect, it } from "vitest";
import { Virtualizer } from "@tanstack/virtual-core";
import { sortEntries } from "./FilePane";
import type { Entry } from "../../lib/types";

const N = 100_000;
const make = (): Entry[] =>
  Array.from({ length: N }, (_, i) => ({ name: `file-${(i * 7919) % N}.txt`, size: i, is_dir: i % 50 === 0, is_symlink: false, modified: i }));

describe("100k-entry folder", () => {
  it("sorts every key without throwing and keeps folders first", () => {
    const list = make();
    for (const key of ["name", "size", "modified"] as const) {
      const out = sortEntries(list, { key, asc: true });
      expect(out).toHaveLength(N);
    }
    const byName = sortEntries(list, { key: "name", asc: true });
    const firstFile = byName.findIndex((e) => !e.is_dir);
    expect(byName.slice(0, firstFile).every((e) => e.is_dir)).toBe(true);
  });

  it("virtualizer renders a small window, not 100k rows", () => {
    const v = new Virtualizer<Element, Element>({
      count: N,
      getScrollElement: () => document.createElement("div"),
      estimateSize: () => 32,
      overscan: 12,
      scrollToFn: () => {},
      observeElementRect: (_i, cb) => cb({ width: 800, height: 640 }),
      observeElementOffset: (_i, cb) => cb(0, false),
    });
    v._willUpdate();
    const items = v.getVirtualItems();
    expect(items.length).toBeGreaterThan(0);
    expect(items.length).toBeLessThan(60);
    expect(v.getTotalSize()).toBe(N * 32);
  });
});
