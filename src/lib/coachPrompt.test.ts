import { describe, expect, it } from "vitest";
import { buildCoachPrompt } from "./coachPrompt";

const now = new Date(2026, 11, 7, 20, 0);
const setup = {
  dsaSource: "Striver's A2Z sheet",
  dsaPosition: "Step 3: arrays",
  capstoneStatus: "undecided" as const,
  capstoneName: "",
  capstoneSummary: "",
  capstoneStack: "",
  completed: true,
};

describe("buildCoachPrompt", () => {
  it("states the task, the time box and the stop time", () => {
    const p = buildCoachPrompt({ title: "Java · step 3 of 12: Interfaces", description: "PaymentMethod with UPI", category: "java", minutes: 45, now, setup });
    expect(p).toContain("Task: Java · step 3 of 12: Interfaces");
    expect(p).toContain("Details: PaymentMethod with UPI");
    expect(p).toContain("Time box: 45 min");
    expect(p).toContain("It's 20:00 now; I stop at 20:45.");
    expect(p).toContain("From 20:40, no new material");
  });

  it("drops the in-app pacing note meant for the user", () => {
    const description = "Strategy + Factory. Current stage: Not started. Go at your own pace: when you complete this, say whether to continue the topic next time or move on.";
    const p = buildCoachPrompt({ title: "Java: patterns", description, category: "java", minutes: 30, now, setup });
    expect(p).toContain("Details: Strategy + Factory. Current stage: Not started.");
    expect(p).not.toContain("own pace");
    expect(p).toContain('show a full solution only when I type "solution"');
  });

  it("never names a DSA problem and carries the sheet position", () => {
    const p = buildCoachPrompt({ title: "DSA: Striver's A2Z sheet", description: "", category: "dsa", minutes: 60, now, setup });
    expect(p).toContain("Don't choose or name a problem for me");
    expect(p).toContain("I'm currently at: Step 3: arrays.");
    expect(p).not.toContain("Details:");
  });

  it("turns Claude into a timekeeper only for no-AI tasks", () => {
    const p = buildCoachPrompt({ title: "Java · step 1 of 12: Baseline", description: "One small task, no AI", category: "java", minutes: 45, now, setup });
    expect(p).toContain("WITHOUT AI help");
    expect(p).not.toContain("give hints in steps");
  });

  it("asks what was already covered when a step spans sessions", () => {
    const p = buildCoachPrompt({ title: "DSA · step 13 of 15: Dynamic programming", description: "Estimated 10 h in total; it can take several sessions.", category: "dsa", minutes: 60, now, setup });
    expect(p).toContain("what I've already covered of this step");
    const single = buildCoachPrompt({ title: "Java · step 10 of 12: BigDecimal", description: "Estimated 30 min in total; it can take several sessions.", category: "java", minutes: 45, now, setup });
    expect(single).not.toContain("already covered");
  });

  it("runs a mock interview without coaching hints", () => {
    const p = buildCoachPrompt({ title: "Mock: DSA round", description: "", category: "interview", minutes: 60, now, setup });
    expect(p).toContain("starts the round");
    expect(p).not.toContain("give hints in steps");
    expect(p).toContain('"start HH:MM"');
  });

  it("keeps a minimum time box and flags an overrun", () => {
    const p = buildCoachPrompt({ title: "LLD: Parking Lot", description: "", category: "lld", minutes: 2, overPlanned: 90, now, setup });
    expect(p).toContain("Time box: 5 min");
    expect(p).toContain("already used my planned 90 min");
  });
});
