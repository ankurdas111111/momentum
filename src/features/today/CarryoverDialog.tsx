import { Button } from "../../components/Button";
import { Dialog } from "../../components/Dialog";
import { EmptyState } from "../../components/Display";
import { api } from "../../lib/api";
import { CATEGORY_LABEL, minutes, relativeDay } from "../../lib/format";
import { useAction, useQuery } from "../../lib/store";

/** Unfinished work from earlier days. Nothing moves automatically: the user decides per task. */
export function CarryoverDialog({ today, onClose }: { today: string; onClose: () => void }) {
  const { data } = useQuery(() => api.listCarryover());
  const { run, busy } = useAction();
  return (
    <Dialog
      title="Unfinished from earlier"
      description="Bring back only what still matters. Today's plan stays the same size unless you add to it."
      onClose={onClose}
      wide
      footer={<Button onClick={onClose}>Done</Button>}
    >
      {data && data.length === 0 && <EmptyState title="All clear">Nothing is waiting from earlier days.</EmptyState>}
      <div className="divided">
        {data?.map((t) => (
          <div key={t.id} className="list-row" style={{ paddingInline: 0 }}>
            <div className="grow">
              <div className="truncate">{t.title}</div>
              <div className="xs faint">
                {CATEGORY_LABEL[t.category]} · {minutes(t.estimatedMinutes)} · planned {t.planDate ? relativeDay(t.planDate, today) : "—"}
              </div>
            </div>
            <Button size="sm" disabled={busy} onClick={() => run(() => api.moveTask(t.id, today))}>
              Do today
            </Button>
            <Button size="sm" variant="ghost" disabled={busy} onClick={() => run(() => api.moveTask(t.id, null))}>
              Backlog
            </Button>
            <Button size="sm" variant="ghost" disabled={busy} onClick={() => run(() => api.skipTask(t.id))}>
              Let go
            </Button>
          </div>
        ))}
      </div>
    </Dialog>
  );
}
