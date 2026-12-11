import { describe, expect, it } from "vitest";
import { calmTitle, firstMove, stepNotes } from "./calm";

const java =
  "Finish by Fri 18 Dec. PaymentMethod with UPI (Unified Payments Interface) and card implementations, passed into CheckoutService through its constructor. Estimated 1 h 45 min in total; it can take several sessions. When you complete the task, say whether the step is done or continues.";

describe("calm cards", () => {
  it("drops the step position from the title", () => {
    expect(calmTitle("Java · step 3 of 12: Interfaces, abstract classes, polymorphism and composition")).toBe("Interfaces, abstract classes, polymorphism and composition");
    expect(calmTitle("Job applications")).toBe("Job applications");
  });

  it("shows the step's first action, never the total hours", () => {
    expect(firstMove({ planStepId: "s1", description: java })).toBe(
      "PaymentMethod with UPI (Unified Payments Interface) and card implementations, passed into CheckoutService through its constructor.",
    );
    expect(stepNotes(java)).not.toMatch(/Estimated|Finish by|When you complete/);
  });

  it("has no first move without plan notes", () => {
    expect(firstMove({ planStepId: "s1", description: "Estimated 12 h in total; it can take several sessions. You started this step earlier. When you complete the task, say whether the step is done or continues." })).toBeNull();
    expect(firstMove({ planStepId: null, description: "Applied to three roles." })).toBeNull();
  });
});
