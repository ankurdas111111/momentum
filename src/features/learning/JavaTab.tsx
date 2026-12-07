import { EmptyState, ErrorState, LevelPips, PageSkeleton } from "../../components/Display";
import { Icon } from "../../components/Icon";
import { api } from "../../lib/api";
import { useQuery } from "../../lib/store";
import { ClickableRow } from "./ClickableRow";
import { groupByMilestone } from "./group";
import { GroupedItems } from "./GroupedItems";
import { RatingText } from "./RatingText";

export function JavaTab({ onOpen }: { onOpen: (id: string) => void }) {
  const items = useQuery(() => api.listItems(["java"]));
  const roadmap = useQuery(() => api.getRoadmap());
  const error = items.error ?? roadmap.error;
  if (error && (!items.data || !roadmap.data)) {
    return (
      <ErrorState
        error={error}
        onRetry={() => {
          items.reload();
          roadmap.reload();
        }}
      />
    );
  }
  if (!items.data || !roadmap.data) return <PageSkeleton />;
  if (items.data.length === 0) return <EmptyState title="No Java concepts yet">Add one to start tracking it.</EmptyState>;

  // One summary of due reviews instead of a warning pill on every row, and the U / C shorthand spelled out once
  // (audit 2026-12-07).
  const due = items.data.filter((it) => it.reviewDue).length;
  return (
    <>
      <p className="xs muted learning-legend">
        {due > 0 && (
          <>
            <Icon name="clock" size={12} /> <strong>{due === 1 ? "1 concept is" : `${due} concepts are`} due for review</strong>, marked with a clock.{" "}
          </>
        )}
        U = understanding, C = confidence, each rated 1 to 5.
      </p>
    <GroupedItems
      groups={groupByMilestone(items.data, roadmap.data)}
      renderRow={(it) => (
        <ClickableRow key={it.id} onOpen={() => onOpen(it.id)}>
          <div className="item-main">
            <div className="item-title">{it.title}</div>
            {it.summary && <div className="item-sub truncate">{it.summary}</div>}
          </div>
          <div className="item-side">
            {it.reviewDue && (
              <span className="due-mark" title="Review due">
                <Icon name="clock" size={13} />
                <span className="sr-only">Review due</span>
              </span>
            )}
            <RatingText item={it} />
            <span className="item-stage">
              <span className="small">{it.stageLabel}</span>
              <LevelPips level={it.level} />
            </span>
          </div>
        </ClickableRow>
      )}
    />
    </>
  );
}
