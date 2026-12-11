import { describe, expect, it } from "vitest";
import { displayName, groupHits } from "./groups";
import type { SearchHit } from "../types";

const h = (name: string, kind: SearchHit["kind"]): SearchHit => ({ name, path: `C:\\${name}`, is_dir: kind === "folder", kind });

describe("search groups", () => {
  it("puts apps, then programs, folders, files, keeping rank inside each", () => {
    const out = groupHits([h("f1", "file"), h("d1", "folder"), h("a1", "app"), h("p1", "program"), h("a2", "app"), h("d2", "folder")]);
    expect(out.map((x) => x.name)).toEqual(["a1", "a2", "p1", "d1", "d2", "f1"]);
  });
  it("hides .lnk on apps only", () => {
    expect(displayName(h("Google Chrome.lnk", "app"))).toBe("Google Chrome");
    expect(displayName(h("notes.lnk", "program"))).toBe("notes.lnk");
  });
});
