import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Confirm, Dialog } from "./Dialog";

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Dialog closing state", () => {
  it("plays the exit then calls onClose once, however it is closed", () => {
    const onClose = vi.fn();
    render(
      <Dialog title="T" onClose={onClose}>
        body
      </Dialog>,
    );
    fireEvent.keyDown(document, { key: "Escape" });
    fireEvent.click(document.querySelector(".overlay")!);
    expect(onClose).not.toHaveBeenCalled();
    expect(screen.getByRole("dialog").className).toContain("is-closing");
    act(() => void vi.advanceTimersByTime(120));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("Cancel in Confirm goes through the exit", () => {
    const onClose = vi.fn();
    render(
      <Confirm
        title="Sure?"
        body="x"
        confirmLabel="Do it"
        onConfirm={() => {}}
        onClose={onClose}
      />,
    );
    fireEvent.click(screen.getByText("Cancel"));
    expect(onClose).not.toHaveBeenCalled();
    act(() => void vi.advanceTimersByTime(120));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("closes immediately under reduced motion", () => {
    vi.stubGlobal("matchMedia", () => ({ matches: true }));
    const onClose = vi.fn();
    render(<Dialog title="T" onClose={onClose} />);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
    vi.unstubAllGlobals();
  });
});
