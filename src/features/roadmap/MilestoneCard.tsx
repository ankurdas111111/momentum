import { Badge, LevelPips, Progress } from "../../components/Display";
import { Icon } from "../../components/Icon";
import type { LearningItem, MilestoneStatus, PhaseView } from "../../lib/types";
import { ClickableRow } from "../learning/ClickableRow";
import { levelName } from "../learning/levels";

type MilestoneView = PhaseView["milestones"][number];

const STATUS: Record<MilestoneStatus, { label: string; tone: "neutral" | "accent" | "success" }> = {
  locked: { label: "Locked", tone: "neutral" },
  available: { label: "Available", tone: "neutral" },
  in_progress: { label: "In progress", tone: "accent" },
  met: { label: "Met", tone: "success" },
};

function StatusBadge({ status }: { status: MilestoneStatus }) {
  const s = STATUS[status];
  return (
    <Badge tone={s.tone}>
      {status === "locked" && <Icon name="lock" size={12} />}
      {status === "met" && <Icon name="check" size={12} />}
      {s.label}
    </Badge>
  );
}

/** One milestone: status, target, items met / total, and an expandable item list. */
export function MilestoneCard({
  view,
  titleOf,
  open,
  onToggle,
  onOpenItem,
}: {
  view: MilestoneView;
  titleOf: (id: string) => string;
  open: boolean;
  onToggle: () => void;
  onOpenItem: (item: LearningItem) => void;
}) {
  const p = view.progress;
  const listId = `ms-${p.id}`;
  return (
    <div className="ms">
      <div className="ms-head">
        <button type="button" className="ms-toggle" aria-expanded={open} aria-controls={listId} onClick={onToggle}>
          <Icon name={open ? "chevronDown" : "chevronRight"} />
          <span className="ms-title">{p.title}</span>
        </button>
        <StatusBadge status={p.status} />
        <div className="ms-meter">
          <span className="xs num muted">
            {p.itemsMet}/{p.itemsTotal} items
          </span>
          <Progress value={p.itemsMet} max={p.itemsTotal} label={`${p.title}: items at target`} />
        </div>
      </div>
      <div className="ms-sub xs muted">
        <span>Target: {levelName(p.targetLevel)}</span>
        {p.status === "locked" && p.dependsOn.length > 0 && <span>Recommended after: {p.dependsOn.map(titleOf).join(", ")}</span>}
        {p.summary && <span>{p.summary}</span>}
      </div>
      {open && (
        <ul id={listId} className="ms-items">
          {view.items.length === 0 && <li className="small muted ms-empty">No items in this milestone yet.</li>}
          {view.items.map((it) => (
            <li key={it.id}>
              <ClickableRow onOpen={() => onOpenItem(it)}>
                <div className="item-main">
                  <span className="item-title">{it.title}</span>
                </div>
                <span className="item-stage">
                  <span className="small">{it.stageLabel}</span>
                  <LevelPips level={it.level} />
                </span>
              </ClickableRow>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
