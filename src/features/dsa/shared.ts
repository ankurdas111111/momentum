import type { Difficulty, DsaFilter } from "../../lib/types";

export const DIFFICULTIES: { value: Difficulty; label: string }[] = [
  { value: "easy", label: "Easy" },
  { value: "medium", label: "Medium" },
  { value: "hard", label: "Hard" },
];

export const DIFFICULTY_LABEL: Record<Difficulty, string> = { easy: "Easy", medium: "Medium", hard: "Hard" };

export function isDifficulty(v: string): v is Difficulty {
  return v === "easy" || v === "medium" || v === "hard";
}

/** Sentinel option value in pattern selects that reveals the free-text input. */
export const OTHER = "__other__";

/** Everything in a DsaFilter except the free-text search, which is debounced separately. */
export type Facets = Omit<DsaFilter, "search">;

/** Drops unset values and false toggles so the filter stays minimal and comparable. */
export function tidy(f: Facets): Facets {
  const out: Facets = {};
  if (f.pattern) out.pattern = f.pattern;
  if (f.difficulty) out.difficulty = f.difficulty;
  if (f.mastery !== undefined) out.mastery = f.mastery;
  if (f.dueOnly) out.dueOnly = true;
  if (f.unsolvedOnly) out.unsolvedOnly = true;
  if (f.weakOnly) out.weakOnly = true;
  return out;
}
