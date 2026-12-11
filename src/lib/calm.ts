import { cleanDescription } from "../components/CategoryIcon";
import type { Task } from "./types";

// Calm cards (owner feedback 2026-12-11: "step 7 of 11" and "12 h in total" read as a mountain after office work).
// Today shows the step's name and one small first action; positions and totals stay on My plan.

/** "Java · step 7 of 11: Exceptions" → "Exceptions" (the category chip already says Java). */
export function calmTitle(title: string): string {
  const m = title.match(/^.+? · step \d+ of \d+: (.+)$/);
  return m?.[1] ?? title;
}

const BOILERPLATE = [
  /\s*Your \S+(?: \S+)? plan is done, so this block moves on\./gi,
  /\s*Estimated [^.;]+ in total; it can take several sessions\./gi,
  /\s*You started this step earlier\./gi,
  /\s*When you complete (?:the|this) task, say whether the step is done or continues\./gi,
];

/** A plan step's own notes, without the planner's standard sentences. */
export function stepNotes(description: string): string {
  return BOILERPLATE.reduce((d, re) => d.replace(re, ""), cleanDescription(description)).trim();
}

/** The first sentence of a step's notes: the thing to do first. */
export function firstSentence(notes: string): string | null {
  const n = stepNotes(notes);
  if (!n) return null;
  const first = n.split(/(?<=[.!?])\s+/)[0] ?? n;
  return first.length > 160 ? `${first.slice(0, 157).trimEnd()}…` : first;
}

export function firstMove(task: Pick<Task, "description" | "planStepId">): string | null {
  if (!task.planStepId || !task.description) return null;
  return firstSentence(task.description);
}
