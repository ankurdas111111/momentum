import { useState } from "react";
import { Button } from "../../components/Button";
import { EmptyState, ErrorState, PageSkeleton } from "../../components/Display";
import { api } from "../../lib/api";
import { minutes } from "../../lib/format";
import { useAction, useQuery } from "../../lib/store";
import type { ScheduleBlock, Slot } from "../../lib/types";
import { BlockRow } from "./BlockRow";
import { SectionShell } from "./SectionShell";

const GROUPS: { slot: Slot; label: string }[] = [
  { slot: "workday", label: "Workday" },
  { slot: "night", label: "Night" },
];

export function ScheduleSection() {
  const { data: blocks, error, reload } = useQuery(() => api.listBlocks());
  const { run, busy } = useAction();
  const [adding, setAdding] = useState<Slot | null>(null);
  if (error && !blocks) return <ErrorState error={error} onRetry={reload} />;
  if (!blocks) return <PageSkeleton />;

  const ordered = [...blocks].sort((a, b) => a.ord - b.ord);
  const total = ordered.reduce((s, b) => s + b.minutes, 0);
  const extra = ordered.filter((b) => !GROUPS.some((g) => g.slot === b.slot));
  const groups = extra.length > 0 ? [...GROUPS, { slot: "any" as Slot, label: "Any time" }] : GROUPS;

  const move = (b: ScheduleBlock, dir: -1 | 1) => {
    const same = ordered.filter((x) => x.slot === b.slot);
    const i = same.findIndex((x) => x.id === b.id);
    const j = i + dir;
    const other = same[j];
    if (i < 0 || !other) return;
    const ids = ordered.map((x) => x.id);
    const a = ids.indexOf(b.id);
    const c = ids.indexOf(other.id);
    [ids[a], ids[c]] = [ids[c] as string, ids[a] as string];
    void run(() => api.reorderBlocks(ids));
  };

  return (
    <SectionShell title="Schedule template" description="The blocks Momentum turns into tasks each day when Today is a fixed schedule (in menu mode only Job applications is pre-planned). Light and Minimum days scale this template; changes apply from the next generated day.">
      <div className="panel settings-card">
        <div className="total-line">
          <span className="big-number num">{total}</span>
          <span className="muted">minutes in Full mode ({minutes(total)})</span>
        </div>
      </div>

      {groups.map(({ slot, label }) => {
        const list = ordered.filter((b) => b.slot === slot);
        const subtotal = list.reduce((s, b) => s + b.minutes, 0);
        return (
          <div key={slot} className="panel settings-card">
            <div className="spread" style={{ marginBottom: "var(--space-2)" }}>
              <h3 style={{ margin: 0 }}>{label}</h3>
              <span className="xs faint num">{minutes(subtotal)}</span>
            </div>
            {list.length === 0 && adding !== slot && <EmptyState title="No blocks yet">Add a block to plan this part of the day.</EmptyState>}
            {list.map((b, i) => (
              <BlockRow
                key={`${b.id}:${b.title}:${b.category}:${b.minutes}`}
                block={b}
                canUp={i > 0}
                canDown={i < list.length - 1}
                busy={busy}
                onMove={(d) => move(b, d)}
              />
            ))}
            {adding === slot && <BlockRow slot={slot} busy={busy} onDone={() => setAdding(null)} />}
            {adding !== slot && (
              <div style={{ marginTop: "var(--space-3)" }}>
                <Button variant="ghost" icon="plus" onClick={() => setAdding(slot)}>
                  Add block
                </Button>
              </div>
            )}
          </div>
        );
      })}
    </SectionShell>
  );
}
