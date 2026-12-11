import { calmTitle, stepNotes } from "./calm";
import type { StudySetup, TaskCategory } from "./types";

/** Who is studying, from Settings → Profile. */
export interface CoachProfile {
  currentRole: string;
  experienceYears: number;
  target: string;
  backendStack: string;
  dsaLanguage: string;
}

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
  /** The task follows a step of the user's uploaded plan. */
  planStep?: boolean;
  profile?: CoachProfile | null;
  /** Where the step stands: earlier finished sessions, minutes so far and the note saved last time. */
  progress?: { earlierSessions: number; loggedMinutes: number; lastEvidence?: string | null; lastOn?: string | null } | null;
  /** The user's own 1-5 interview-readiness rating for this area. */
  readiness?: { label: string; score: number } | null;
  /** Light = tired after work; bonus = an extra round with energy to spare. */
  energy?: "light" | "steady" | "bonus";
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

const READY = ["not yet", "shaky", "with hints", "mostly solid", "interview-ready"];

function whoAmI(p?: CoachProfile | null): string {
  if (!p || !p.currentRole) return "I'm preparing for SDE-1 backend (Java) interviews.";
  const years = p.experienceYears > 0 ? `, ${p.experienceYears} years` : "";
  const stack = p.backendStack ? `; ${p.backendStack}` : "";
  const dsa = p.dsaLanguage ? `; DSA in ${p.dsaLanguage}` : "";
  return `I'm a ${p.currentRole}${years}${stack}${dsa}, preparing for ${p.target || "SDE-1 backend"} interviews.`;
}

/**
 * A session brief for Claude chat (rebuilt 2026-12-11: the old prompt spent most of its words on clock rituals and
 * opened with questions about my level). It carries what the app already knows: who I am, the step's goal, where the
 * last session stopped, my readiness and my energy, so Claude starts teaching in its first reply.
 */
export function buildCoachPrompt(i: CoachInput): string {
  const m = Math.max(5, Math.round(i.minutes));
  const wrapAt = Math.max(3, m - (m <= 15 ? 3 : 8));
  const noAi = /\bno ai\b/i.test(`${i.title} ${i.description}`);
  const track = i.category ? TRACK[i.category] : "Study";
  const notes = i.planStep ? stepNotes(i.description) : i.description.replace(/\s*Go at your own pace:[^.]*\./g, "").trim();
  const revisionDsa = i.category === "dsa" && i.planStep && /re-?solve|revis/i.test(`${i.title} ${notes}`);

  const lines = [whoAmI(i.profile), "Coach me through one focused study session.", "", `Today: ${track} · ${calmTitle(i.title)}`];
  if (notes) lines.push(`Goal for this step: ${notes}`);
  const pr = i.progress;
  if (pr && (pr.earlierSessions > 0 || pr.loggedMinutes > 0)) {
    const last = pr.lastEvidence?.trim() ? ` Last time${pr.lastOn ? ` (${pr.lastOn})` : ""} I noted: "${pr.lastEvidence.trim()}"` : "";
    lines.push(`Where I am: session ${pr.earlierSessions + 1} on this step, ${pr.loggedMinutes} min so far.${last} Continue from there; don't repeat what's done.`);
  } else if (i.planStep) {
    lines.push("Where I am: first session on this step.");
  }
  if (i.readiness) lines.push(`My own interview-readiness rating for ${i.readiness.label}: ${i.readiness.score}/5 (${READY[i.readiness.score - 1]}).`);
  lines.push(`Time: ${m} min.${i.overPlanned ? ` I've already used my planned ${i.overPlanned} min, so this is a short wrap-up.` : ""}`);
  if (i.energy === "light") lines.push("Energy: tired after work. Keep it light: a quick recap, then small exercises. No heavy new theory today.");
  if (i.energy === "bonus") lines.push("Energy: this is a bonus round and I'm fresh. Push me a little harder than usual.");

  const g = revisionDsa
    ? [
        "This is revision: I've solved these problems before. For each one, I say the pattern and approach from memory before coding. If I'm stuck for 10 minutes, give one hint about the pattern, never the code.",
        "After each problem: its complexity, the edge cases I missed, and the 1-line idea to remember.",
      ]
    : guidance(i.category, i.setup);
  if (g.length) lines.push("", ...g);

  const wrapUp = `When I type "wrap up" (around minute ${wrapAt}), stop new material: ask me 3 short recall questions and one "explain it as you would in an interview, in 2 minutes", then give me a 2-line note to paste as evidence (what I did, what's left) and say whether this step is done.`;
  let rules: string[];
  if (noAi) {
    rules = [
      "This session is WITHOUT AI help. Don't explain, hint or write code, even if I ask; remind me of the rule instead.",
      "Your first reply: the exercise statements only (no hints), then wait while I work.",
      "When I paste my result, review it like an interviewer and list the mistakes without fixing them. Then give a 2-line note I can paste as evidence.",
    ];
  } else if (i.category === "interview") {
    rules = [
      "Act as the interviewer. Your first reply starts the round: one problem or question and nothing else.",
      "During the round: answer clarifying questions briefly, ask me to explain my approach and complexity, and give no hints unless I'm stuck for a long time and ask.",
      'When I type "done", stop and give feedback: a 1-4 score for problem solving, code and communication, the 3 most important fixes, and a 2-line note I can paste as evidence.',
    ];
  } else {
    rules = [
      `Start right away: your first reply gives me the first small exercise or question${pr?.lastEvidence ? ", picking up from my last note" : ""}. Don't ask about my level; adjust from my answers.`,
      'One idea per reply, ending with exactly one thing for me to do. I write the code; hint in two steps (a nudge, then a stronger hint) and show a full solution only if I type "solution".',
      "Review my code and answers like an interviewer: correctness, edge cases, complexity, naming, design. Point out problems; don't rewrite unless I ask.",
      "Along the way, tell me what interviewers usually ask about this topic and the common traps.",
      'If I drift off this step, park it under "Later" in one line and bring me back.',
      wrapUp,
    ];
  }
  lines.push("", "How to coach me", ...rules.map((r, n) => `${n + 1}. ${r}`));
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
