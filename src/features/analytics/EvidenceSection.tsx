import { EmptyState } from "../../components/Display";
import { plural } from "../../lib/format";
import type { AreaEvidence } from "../../lib/types";
import { LadderBar, LadderLegend, LEVEL_NAMES } from "./charts";

function counts(e: AreaEvidence): string {
  const parts = e.levels.flatMap((c, i) => (c > 0 ? [`${c} ${LEVEL_NAMES[i] ?? `Level ${i}`}`] : []));
  return parts.length > 0 ? parts.join(", ") : "No items yet";
}

export function EvidenceSection({ evidence }: { evidence: AreaEvidence[] }) {
  return (
    <section aria-labelledby="an-evidence">
      <h2 id="an-evidence" className="section-title">
        Evidence ladder
      </h2>
      {evidence.length === 0 ? (
        <EmptyState title="No evidence recorded yet">Complete a task and say how far you got to start the ladder.</EmptyState>
      ) : (
        <div className="panel">
          <div className="divided">
            {evidence.map((e) => (
              <div key={e.area} className="ev-row">
                <div className="spread">
                  <strong>{e.label}</strong>
                  <span className="xs faint num">{plural(e.total, "item")}</span>
                </div>
                <LadderBar levels={e.levels} total={e.total} label={`${e.label}: ${counts(e)}`} />
                <div className="xs muted">{counts(e)}</div>
              </div>
            ))}
          </div>
          <div className="legend-levels">
            <LadderLegend />
          </div>
        </div>
      )}
    </section>
  );
}
