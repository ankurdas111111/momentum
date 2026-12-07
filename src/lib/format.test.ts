import { describe, expect, it } from "vitest";
import { addDays, clock, minutes, plural, relativeDay } from "./format";

describe("format", () => {
  it("formats minutes for humans", () => {
    expect(minutes(25)).toBe("25 min");
    expect(minutes(60)).toBe("1 h");
    expect(minutes(180)).toBe("3 h");
    expect(minutes(95)).toBe("1 h 35 min");
  });

  it("formats a timer clock", () => {
    expect(clock(0)).toBe("00:00");
    expect(clock(65)).toBe("01:05");
    expect(clock(3725)).toBe("1:02:05");
  });

  it("does date math on local calendar days without UTC drift", () => {
    expect(addDays("2026-12-31", 1)).toBe("2027-01-01");
    expect(addDays("2026-03-01", -1)).toBe("2026-02-28");
  });

  it("describes days relative to today", () => {
    expect(relativeDay("2026-12-05", "2026-12-05")).toBe("today");
    expect(relativeDay("2026-12-06", "2026-12-05")).toBe("tomorrow");
    expect(relativeDay("2026-12-02", "2026-12-05")).toBe("3 days ago");
  });

  it("pluralises", () => {
    expect(plural(1, "task")).toBe("1 task");
    expect(plural(2, "task")).toBe("2 tasks");
  });
});
