import { describe, expect, it } from "vitest";
import type { TodayView } from "../../lib/types";
import { winTier } from "./WonDay";

const day = (mode: TodayView["mode"], highDay: boolean) => ({ mode, highDay }) as TodayView;

describe("winTier", () => {
  it("Low and Minimum days are small wins, High days big ones", () => {
    expect(winTier(day("reduced", false))).toBe("low");
    expect(winTier(day("minimum", false))).toBe("low");
    expect(winTier(day("full", false))).toBe("normal");
    expect(winTier(day("full", true))).toBe("high");
  });
});
