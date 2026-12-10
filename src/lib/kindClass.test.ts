import { describe, expect, it } from "vitest";
import { kindClass } from "../components/Icon";

describe("kindClass", () => {
  it("groups by type", () => {
    expect(kindClass("x", true)).toBe("k-dir");
    expect(kindClass("a.ZIP", false)).toBe("k-arc");
    expect(kindClass("a.tar.gz", false)).toBe("k-arc");
    expect(kindClass("setup.exe", false)).toBe("k-exe");
    expect(kindClass("film.torrent", false)).toBe("k-tor");
    expect(kindClass("a.mkv", false)).toBe("k-vid");
    expect(kindClass("noext", false)).toBe("");
  });
});
