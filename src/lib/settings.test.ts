import { beforeEach, expect, it, vi } from "vitest";

beforeEach(() => {
  localStorage.clear();
  vi.resetModules();
});

it("defaults to double click", async () => {
  const { useSettings } = await import("./settings");
  expect(useSettings.getState().singleClick).toBe(false);
});

it("persists the single-click choice", async () => {
  const a = await import("./settings");
  a.useSettings.getState().set({ singleClick: true });
  vi.resetModules();
  const b = await import("./settings");
  expect(b.useSettings.getState().singleClick).toBe(true);
});

it("ignores corrupt stored data", async () => {
  localStorage.setItem("tidyx.settings.v1", "{not json");
  const { useSettings } = await import("./settings");
  expect(useSettings.getState().singleClick).toBe(false);
});

it("checks for updates on launch by default", async () => {
  const { useSettings } = await import("./settings");
  expect(useSettings.getState().autoUpdate).toBe(true);
});

it("persists the update-on-launch choice", async () => {
  const a = await import("./settings");
  a.useSettings.getState().set({ autoUpdate: false });
  vi.resetModules();
  const b = await import("./settings");
  expect(b.useSettings.getState().autoUpdate).toBe(false);
});

it("clamps UI scale to 80-150", async () => {
  const { useSettings } = await import("./settings");
  useSettings.getState().set({ uiScale: 300 });
  expect(useSettings.getState().uiScale).toBe(150);
  useSettings.getState().set({ uiScale: 10 });
  expect(useSettings.getState().uiScale).toBe(80);
});

it("theme defaults to glass and persists", async () => {
  const a = await import("./ui");
  expect(a.useUI.getState().theme).toBe("glass");
  a.useUI.getState().setTheme("linear");
  vi.resetModules();
  const b = await import("./ui");
  expect(b.useUI.getState().theme).toBe("linear");
  localStorage.setItem("tidyx.theme.v1", "bogus");
  vi.resetModules();
  expect((await import("./ui")).useUI.getState().theme).toBe("glass");
});
