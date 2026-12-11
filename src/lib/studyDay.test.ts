import { afterEach, describe, expect, it } from "vitest";
import { setDayEnd, studyToday } from "./format";

afterEach(() => setDayEnd("05:00"));

describe("studyToday", () => {
  it("keeps a late night on the day it started, until the day-end time", () => {
    setDayEnd("05:00");
    expect(studyToday(new Date(2026, 11, 9, 1, 30))).toBe("2026-12-08");
    expect(studyToday(new Date(2026, 11, 9, 4, 59))).toBe("2026-12-08");
    expect(studyToday(new Date(2026, 11, 9, 5, 0))).toBe("2026-12-09");
  });

  it("follows the setting and ignores bad values", () => {
    setDayEnd("00:00");
    expect(studyToday(new Date(2026, 11, 9, 0, 10))).toBe("2026-12-09");
    setDayEnd("nonsense");
    expect(studyToday(new Date(2026, 11, 9, 0, 10))).toBe("2026-12-09");
  });
});
