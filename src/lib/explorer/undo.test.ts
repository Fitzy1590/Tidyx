import { beforeEach, expect, it } from "vitest";
import { clearUndo, pushUndo, undoDepth, undoLast } from "./undo";

beforeEach(clearUndo);

it("undoes newest first", async () => {
  const order: string[] = [];
  pushUndo({ label: "a", run: async () => void order.push("a") });
  pushUndo({ label: "b", run: async () => void order.push("b") });
  expect(await undoLast()).toBe("Undid: b");
  expect(await undoLast()).toBe("Undid: a");
  expect(order).toEqual(["b", "a"]);
  expect(await undoLast()).toBe("Nothing to undo");
});

it("drops a failed undo and keeps the rest", async () => {
  pushUndo({ label: "ok", run: async () => {} });
  pushUndo({ label: "bad", run: async () => { throw new Error("occupied"); } });
  await expect(undoLast()).rejects.toThrow("occupied");
  expect(undoDepth()).toBe(1);
});

it("caps the stack at 50", () => {
  for (let i = 0; i < 60; i++) pushUndo({ label: String(i), run: async () => {} });
  expect(undoDepth()).toBe(50);
});
