import { describe, expect, it, vi } from "vitest";

const call = vi.fn();
vi.mock("../ipc", () => ({ call: (...a: unknown[]) => call(...a) }));

describe("loadIcons", () => {
  it("a second overlapping call waits for the first and sees its icons", async () => {
    const { loadIcons } = await import("./icons");
    let release!: (v: (string | null)[]) => void;
    call.mockReturnValueOnce(new Promise((r) => (release = r)));
    const first = loadIcons(["a.lnk", "b.lnk"]);
    const second = loadIcons(["a.lnk", "b.lnk"]);
    release(["data:a", null]);
    const m = await second;
    await first;
    expect(call).toHaveBeenCalledTimes(1);
    expect(m.get("a.lnk")).toBe("data:a");
    await loadIcons(["b.lnk"]);
    expect(call).toHaveBeenCalledTimes(1);
  });
});
