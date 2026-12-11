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
