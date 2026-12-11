import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { TodayView } from "../../lib/types";
import { cheerFor, Victory } from "./WonDay";

vi.mock("../../lib/confetti", () => ({ confetti: vi.fn() }));
afterEach(cleanup);

const view = { date: "2026-12-08", completedMinutes: 205, streak: { current: 6 } } as TodayView;

describe("Victory", () => {
  it("celebrates the tier and closes on the button, Escape or a click outside", () => {
    const onClose = vi.fn();
    render(<Victory view={view} tier="high" overtime={25} onClose={onClose} />);
    expect(screen.getByRole("dialog", { name: "Bonus done. Nicely played." })).toBeTruthy();
    expect(screen.getByText(cheerFor("high", view.date))).toBeTruthy();
    expect(screen.getByText(/\+25 bonus XP/)).toBeTruthy();
    fireEvent.click(screen.getByText("Great day"));
    fireEvent.keyDown(document, { key: "Escape" });
    fireEvent.click(document.querySelector(".victory-backdrop")!);
    expect(onClose).toHaveBeenCalledTimes(3);
  });

  it("the cheer stays the same all day", () => {
    expect(cheerFor("low", "2026-12-08")).toBe(cheerFor("low", "2026-12-08"));
  });
});
