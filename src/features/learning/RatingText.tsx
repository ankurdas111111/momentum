import type { LearningItem } from "../../lib/types";

/** "U 3 · C 4" with a spoken equivalent. */
export function RatingText({ item }: { item: LearningItem }) {
  const u = item.understanding;
  const c = item.confidence;
  const spoken =
    u === null && c === null
      ? "Not rated yet"
      : `Understanding ${u === null ? "not rated" : `${u} of 5`}, confidence ${c === null ? "not rated" : `${c} of 5`}`;
  return (
    <span className="num small muted" title={spoken}>
      <span aria-hidden>
        U {u ?? "–"} · C {c ?? "–"}
      </span>
      <span className="sr-only">{spoken}</span>
    </span>
  );
}
