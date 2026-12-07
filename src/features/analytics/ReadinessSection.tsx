import { Badge, EmptyState } from "../../components/Display";
import type { AreaEvidence, Readiness } from "../../lib/types";

const STATUS: Record<string, { label: string; tone: "neutral" | "accent" | "success" }> = {
  early: { label: "Early", tone: "neutral" },
  building: { label: "Building", tone: "accent" },
  ready: { label: "Interview-ready evidence", tone: "success" },
};

export function ReadinessSection({ readiness, evidence }: { readiness: Readiness[]; evidence: AreaEvidence[] }) {
  const labelOf = (area: string) => evidence.find((e) => e.area === area)?.label ?? area;
  return (
    <section aria-labelledby="an-ready">
      <h2 id="an-ready" className="section-title">
        Readiness by area
      </h2>
      <p className="an-note" style={{ marginBottom: "var(--space-3)" }}>
        No single score: each area shows what you have demonstrated.
      </p>
      {readiness.length === 0 ? (
        <EmptyState title="No areas yet">Evidence shows up here as you complete tasks with proof.</EmptyState>
      ) : (
        <div className="panel divided">
          {readiness.map((r) => {
            const s = STATUS[r.status] ?? { label: r.status, tone: "neutral" as const };
            return (
              <div key={r.area} className="area-row">
                <div className="row-wrap">
                  <h3>{labelOf(r.area)}</h3>
                  <Badge tone={s.tone}>{s.label}</Badge>
                </div>
                <p className="muted" style={{ marginTop: 4 }}>
                  {r.headline}
                </p>
                {r.evidence.length > 0 && (
                  <ul>
                    {r.evidence.map((line) => (
                      <li key={line}>{line}</li>
                    ))}
                  </ul>
                )}
                <details className="data-details">
                  <summary>How this is calculated</summary>
                  <p className="rule selectable">{r.rule}</p>
                </details>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
