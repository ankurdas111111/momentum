import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ActiveSession, Task } from "../../lib/types";
import { TimeUpPanel } from "./TimeUpPanel";

afterEach(cleanup);

const session = {
  id: "s1",
  taskId: "t1",
  taskTitle: "DSA · step 1 of 18: Basics refresh in C++",
  state: "running",
  plannedMinutes: 25,
  elapsedSeconds: 25 * 60 + 9,
  startedAt: "2026-12-08T10:00:00Z",
} as ActiveSession;
const task = { id: "t1", category: "dsa" } as Task;

describe("TimeUpPanel", () => {
  it("waits for a choice: Escape does nothing, each option reports itself", () => {
    const onChoose = vi.fn();
    render(<TimeUpPanel session={session} task={task} elapsed={25 * 60 + 9} busy={false} onChoose={onChoose} />);
    expect(screen.getByRole("alertdialog")).toBeTruthy();
    expect(screen.getByText("25:09")).toBeTruthy();

    fireEvent.keyDown(document, { key: "Escape" });
    expect(onChoose).not.toHaveBeenCalled();
    expect(screen.getByRole("alertdialog")).toBeTruthy();

    fireEvent.click(screen.getByText("Keep going, 10 min"));
    fireEvent.click(screen.getByText("Take a break"));
    fireEvent.click(screen.getByText("Complete"));
    expect(onChoose.mock.calls.map((c) => c[0])).toEqual(["more10", "break", "complete"]);
  });

  it("offers the next step at time's up only for plan-step tasks", () => {
    const onChoose = vi.fn();
    render(<TimeUpPanel session={session} task={{ ...task, planStepId: "p1" }} elapsed={1600} busy={false} onChoose={onChoose} />);
    fireEvent.click(screen.getByText("Finish and start the next step"));
    expect(onChoose).toHaveBeenCalledWith("next");
    cleanup();
    render(<TimeUpPanel session={session} task={task} elapsed={1600} busy={false} onChoose={() => {}} />);
    expect(screen.queryByText("Finish and start the next step")).toBeNull();
  });

  it("step time reached: asks to carry on with the next step in the same block", () => {
    const onChoose = vi.fn();
    render(
      <TimeUpPanel
        session={session}
        task={{ ...task, planStepId: "p1" }}
        elapsed={10 * 60}
        busy={false}
        onChoose={onChoose}
        step={{ minutes: 60, logged: 60, nextTitle: "Streams" }}
      />,
    );
    expect(screen.getByText(/Step time reached/)).toBeTruthy();
    expect(screen.getByText(/Streams gets the 15 min left in this block/)).toBeTruthy();
    expect(screen.queryByText("Take a break")).toBeNull();
    fireEvent.click(screen.getByText("Yes: finish and start the next step"));
    fireEvent.click(screen.getByText("Stay on this step for the whole block"));
    expect(onChoose.mock.calls.map((c) => c[0])).toEqual(["next", "rest"]);
  });

  it("offers no Complete when the timed task is gone", () => {
    render(<TimeUpPanel session={session} task={undefined} elapsed={1600} busy={false} onChoose={() => {}} />);
    expect(screen.queryByText("Complete")).toBeNull();
    expect(screen.getByText("Stop for now")).toBeTruthy();
  });
});
