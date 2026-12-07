import { Button } from "../../components/Button";
import { Badge, ErrorState } from "../../components/Display";
import { api } from "../../lib/api";
import { useAction, useQuery } from "../../lib/store";
import type { SyncConflict } from "../../lib/types";

/** Pretty-prints JSON strings compactly; plain text is shown as is. */
export function compactValue(raw: string): string {
  try {
    const v: unknown = JSON.parse(raw);
    if (typeof v === "string") return v;
    const out = JSON.stringify(v);
    return out.length > 400 ? `${out.slice(0, 400)}…` : out;
  } catch {
    return raw.length > 400 ? `${raw.slice(0, 400)}…` : raw;
  }
}

function Conflict({ c, busy, resolve }: { c: SyncConflict; busy: boolean; resolve: (id: string, keepLocal: boolean) => void }) {
  const whole = c.field === "*";
  return (
    <li className="conflict">
      <div className="row-wrap">
        <strong className="selectable">{c.recordTitle || c.entityId}</strong>
        <Badge>{c.entity}</Badge>
        <span className="xs faint">{whole ? "Whole record deleted or edited" : `Field: ${c.field}`}</span>
      </div>
      <div className="conflict-values">
        <div className="conflict-value">
          <div className="xs faint">Synced value</div>
          <pre className="selectable">{compactValue(c.serverValue)}</pre>
        </div>
        <div className="conflict-value">
          <div className="xs faint">This device's value</div>
          <pre className="selectable">{compactValue(c.localValue)}</pre>
        </div>
      </div>
      <div className="row">
        <Button disabled={busy} onClick={() => resolve(c.id, false)}>
          Keep synced
        </Button>
        <Button disabled={busy} onClick={() => resolve(c.id, true)}>
          Use this device's
        </Button>
      </div>
    </li>
  );
}

export function ConflictList() {
  const { data, error, reload } = useQuery(() => api.listConflicts());
  const { run, busy } = useAction();
  if (error && !data) return <ErrorState error={error} onRetry={reload} />;
  if (!data || data.length === 0) return null;
  return (
    <div className="panel settings-card">
      <h3>Conflicts to review ({data.length})</h3>
      <p className="small muted">The same item changed on two devices. Pick which version to keep for each one.</p>
      <ul style={{ listStyle: "none", margin: 0, padding: 0 }}>
        {data.map((c) => (
          <Conflict key={c.id} c={c} busy={busy} resolve={(id, keepLocal) => void run(() => api.resolveConflict(id, keepLocal), "Conflict resolved.")} />
        ))}
      </ul>
    </div>
  );
}
