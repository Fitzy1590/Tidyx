import { describe, expect, it } from "vitest";
import { fmtBytes, fmtDate, joinPath, leafName, normalizePath, parentPath } from "./format";

describe("format", () => {
  it("uses binary units with one decimal", () => {
    expect(fmtBytes(0)).toBe("0 B");
    expect(fmtBytes(1023)).toBe("1023 B");
    expect(fmtBytes(1024)).toBe("1.0 KiB");
    expect(fmtBytes(1536)).toBe("1.5 KiB");
    expect(fmtBytes(5 * 1024 ** 3)).toBe("5.0 GiB");
  });
  it("formats dates in UTC", () => {
    expect(fmtDate(0)).toBe("1970-01-01 00:00");
    expect(fmtDate(null)).toBe("");
  });
  it("joins and splits windows and posix paths", () => {
    expect(joinPath("C:\\", "a")).toBe("C:\\a");
    expect(joinPath("C:\\Users", "a")).toBe("C:\\Users\\a");
    expect(joinPath("/sdcard", "a")).toBe("/sdcard/a");
    expect(parentPath("C:\\Users\\fitz")).toBe("C:\\Users");
    expect(parentPath("C:\\Users")).toBe("C:\\");
    expect(parentPath("C:\\")).toBeNull();
    expect(parentPath("/sdcard/DCIM")).toBe("/sdcard");
    expect(parentPath("/sdcard")).toBe("/");
    expect(parentPath("/")).toBeNull();
    expect(parentPath("adb://1.2.3.4:5555/sdcard/DCIM")).toBe("adb://1.2.3.4:5555/sdcard");
    expect(parentPath("adb://1.2.3.4:5555/sdcard")).toBe("adb://1.2.3.4:5555/");
    expect(parentPath("adb://1.2.3.4:5555/")).toBeNull();
    expect(leafName("C:\\Users\\fitz\\")).toBe("fitz");
    expect(leafName("C:\\")).toBe("C:\\");
  });
});

describe("normalizePath", () => {
  it("fixes drives, slashes, quotes and trailing separators", () => {
    expect(normalizePath("D:")).toBe("D:\\");
    expect(normalizePath("d:/Downloads/")).toBe("d:\\Downloads");
    expect(normalizePath('  "D:\\Games\\"  ')).toBe("D:\\Games");
    expect(normalizePath("D:\\")).toBe("D:\\");
    expect(normalizePath("/sdcard/")).toBe("/sdcard");
    expect(normalizePath("adb://1.2.3.4:5555/sdcard/")).toBe("adb://1.2.3.4:5555/sdcard/");
  });
});
