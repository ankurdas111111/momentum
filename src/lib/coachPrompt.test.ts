import { describe, expect, it } from "vitest";
import { buildCoachPrompt, type CoachInput } from "./coachPrompt";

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
const profile = { currentRole: "Product Support Engineer", experienceYears: 2, target: "Backend SDE-1", backendStack: "Java + Spring Boot", dsaLanguage: "C++" };
const javaStep =
  "Finish by Fri 18 Dec. PaymentMethod with UPI and card implementations, passed into CheckoutService through its constructor. Estimated 1 h 45 min in total; it can take several sessions. When you complete the task, say whether the step is done or continues.";
const base: CoachInput = { title: "Java · step 3 of 12: Interfaces and composition", description: javaStep, category: "java", minutes: 60, now, setup, planStep: true, profile };

describe("buildCoachPrompt (session brief)", () => {
  it("says who I am and the step's goal, without the app's own notes", () => {
    const p = buildCoachPrompt(base);
    expect(p).toContain("I'm a Product Support Engineer, 2 years; Java + Spring Boot; DSA in C++, preparing for Backend SDE-1 interviews.");
    expect(p).toContain("Today: Java · Interfaces and composition");
    expect(p).toContain("Goal for this step: PaymentMethod with UPI and card implementations, passed into CheckoutService through its constructor.");
    expect(p).not.toMatch(/Finish by|Estimated|step 3 of 12|When you complete/);
  });

  it("starts teaching at once instead of asking about my level, and has no clock rituals", () => {
    const p = buildCoachPrompt(base);
    expect(p).toContain("Start right away: your first reply gives me the first small exercise");
    expect(p).toContain("Don't ask about my level");
    expect(p).not.toMatch(/HH:MM|start \d|checkpoint/);
    expect(p).toContain('When I type "wrap up" (around minute 52)');
    expect(p).toContain("what interviewers usually ask");
  });

  it("carries on from the last session's note", () => {
    const p = buildCoachPrompt({ ...base, progress: { earlierSessions: 1, loggedMinutes: 40, lastEvidence: "Wrote PaymentMethod and UpiPayment; card left.", lastOn: "2026-12-09" } });
    expect(p).toContain('Where I am: session 2 on this step, 40 min so far. Last time (2026-12-09) I noted: "Wrote PaymentMethod and UpiPayment; card left." Continue from there');
    expect(p).toContain("picking up from my last note");
    expect(buildCoachPrompt(base)).toContain("Where I am: first session on this step.");
  });

  it("uses my readiness rating and today's energy", () => {
    const p = buildCoachPrompt({ ...base, readiness: { label: "Core Java", score: 3 }, energy: "light" });
    expect(p).toContain("rating for Core Java: 3/5 (with hints)");
    expect(p).toContain("Energy: tired after work. Keep it light");
    expect(buildCoachPrompt({ ...base, energy: "bonus" })).toContain("bonus round");
  });

  it("treats DSA revision steps as revision of problems I've solved", () => {
    const p = buildCoachPrompt({ ...base, title: "DSA · step 3 of 17: Revise two pointers and sliding window", category: "dsa", description: "Finish by Fri 18 Dec. 3Sum, container with most water, trapping rain water." });
    expect(p).toContain("This is revision: I've solved these problems before.");
    expect(p).not.toContain("Don't choose or name a problem");
  });

  it("keeps the sheet guidance for DSA without an uploaded plan", () => {
    const p = buildCoachPrompt({ title: "DSA: Striver's A2Z sheet", description: "", category: "dsa", minutes: 60, now, setup });
    expect(p).toContain("Don't choose or name a problem for me");
    expect(p).toContain("I'm currently at: Step 3: arrays.");
    expect(p).toContain("I'm preparing for SDE-1 backend (Java) interviews.");
  });

  it("is only a reviewer for no-AI tasks and an interviewer for mock rounds", () => {
    const noAi = buildCoachPrompt({ ...base, title: "Java · step 1 of 12: Baseline", description: "One small task, no AI" });
    expect(noAi).toContain("WITHOUT AI help");
    expect(noAi).not.toContain("hint in two steps");
    const mock = buildCoachPrompt({ ...base, title: "Mock DSA interview", description: "", category: "interview", planStep: false });
    expect(mock).toContain("Act as the interviewer");
    expect(mock).toContain('When I type "done"');
  });

  it("keeps a minimum time box and flags an overrun", () => {
    const p = buildCoachPrompt({ ...base, minutes: 2, overPlanned: 90 });
    expect(p).toContain("Time: 5 min. I've already used my planned 90 min");
  });
});
