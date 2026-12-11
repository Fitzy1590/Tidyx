import { describe, expect, it } from "vitest";
import { withoutFile } from "./top";
import type { TopReport } from "../types";

const rep: TopReport = {
  totals: [{ category: "movies", bytes: 30, count: 2 }, { category: "games", bytes: 5, count: 1 }],
  files: [
    { id: 1, name: "a.mkv", path: "D:\\a.mkv", size: 20, alloc: 20, category: "movies", protected: false },
    { id: 2, name: "b.mkv", path: "D:\\b.mkv", size: 10, alloc: 10, category: "movies", protected: false },
    { id: 3, name: "g.pak", path: "D:\\g.pak", size: 5, alloc: 5, category: "games", protected: false },
  ],
};

describe("withoutFile", () => {
  it("removes the file and lowers its category total", () => {
    const r = withoutFile(rep, rep.files[0]);
    expect(r.files.map((f) => f.id)).toEqual([2, 3]);
    expect(r.totals[0]).toEqual({ category: "movies", bytes: 10, count: 1 });
  });
  it("drops a category once its last file is gone", () => {
    expect(withoutFile(rep, rep.files[2]).totals.map((t) => t.category)).toEqual(["movies"]);
  });
});
