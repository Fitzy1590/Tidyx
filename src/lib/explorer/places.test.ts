import { describe, expect, it } from "vitest";
import { pushRecent, toggleBookmark } from "./places";

describe("places", () => {
  it("moves a revisited folder to the front without duplicating", () => {
    expect(pushRecent(["a", "b", "c"], "b")).toEqual(["b", "a", "c"]);
  });
  it("caps recents", () => {
    expect(pushRecent(["a", "b"], "c", 2)).toEqual(["c", "a"]);
  });
  it("toggles a bookmark on and off", () => {
    expect(toggleBookmark(["a"], "b")).toEqual(["a", "b"]);
    expect(toggleBookmark(["a", "b"], "a")).toEqual(["b"]);
  });
});
