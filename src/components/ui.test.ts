import { describe, expect, it } from "vitest";
import { mdToHtml } from "./preview/QuickLook";
import { sortEntries } from "./explorer/FilePane";
import type { Entry } from "../lib/types";

const e = (name: string, size: number, is_dir = false): Entry => ({ name, size, is_dir, is_symlink: false, modified: size });

describe("mdToHtml", () => {
  it("escapes html from file text", () => {
    expect(mdToHtml("<script>alert(1)</script>")).not.toContain("<script>");
    expect(mdToHtml("# <img src=x onerror=1>")).toContain("&lt;img");
  });
  it("renders headings and inline code", () => {
    expect(mdToHtml("# Title\n\nuse `cargo test`")).toBe("<h1>Title</h1><p>use <code>cargo test</code></p>");
  });
});

describe("sortEntries", () => {
  const list = [e("b.txt", 5), e("A", 0, true), e("a.txt", 9), e("z", 0, true)];
  it("keeps folders first, name ascending", () => {
    expect(sortEntries(list, { key: "name", asc: true }).map((x) => x.name)).toEqual(["A", "z", "a.txt", "b.txt"]);
  });
  it("sorts by size descending within files", () => {
    expect(sortEntries(list, { key: "size", asc: false }).map((x) => x.name)).toEqual(["A", "z", "a.txt", "b.txt"]);
  });
});
