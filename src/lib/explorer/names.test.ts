import { describe, expect, it } from "vitest";
import { uniqueName } from "./names";

describe("uniqueName", () => {
  it("keeps a free name", () => expect(uniqueName("New folder", ["a"])).toBe("New folder"));
  it("counts up, ignoring case", () => expect(uniqueName("New folder", ["new FOLDER", "New folder (2)"])).toBe("New folder (3)"));
  it("puts the counter before the extension", () => expect(uniqueName("New text document.txt", ["New text document.txt"])).toBe("New text document (2).txt"));
});
