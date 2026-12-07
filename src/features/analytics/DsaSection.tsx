import { StatLine } from "../../components/Display";
import { plural } from "../../lib/format";
import type { Analytics } from "../../lib/types";
import { HBar, MASTERY_NAMES } from "./charts";
import { PatternBars } from "./WeakSpots";

export function DsaSection({ a }: { a: Analytics }) {
  const max = Math.max(1, ...a.dsaMastery);
  return (
    <section aria-labelledby="an-dsa">
      <h2 id="an-dsa" className="section-title">
        DSA
      </h2>
      <div className="review-grid">
        <div className="panel panel-pad">
          <div className="small muted" style={{ marginBottom: "var(--space-2)", fontWeight: 600 }}>
            Mastery distribution
          </div>
          {MASTERY_NAMES.map((name, i) => {
            const n = a.dsaMastery[i] ?? 0;
            return <HBar key={name} label={name} value={n} max={max} text={plural(n, "problem")} />;
          })}
        </div>

        <div className="panel panel-pad stack">
          <StatLine label="Revision backlog" value={a.revisionBacklog} hint={a.revisionBacklog === 0 ? "Nothing due." : "Revisions due now"} />
          <div>
            <div className="small muted" style={{ marginBottom: "var(--space-2)", fontWeight: 600 }}>
              Patterns, weakest first
            </div>
            <PatternBars patterns={a.dsaPatterns} />
          </div>
        </div>
      </div>
    </section>
  );
}
