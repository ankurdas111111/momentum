import type { StudySetup, TaskCategory } from "./types";

export interface CoachInput {
  title: string;
  description: string;
  category: TaskCategory | null;
  /** Minutes left in the time box (already clamped by the caller). */
  minutes: number;
  /** Set when the planned time has already run out and this is a wrap-up. */
  overPlanned?: number;
  now: Date;
  setup?: StudySetup | null;
}

const TRACK: Record<TaskCategory, string> = {
  java: "Java",
  dsa: "DSA",
  lld: "Low-level design (machine coding)",
  spring: "Spring Boot",
  backend: "Backend fundamentals",
  capstone: "Capstone project",
  interview: "Interview practice",
  review: "Revision",
  other: "Study",
};

function guidance(c: TaskCategory | null, setup?: StudySetup | null): string[] {
  switch (c) {
    case "dsa": {
      const where = setup?.dsaPosition ? ` I'm currently at: ${setup.dsaPosition}.` : "";
      return [
        `I'm working through ${setup?.dsaSource || "Striver's A2Z sheet"}.${where} Don't choose or name a problem for me; I'll paste the one I pick.`,
        "For each problem: make me state the pattern, a brute force and its complexity, then the optimal approach, a dry run on a small input, then code.",
      ];
    }
    case "java":
      return ["Use small, realistic payment-style examples (wallets, transfers, fees). I learn by writing code, so give me short exercises, not long explanations."];
    case "lld":
      return ["Use my routine: clarify requirements, entities, responsibilities, interfaces, code, tests. Push me to start writing code within the first third of the time."];
    case "spring":
      return ["Assume Spring Boot 3 and Java 17+. Have me reproduce behaviour in a small project (and break it on purpose) rather than only read about it."];
    case "backend":
      return ["Use PostgreSQL for SQL examples and ask me to predict a result before I run anything. Keep system design at SDE-1 depth: trade-offs, not memorised architectures."];
    case "capstone": {
      if (setup && setup.capstoneStatus !== "undecided" && setup.capstoneName) {
        const stack = setup.capstoneStack ? ` Stack: ${setup.capstoneStack}.` : "";
        return [`My project: ${setup.capstoneName}. ${setup.capstoneSummary}${stack} Help me ship this piece; keep it small enough to finish and test in the time box.`];
      }
      return ["Help me ship one small, testable piece of my portfolio project in the time box."];
    }
    case "interview":
      return ["Act as the interviewer for a mock round. Don't help me during the round. At the end, score me (problem solving, code, communication) and list the top 3 things to fix."];
    case "review":
      return ["This is revision: quiz me first, then reteach only what I get wrong."];
    default:
      return [];
  }
}

/** Total minutes of a plan step, read from the planner's "Estimated 7 h 30 min in total" note (0 if absent). */
function stepMinutes(description: string): number {
  const est = /Estimated ((?:\d+\s*h)?\s*(?:\d+\s*min)?) in total/i.exec(description)?.[1];
  if (!est) return 0;
  const h = /(\d+)\s*h/.exec(est)?.[1];
  const min = /(\d+)\s*min/.exec(est)?.[1];
  return Number(h ?? 0) * 60 + Number(min ?? 0);
}

const hhmm =(d: Date) => d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false });

/** A generic coaching prompt for Claude chat that keeps one study session inside its time box. */
export function buildCoachPrompt(i: CoachInput): string {
  const m = Math.max(5, Math.round(i.minutes));
  const end = new Date(i.now.getTime() + m * 60_000);
  const wrap = new Date(end.getTime() - (m <= 15 ? 3 : 5) * 60_000);
  const noAi = /\bno ai\b/i.test(`${i.title} ${i.description}`);
  const track = i.category ? TRACK[i.category] : "Study";

  const lines = [
    "You are my study coach for one session. I'm preparing for SDE-1 backend (Java) interviews and I train in fixed time boxes.",
    "",
    "Session",
    `- Task: ${i.title}`,
    `- Track: ${track}`,
  ];
  // Drop the in-app pacing instruction; it is addressed to the user, not to Claude.
  const details = i.description.replace(/\s*Go at your own pace:[^.]*\./g, "").trim();
  if (details) lines.push(`- Details: ${details}`);
  lines.push(`- Time box: ${m} min. It's ${hhmm(i.now)} now; I stop at ${hhmm(end)}.`);
  if (i.overPlanned) lines.push(`- I've already used my planned ${i.overPlanned} min, so treat this as a short wrap-up.`);

  const g = guidance(i.category, i.setup);
  if (g.length) lines.push("", ...g);

  const timing = [
    `You can't see a clock, so go by the times I type. If I write "start HH:MM", shift every checkpoint and the stop time by the same amount. When I write "time HH:MM", say in one line whether I'm on track and what to drop if I'm behind.`,
    "If I drift to anything outside this task, note it under \"Later\" in one line and bring me back to the current checkpoint.",
  ];
  const close = `From ${hhmm(wrap)}, no new material: ask me 3 recall questions, then give a 2-line summary I can paste as evidence, and say whether this step is finished or what to continue next session.`;

  lines.push("", "How to run the session");
  let rules: string[];
  if (noAi) {
    rules = [
      "This session is meant to be done WITHOUT AI help. Don't explain the topic, give hints or write code, even if I ask; remind me of this rule instead.",
      `Your first reply: if the task needs exercises, state them (problem statements only, no hints), then a plan of 3-5 checkpoints with clock times that ends by ${hhmm(end)}. Then wait while I work.`,
      ...timing,
      "When I paste my result at the end, review it like an interviewer and list the mistakes without fixing them. Then give a 2-line summary I can paste as evidence.",
    ];
  } else if (i.category === "interview") {
    rules = [
      `Your first reply starts the round: one problem or question and nothing else. The round ends at ${hhmm(wrap)}.`,
      "During the round, behave like a real interviewer: answer clarifying questions briefly, ask me to explain my approach and complexity, and give no hints unless I'm stuck for a long time and ask.",
      ...timing,
      `At ${hhmm(wrap)} or when I say "done", stop the round and give feedback: a 1-4 score for problem solving, code and communication, the 3 most important fixes, and a 2-line summary I can paste as evidence.`,
    ];
  } else {
    const multi = stepMinutes(i.description) > m;
    rules = [
      multi
        ? "This step spans several sessions. Your first reply asks me at most 2 short questions, and one of them must be what I've already covered of this step. Nothing else; wait for my answers, then plan only what's left."
        : "Your first reply asks me at most 2 short questions to find my level on this task, and nothing else. Wait for my answers.",
      `After I answer, give a plan of 3-5 checkpoints with clock times ending by ${hhmm(end)}. If the task doesn't fit, say what you cut and keep it for the next session. Then start checkpoint 1.`,
      'Make me do the work: ask me to try first, give hints in steps (a nudge, then a stronger hint) and show a full solution only when I type "solution".',
      "Keep each reply short: one idea, example or exercise, ending with exactly one thing for me to do. No long lessons or summaries mid-session.",
      "When I share code or an answer, review it like an interviewer: correctness, edge cases, complexity, naming. Point out the problems; don't rewrite it unless I ask.",
      ...timing,
      close,
    ];
  }
  lines.push(...rules.map((r, n) => `${n + 1}. ${r}`));
  return lines.join("\n");
}

/** Copies text inside the click handler; falls back to execCommand where the Clipboard API is refused. */
export async function copyText(text: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
    return;
  } catch {
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.setAttribute("readonly", "");
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    const ok = document.execCommand("copy");
    ta.remove();
    if (!ok) throw new Error("The clipboard is not available.");
  }
}
