import { beforeEach, describe, expect, it } from "vitest";
import { activeTab, loadTabs, resetTabs, saveTabs, useTabs } from "./tabStore";

const s = () => useTabs.getState();

beforeEach(() => {
  localStorage.clear();
  resetTabs();
  s().navigate("L", "C:\\Users");
});

describe("tab store", () => {
  it("navigates with back and forward history", () => {
    s().navigate("L", "C:\\Users\\fitz");
    s().navigate("L", "C:\\Users\\fitz\\Downloads");
    s().goBack("L");
    expect(activeTab(s()).path).toBe("C:\\Users\\fitz");
    s().goForward("L");
    expect(activeTab(s()).path).toBe("C:\\Users\\fitz\\Downloads");
    s().goBack("L");
    s().navigate("L", "C:\\dev");
    expect(activeTab(s()).fwd).toEqual([]);
  });

  it("keeps independent state per tab", () => {
    s().newTab("D:\\");
    s().navigate("L", "D:\\Media");
    s().activate(1);
    expect(activeTab(s()).path).toBe("C:\\Users");
    expect(s().tabs).toHaveLength(2);
  });

  it("closes tabs but never the last one", () => {
    s().newTab("D:\\");
    s().closeTab(s().active);
    expect(s().tabs).toHaveLength(1);
    s().closeTab(s().active);
    expect(s().tabs).toHaveLength(1);
  });

  it("goes up and stops at the drive root", () => {
    s().goUp("L");
    expect(activeTab(s()).path).toBe("C:\\");
    s().goUp("L");
    expect(activeTab(s()).path).toBe("C:\\");
  });

  it("dual pane starts at the active folder and navigates independently", () => {
    s().toggleDual();
    expect(s().right.path).toBe("C:\\Users");
    s().navigate("R", "D:\\");
    expect(s().right.path).toBe("D:\\");
    expect(activeTab(s()).path).toBe("C:\\Users");
  });

  it("toggles sort direction on the same key", () => {
    s().setSort("L", "size");
    expect(activeTab(s()).sort).toEqual({ key: "size", asc: true });
    s().setSort("L", "size");
    expect(activeTab(s()).sort.asc).toBe(false);
  });

  it("persists and restores tabs without selection", () => {
    s().newTab("D:\\Media");
    s().setSelection("L", ["a.txt"]);
    saveTabs();
    resetTabs();
    expect(loadTabs()).toBe(true);
    expect(s().tabs.map((t) => t.path)).toEqual(["C:\\Users", "D:\\Media"]);
    expect(activeTab(s()).selection).toEqual([]);
  });

  it("ignores corrupt storage", () => {
    localStorage.setItem("tidyx.tabs.v1", "{not json");
    expect(loadTabs()).toBe(false);
  });
});

describe("per-folder view and sort", () => {
  it("restores sort and view when returning to a folder", () => {
    s().navigate("L", "C:\\Pics");
    s().setSort("L", "size");
    s().setView("L", "grid");
    s().navigate("L", "C:\\Docs");
    expect(activeTab(s()).sort.key).toBe("name");
    expect(activeTab(s()).view).toBe("details");
    s().goBack("L");
    expect(activeTab(s()).sort.key).toBe("size");
    expect(activeTab(s()).view).toBe("grid");
  });
});

describe("synced dual pane", () => {
  it("moves both panes on subfolder open, up, back", () => {
    s().navigate("L", "C:\\A");
    s().toggleDual();
    s().navigate("R", "D:\\B");
    s().setSync(true);
    s().navigate("L", "C:\\A\\x");
    expect(s().right.path).toBe("D:\\B\\x");
    s().goUp("L");
    expect(activeTab(s()).path).toBe("C:\\A");
    expect(s().right.path).toBe("D:\\B");
    s().goBack("L");
    expect(s().right.path).toBe("D:\\B\\x");
  });
});
