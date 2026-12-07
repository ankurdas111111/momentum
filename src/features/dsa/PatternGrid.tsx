import { Badge } from "../../components/Display";
import type { PatternStat } from "../../lib/types";

/** One compact tile per pattern. Clicking toggles the pattern filter. */
export function PatternGrid({ patterns, selected, onSelect }: { patterns: PatternStat[]; selected: string | undefined; onSelect: (pattern: string | undefined) => void }) {
  return (
    <section aria-label="Patterns">
      <div className="dsa-patterns">
        {patterns.map((p) => {
          const untouched = p.problems === 0;
          return (
            <button
              key={p.pattern}
              type="button"
              className={`pattern-tile ${untouched ? "untouched" : ""}`}
              aria-pressed={selected === p.pattern}
              onClick={() => onSelect(selected === p.pattern ? undefined : p.pattern)}
            >
              <span className="pattern-name">{p.pattern}</span>
              {untouched ? (
                <span className="pattern-meta">Untouched</span>
              ) : (
                <>
                  <span className="pattern-meta num">
                    <span>{p.problems} {p.problems === 1 ? "problem" : "problems"}</span>
                    <span>{p.attempted > 0 ? `avg ${p.avgMastery.toFixed(1)} of 5` : "not attempted"}</span>
                  </span>
                  <span className="pattern-meta">
                    {p.due > 0 && <span className="num">{p.due} due</span>}
                    {p.weak && <Badge tone="warn">Weak</Badge>}
                  </span>
                </>
              )}
            </button>
          );
        })}
      </div>
    </section>
  );
}
