import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { DayStat } from "../../lib/types";
import { StreakPanel } from "./StreakPanel";

const week: DayStat[] = ["2026-11-30", "2026-12-01", "2026-12-02", "2026-12-03", "2026-12-04", "2026-12-05", "2026-12-06"].map(
  (date, i) => ({
    date,
    minutes: i < 4 ? 40 : 0,
    capacityMinutes: 180,
    mode: "full",
    metMinimum: i < 4,
    isToday: i === 4,
    isFuture: i > 4,
  }),
);

describe("StreakPanel", () => {
  it("shows the streak, earned badges and the next badge", () => {
    render(
      <StreakPanel
        streak={{ current: 4, best: 9, todayCounted: false, graceUsedThisWeek: false, earnedBadges: [3, 7], nextBadge: 7 }}
        week={week}
        minimum={25}
      />,
    );
    expect(screen.getByText("4")).toBeTruthy();
    expect(screen.getByText("3 to the 7-day badge")).toBeTruthy();
    expect(screen.getByText("25 minutes today keeps it going.")).toBeTruthy();
    expect(screen.getByTitle("Earned: 3-day streak")).toBeTruthy();
    expect(screen.getByTitle("14-day streak")).toBeTruthy();
  });

  it("never uses guilt language when today already counts", () => {
    const { container } = render(
      <StreakPanel
        streak={{ current: 1, best: 1, todayCounted: true, graceUsedThisWeek: false, earnedBadges: [], nextBadge: 3 }}
        week={week}
        minimum={25}
      />,
    );
    expect(container.textContent).toContain("Today counts.");
    expect(container.textContent?.toLowerCase()).not.toMatch(/fail|broke|lost/);
  });
});
