import { expect, it } from "vitest";
import { reclaim, type CleanItem } from "./reclaim";

const mk = (id: string, bytes: number, selected: boolean, risk: CleanItem["risk"] = "Safe", blocked = false): CleanItem => ({ id, bytes, selected, risk, blocked });

it("sums only ticked, unblocked items and flags Advanced", () => {
  const r = reclaim([mk("a", 100, true), mk("b", 50, false), mk("c", 10, true, "Advanced"), mk("d", 999, true, "Safe", true)]);
  expect(r).toEqual({ bytes: 110, count: 2, includesAdvanced: true });
  expect(reclaim([])).toEqual({ bytes: 0, count: 0, includesAdvanced: false });
});
