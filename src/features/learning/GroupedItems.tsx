import type { ReactNode } from "react";
import type { ItemGroup } from "./group";
import type { LearningItem } from "../../lib/types";

/** Milestone-grouped list; `renderRow` draws one item. */
export function GroupedItems({ groups, renderRow }: { groups: ItemGroup[]; renderRow: (item: LearningItem) => ReactNode }) {
  return (
    <>
      {groups.map((g) => (
        <section key={g.id} className="section" aria-label={g.title}>
          <h2 className="section-title">
            <span>{g.title}</span>
            <span className="xs faint" style={{ textTransform: "none", letterSpacing: 0, fontWeight: 500 }}>
              {g.subtitle} · {g.items.length}
            </span>
          </h2>
          <div className="panel divided">{g.items.map((it) => renderRow(it))}</div>
        </section>
      ))}
    </>
  );
}
