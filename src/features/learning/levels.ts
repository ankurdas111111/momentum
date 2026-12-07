import type { ItemKind, LearningItem } from "../../lib/types";

/** Shared evidence scale, index = level (mirrors src-tauri/src/services/ladder.rs). */
export const LEVEL_NAME = [
  "None",
  "Exposure",
  "Understanding",
  "Assisted implementation",
  "Independent implementation",
  "Independent explanation",
] as const;

export function levelName(level: number): string {
  return LEVEL_NAME[Math.max(0, Math.min(5, level))] ?? "None";
}

export const KIND_LABEL: Record<ItemKind, string> = {
  java: "Java concept",
  lld: "LLD exercise",
  spring: "Spring Boot topic",
  backend: "Backend topic",
  capstone: "Capstone feature",
  interview: "Interview area",
};

export const LINK_KINDS = [
  { value: "note", label: "Note" },
  { value: "code", label: "Code" },
  { value: "github", label: "GitHub" },
  { value: "test", label: "Test" },
  { value: "feature", label: "Feature" },
  { value: "other", label: "Other" },
];

export function checklistProgress(item: LearningItem): { done: number; total: number } {
  return { done: item.checklist.filter((c) => c.done).length, total: item.checklist.length };
}
