import { describe, expect, it } from "vitest";
import { initialOn, loadSaved, KEY } from "./selection";

const chrome = { id: "browser.chrome", risk: "Safe", default_on: false };
const temp = { id: "win.temp", risk: "Safe", default_on: true };
const wu = { id: "win.update", risk: "Advanced", default_on: false };

describe("cleaner selection memory", () => {
  it("uses the default when nothing was saved", () => {
    expect(initialOn(temp, loadSaved(null))).toBe(true);
    expect(initialOn(chrome, loadSaved(null))).toBe(false);
  });

  it("restores the last choice, including turning Chrome on", () => {
    const saved = loadSaved(JSON.stringify({ [chrome.id]: true, [temp.id]: false }));
    expect(initialOn(chrome, saved)).toBe(true);
    expect(initialOn(temp, saved)).toBe(false);
  });

  it("never restores Advanced as ticked", () => {
    const saved = loadSaved(JSON.stringify({ [wu.id]: true }));
    expect(initialOn(wu, saved)).toBe(false);
  });

  it("ignores broken or non-boolean saved values", () => {
    expect(loadSaved("{not json")).toEqual({});
    expect(loadSaved("[1,2]")).toEqual({});
    expect(initialOn(temp, loadSaved(JSON.stringify({ [temp.id]: "no" })))).toBe(true);
  });

  it("uses a versioned key", () => {
    expect(KEY).toBe("tidyx.cleaner.v1");
  });
});
