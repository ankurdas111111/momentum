import { describe, expect, it } from "vitest";
import type { TodayView } from "../../lib/types";
import { winTier } from "./WonDay";

const day = (mode: TodayView["mode"], highDay: boolean) => ({ mode, highDay }) as TodayView;

describe("winTier", () => {
  it("Light and Minimum days are small wins, Steady the full win, Bonus the extra", () => {
    expect(winTier(day("reduced", false))).toBe("low");
    expect(winTier(day("minimum", false))).toBe("low");
    expect(winTier(day("full", false))).toBe("normal");
    expect(winTier(day("full", true))).toBe("high");
  });
});
