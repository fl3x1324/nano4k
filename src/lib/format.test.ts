import { describe, expect, it } from "vitest";
import {
  approxDims,
  basename,
  formatBytes,
  formatCost,
  formatDuration,
  parseRatio,
  relativeTime,
} from "./format";

describe("format", () => {
  it("formats cost", () => {
    expect(formatCost(null)).toBe("—");
    expect(formatCost(0.24)).toBe("$0.24");
    expect(formatCost(0.0336)).toBe("$0.034");
    expect(formatCost(1.5)).toBe("$1.50");
  });

  it("formats bytes", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(20 * 1024 * 1024)).toBe("20 MB");
  });

  it("formats duration", () => {
    expect(formatDuration(4_400)).toBe("4s");
    expect(formatDuration(75_000)).toBe("1m 15s");
  });

  it("parses ratios", () => {
    expect(parseRatio("16:9")).toBeCloseTo(16 / 9);
    expect(parseRatio("auto")).toBeNull();
    expect(parseRatio("0:1")).toBeNull();
  });

  it("approximates output dims at constant area", () => {
    expect(approxDims("4K", "1:1")).toEqual([4096, 4096]);
    const [w, h] = approxDims("4K", "16:9")!;
    expect(w).toBeGreaterThan(5000);
    expect(h).toBeLessThan(3200);
    expect(w % 16).toBe(0);
    expect(approxDims("16K", "1:1")).toBeNull();
    expect(approxDims("512", "1:1")).toEqual([512, 512]);
    expect(approxDims("8K", "1:1")).toEqual([8192, 8192]);
  });

  it("relative time and basename", () => {
    const now = Date.parse("2026-12-18T12:00:00Z");
    expect(relativeTime("2026-12-18T11:59:30Z", now)).toBe("just now");
    expect(relativeTime("2026-12-18T11:00:00Z", now)).toBe("1h ago");
    expect(relativeTime("garbage", now)).toBe("");
    expect(basename("/a/b/c.png")).toBe("c.png");
    expect(basename("C:\\x\\y.jpg")).toBe("y.jpg");
  });
});
