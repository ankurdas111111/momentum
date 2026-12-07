import { EmptyState, ErrorState, LevelPips, PageSkeleton } from "../../components/Display";
import { api } from "../../lib/api";
import { useQuery } from "../../lib/store";
import { ClickableRow } from "./ClickableRow";
import { checklistProgress } from "./levels";

const STAGES = ["Read", "Designed with assistance", "Implemented with assistance", "Independently implemented", "Independently explained"];

export function LldTab({ onOpen }: { onOpen: (id: string) => void }) {
  const { data, error, reload } = useQuery(() => api.listItems(["lld"]));
  if (error && !data) return <ErrorState error={error} onRetry={reload} />;
  if (!data) return <PageSkeleton />;

  return (
    <>
      <p className="small muted stage-chain">
        {STAGES.map((s, i) => (
          <span key={s}>
            {s}
            {i < STAGES.length - 1 && <span aria-hidden> → </span>}
            {i < STAGES.length - 1 && <span className="sr-only">, then </span>}
          </span>
        ))}
      </p>
      {data.length === 0 ? (
        <EmptyState title="No LLD exercises yet">Add one to start tracking it.</EmptyState>
      ) : (
        <div className="panel divided" style={{ marginTop: 16 }}>
          {data.map((it) => {
            const { done, total } = checklistProgress(it);
            return (
              <ClickableRow key={it.id} onOpen={() => onOpen(it.id)}>
                <div className="item-main">
                  <div className="item-title">{it.title}</div>
                  {it.summary && <div className="item-sub truncate">{it.summary}</div>}
                </div>
                <div className="item-side">
                  <span className="num small muted">
                    {done}/{total} steps
                  </span>
                  <span className="item-stage">
                    <span className="small">{it.stageLabel}</span>
                    <LevelPips level={it.level} />
                  </span>
                </div>
              </ClickableRow>
            );
          })}
        </div>
      )}
    </>
  );
}
