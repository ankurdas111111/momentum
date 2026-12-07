import { Check } from "../../components/Form";
import { api } from "../../lib/api";
import { useAction } from "../../lib/store";
import type { ChecklistEntry } from "../../lib/types";

/** Step toggles that save on click and roll back if the backend refuses. */
export function ChecklistSection({ itemId, entries, onEntries }: { itemId: string; entries: ChecklistEntry[]; onEntries: (next: ChecklistEntry[]) => void }) {
  const { run, busy } = useAction();
  const done = entries.filter((e) => e.done).length;

  const toggle = async (key: string, value: boolean) => {
    const next = entries.map((e) => (e.key === key ? { ...e, done: value } : e));
    onEntries(next);
    const saved = await run(() => api.updateItem(itemId, { checklist: next }));
    onEntries(saved ? saved.checklist : entries);
  };

  return (
    <div className="d-sec">
      <div className="d-sec-title">
        Checklist <span className="num">· {done}/{entries.length} steps</span>
      </div>
      <div className="check-grid">
        {entries.map((e) => (
          <Check key={e.key} label={e.label} checked={e.done} onChange={(v) => {
              if (!busy) void toggle(e.key, v);
            }} />
        ))}
      </div>
    </div>
  );
}
