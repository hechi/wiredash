import { describe, expect, it } from "vitest";
import { buildPolyline, clock, timeAgo, timeLeft, timestamp } from "./format";

describe("timeAgo", () => {
  const now = Date.parse("2025-06-14T12:00:00Z");
  it("formats seconds, minutes, hours and days", () => {
    expect(timeAgo("2025-06-14T11:59:48Z", now)).toBe("12s ago");
    expect(timeAgo("2025-06-14T11:46:00Z", now)).toBe("14m ago");
    expect(timeAgo("2025-06-14T09:00:00Z", now)).toBe("3h ago");
    expect(timeAgo("2025-06-11T12:00:00Z", now)).toBe("3d ago");
  });
  it("treats empty and zero dates as never", () => {
    expect(timeAgo(null, now)).toBe("never");
    expect(timeAgo("0001-01-01T00:00:00Z", now)).toBe("never");
    expect(timeAgo("garbage", now)).toBe("never");
  });
  it("accepts unix seconds", () => {
    expect(timeAgo(now / 1000 - 90, now)).toBe("1m ago");
  });
});

describe("timestamp", () => {
  it("formats UTC", () => {
    expect(timestamp(1_700_000_000)).toBe("2023-11-14 22:13:20");
    expect(clock(1_700_000_000)).toBe("22:13:20");
  });
});

describe("buildPolyline", () => {
  it("returns nothing for an empty series", () => {
    expect(buildPolyline([], 100, 50)).toBe("");
  });
  it("scales points into the box", () => {
    const now = 1_000_000;
    const points = buildPolyline(
      [
        { ts: now - 24 * 3600, online: 0 },
        { ts: now, online: 4 },
      ],
      100,
      50,
      now,
    );
    expect(points).toBe("0.0,42.0 100.0,8.0");
  });
});

describe("timeLeft", () => {
  const now = 1_000_000 * 1000;
  it("counts down days, hours and minutes", () => {
    expect(timeLeft(1_000_000 + 6 * 86400 + 100, now)).toBe("6d left");
    expect(timeLeft(1_000_000 + 5 * 3600, now)).toBe("5h left");
    expect(timeLeft(1_000_000 + 120, now)).toBe("2m left");
  });
  it("reports expired and empty", () => {
    expect(timeLeft(1_000_000, now)).toBe("expired");
    expect(timeLeft(null, now)).toBe("");
  });
});
