import { describe, expect, it } from "vitest";
import { filterSort, likelyIds, nextSort, selectedBytes } from "./programs";
import type { Leftover, Program } from "../types";

const P = (name: string, publisher: string, size: number, date: string | null): Program => ({ id: name, name, publisher, version: "", install_location: null, install_date: date, size, uninstall_string: "u", quiet_uninstall_string: null });
const list = [P("steam", "Valve", 2, "2023-08-30"), P("Adobe CC", "Adobe", 9, "2024-02-11"), P("7-Zip", "Igor Pavlov", 0, null)];

describe("filterSort", () => {
  it("sorts by name ignoring case", () => expect(filterSort(list, "", "name").map((p) => p.name)).toEqual(["7-Zip", "Adobe CC", "steam"]));
  it("sorts by size, largest first", () => expect(filterSort(list, "", "size").map((p) => p.name)).toEqual(["Adobe CC", "steam", "7-Zip"]));
  it("sorts by date, newest first, undated last", () => expect(filterSort(list, "", "date").map((p) => p.name)).toEqual(["Adobe CC", "steam", "7-Zip"]));
  it("sorts by publisher", () => expect(filterSort(list, "", "publisher").map((p) => p.name)).toEqual(["Adobe CC", "7-Zip", "steam"]));
  it("reverses the natural order", () => {
    expect(filterSort(list, "", "name", true).map((p) => p.name)).toEqual(["steam", "Adobe CC", "7-Zip"]);
    expect(filterSort(list, "", "size", true).map((p) => p.name)).toEqual(["7-Zip", "steam", "Adobe CC"]);
  });
  it("searches name and publisher", () => {
    expect(filterSort(list, "valve", "name").map((p) => p.name)).toEqual(["steam"]);
    expect(filterSort(list, " ZIP ", "name").map((p) => p.name)).toEqual(["7-Zip"]);
  });
});

describe("nextSort", () => {
  it("clicking the active column flips it", () => expect(nextSort({ sort: "name", rev: false }, "name")).toEqual({ sort: "name", rev: true }));
  it("flips back on a second click", () => expect(nextSort({ sort: "name", rev: true }, "name")).toEqual({ sort: "name", rev: false }));
  it("a new column starts in its natural order", () => expect(nextSort({ sort: "name", rev: true }, "size")).toEqual({ sort: "size", rev: false }));
});

describe("leftover selection", () => {
  const L = (id: string, size: number, confidence: Leftover["confidence"]): Leftover => ({ id, kind: "file", path: id, size, confidence });
  const items = [L("a", 10, "likely"), L("b", 5, "check"), L("c", 1, "likely")];
  it("ticks only likely items", () => expect([...likelyIds(items)]).toEqual(["a", "c"]));
  it("sums the ticked bytes", () => expect(selectedBytes(items, new Set(["a", "b"]))).toBe(15));
});
