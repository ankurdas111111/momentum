import { ErrorState } from "../../components/Display";
import { api } from "../../lib/api";
import { useAction, useQuery } from "../../lib/store";
import type { ReadinessArea } from "../../lib/types";

// "Could I handle this in an interview today?" (owner request 2026-12-11). Hours studied can't answer that.
const SCALE = ["Not yet", "Shaky", "With hints", "Mostly solid", "Interview-ready"];

function Trend({ a }: { a: ReadinessArea }) {
  if (a.score == null || a.previous == null || a.previous === a.score) return null;
  const up = a.score > a.previous;
  return (
    <span className={`xs readiness-trend ${up ? "is-up" : "is-down"}`}>
      {up ? "▲" : "▼"} from {a.previous}
    </span>
  );
}

/** Weekly check-in: rate each interview area 1-5; the lowest one is where this week's extra effort goes. */
export function ReadinessPanel() {
  const { data, error, reload } = useQuery(() => api.getReadiness());
  const { run, busy } = useAction();
  if (error && !data) return <ErrorState error={error} onRetry={reload} />;
  if (!data) return null;
  const weakest = data.areas.find((a) => a.key === data.weakest);
  return (
    <section aria-labelledby="wr-ready">
      <h2 id="wr-ready" className="section-title">
        Interview readiness
      </h2>
      <div className="panel panel-pad stack">
        <p className="small muted" style={{ margin: 0 }}>
          For each area: could you handle it in an interview today? Be honest; this only steers your effort.
        </p>
        <div className="readiness-list">
          {data.areas.map((a) => (
            <div key={a.key} className="readiness-row">
              <div className="grow">
                <div className="small readiness-label">
                  {a.label} <Trend a={a} />
                </div>
                <div className="xs muted">{a.prompt}</div>
              </div>
              <div className="readiness-scale" role="radiogroup" aria-label={`${a.label} readiness`}>
                {SCALE.map((label, i) => {
                  const n = i + 1;
                  const on = a.score === n;
                  return (
                    <button
                      key={n}
                      type="button"
                      role="radio"
                      aria-checked={on}
                      title={`${n}: ${label}`}
                      className={`readiness-dot ${on ? "is-on" : ""} ${a.score != null && n <= a.score ? "is-filled" : ""}`}
                      disabled={busy}
                      onClick={() => run(() => api.rateReadiness(a.key, n), `${a.label}: ${label}.`).then(reload)}
                    >
                      {n}
                    </button>
                  );
                })}
              </div>
            </div>
          ))}
        </div>
        <p className="xs muted" style={{ margin: 0 }}>
          1 {SCALE[0]} · 3 {SCALE[2]} · 5 {SCALE[4]}
        </p>
        {weakest && (
          <p className="small readiness-focus" style={{ margin: 0 }}>
            <strong>This week's focus: {weakest.label}.</strong> Put any Bonus rounds here, and re-rate next week.
          </p>
        )}
      </div>
    </section>
  );
}
