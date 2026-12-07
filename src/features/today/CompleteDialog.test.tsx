import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Task, TodayView } from "../../lib/types";

const task: Task = {
  id: "t1",
  title: "Java: Generics",
  description: "",
  category: "java",
  estimatedMinutes: 70,
  priority: 1,
  milestoneId: null,
  learningItemId: null,
  dsaProblemId: null,
  planStepId: null,
  planDate: "2026-12-09",
  slot: "night",
  ord: 0,
  status: "todo",
  generated: true,
  evidence: "",
  manualMinutes: 0,
  sessionMinutes: 0,
  completedAt: null,
};

let active: TodayView["activeSession"] = null;
vi.mock("../../lib/api", () => ({
  api: {
    getToday: () => Promise.resolve({ activeSession: active } as TodayView),
    completeTask: vi.fn(),
  },
}));

const { CompleteDialog } = await import("./CompleteDialog");

afterEach(cleanup);

describe("CompleteDialog", () => {
  it("does not suggest manual minutes when the timer already recorded time", async () => {
    active = { id: "s1", taskId: "t1", taskTitle: "Java: Generics", state: "running", plannedMinutes: 70, elapsedSeconds: 14 * 60, startedAt: "" };
    render(<CompleteDialog task={task} onClose={() => {}} />);
    const input = await screen.findByLabelText("Minutes studied without the timer");
    await waitFor(() => expect((input as HTMLInputElement).value).toBe("0"));
    expect(screen.getByText("14 min already recorded by the focus timer.")).toBeTruthy();
  });

  it("suggests the estimate for untimed work and requires evidence", async () => {
    active = null;
    render(<CompleteDialog task={task} onClose={() => {}} />);
    const input = await screen.findByLabelText("Minutes studied without the timer");
    await waitFor(() => expect((input as HTMLInputElement).value).toBe("70"));
    const submit = screen.getByRole("button", { name: /complete task/i }) as HTMLButtonElement;
    expect(submit.disabled).toBe(true);
  });
});
