import { useEffect, useRef, useState } from "react";
import { useApp } from "../../app/nav";
import { MoreMenu, type MenuItem } from "../../components/Display";
import { Button } from "../../components/Button";
import { Confirm } from "../../components/Dialog";
import { CategoryIcon, cleanDescription, finishByOf } from "../../components/CategoryIcon";
import { Icon } from "../../components/Icon";
import { api } from "../../lib/api";
import { addDays, CATEGORY_LABEL, minutes } from "../../lib/format";
import { useAction } from "../../lib/store";
import type { Task } from "../../lib/types";
import { CopyPromptButton } from "../focus/CoachPromptButton";
import { TaskDialog } from "./TaskDialog";

/** One click starts the timer. If another task is being timed, it is stopped first (its time is kept). */
export function StartButton({ taskId, timerActive, title, label = "Start", variant = "default", size = "sm" }: { taskId: string; timerActive: boolean; title: string; label?: string; variant?: "default" | "primary"; size?: "sm" | "md" | "lg" }) {
  const { run, busy } = useAction();
  return (
    <Button
      size={size}
      variant={variant}
      className={variant === "primary" ? (size === "lg" ? "btn-start-hero" : "") : "btn-start"}
      icon="play"
      disabled={busy}
      aria-label={`Start focus on ${title}`}
      onClick={() =>
        run(
          async () => {
            if (timerActive) await api.stopFocus();
            await api.startFocus(taskId);
          },
          timerActive ? "Switched. The previous task's time is kept." : undefined,
        )
      }
    >
      {label}
    </Button>
  );
}

export function TaskRow({
  task,
  today,
  focusedTaskId,
  timerActive,
  index = 0,
  session,
  credit,
  stepNote,
}: {
  task: Task;
  today: string;
  focusedTaskId: string | null;
  timerActive: boolean;
  /** Position in its list, for the staggered entrance. */
  index?: number;
  /** "Session 1 of 2" when one plan step fills more than one block today. */
  session?: string;
  /** Extra minutes from an earlier card of this track, already taken off this one. */
  credit?: number;
  /** How much of this card's plan step is already done, e.g. "40 of 60 min done · 20 min left". */
  stepNote?: string;
}) {
  const { complete } = useApp();
  const { run, busy } = useAction();
  const [editing, setEditing] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const done = task.status === "done";
  const skipped = task.status === "skipped";
  const wasDone = useRef(done);
  const [justDone, setJustDone] = useState(false);
  useEffect(() => {
    if (done && !wasDone.current) setJustDone(true);
    if (!done) setJustDone(false);
    wasDone.current = done;
  }, [done]);
  const spent = task.sessionMinutes + task.manualMinutes;

  const items: MenuItem[] = done
    ? [{ label: "Reopen", onSelect: () => run(() => api.reopenTask(task.id)) }]
    : [
        { label: "Edit…", onSelect: () => setEditing(true) },
        {
          label: "Move to tomorrow",
          onSelect: () =>
            run(
              () => api.moveTask(task.id, addDays(today, 1)),
              "Moved to tomorrow.",
            ),
        },
        {
          label: "Move to backlog",
          onSelect: () =>
            run(() => api.moveTask(task.id, null), "Moved to the backlog."),
        },
        skipped
          ? {
              label: "Bring back",
              onSelect: () => run(() => api.moveTask(task.id, today)),
            }
          : {
              label: "Skip today",
              onSelect: () => run(() => api.skipTask(task.id)),
            },
        {
          label: "Delete…",
          danger: true,
          separatorBefore: true,
          onSelect: () => setDeleting(true),
        },
      ];

  return (
    <div
      className={`task-row cat-${task.category} ${done ? "done" : ""} ${skipped ? "skipped" : ""} ${focusedTaskId === task.id ? "in-focus" : ""}`}
      style={{ ["--i" as string]: index }}
    >
      <button
        type="button"
        className={`task-check ${done ? "done" : ""} ${justDone ? "just-done" : ""}`}
        aria-label={done ? `Reopen ${task.title}` : `Complete ${task.title}`}
        disabled={busy || skipped}
        onClick={() =>
          done ? run(() => api.reopenTask(task.id)) : complete(task)
        }
      >
        <Icon name="check" size={12} />
      </button>
      <CategoryIcon category={task.category} />
      <div className="grow">
        <div className="task-title">{task.title}</div>
        <div className="task-meta">
          <span className="cat-chip">{CATEGORY_LABEL[task.category]}</span>
          <span className="num">{minutes(task.estimatedMinutes)} planned</span>
          {session && <span>{session}</span>}
          {!done && credit ? <span className="credit-chip">{minutes(credit)} done earlier counted here</span> : null}
          {!done && stepNote ? <span className="credit-chip num">{stepNote}</span> : null}
          {!done && finishByOf(task.description) && <span className="due-chip">by {finishByOf(task.description)}</span>}
          {spent > 0 && <span className="num">{minutes(spent)} spent</span>}
          {skipped && <span>Skipped today</span>}
          {task.priority === 1 && !done && <span>High priority</span>}
        </div>
        {done && task.evidence && (
          <div className="evidence-line selectable">“{task.evidence}”</div>
        )}
        {!done && !skipped && task.description && (
          <div className="task-desc">{cleanDescription(task.description)}</div>
        )}
      </div>
      {!done && !skipped && (
        <div className="row-quick">
          {focusedTaskId === task.id ? (
            <span className="xs in-focus-tag">In focus</span>
          ) : (
            <StartButton taskId={task.id} timerActive={timerActive} title={task.title} />
          )}
          <CopyPromptButton task={task} />
        </div>
      )}
      <div className="actions">
        <MoreMenu items={items} label={`Actions for ${task.title}`} />
      </div>
      {editing && <TaskDialog task={task} onClose={() => setEditing(false)} />}
      {deleting && (
        <Confirm
          title="Delete this task?"
          body="It disappears from your plan on every device. Time already recorded for it stays in your history."
          confirmLabel="Delete task"
          danger
          onConfirm={() => run(() => api.deleteTask(task.id))}
          onClose={() => setDeleting(false)}
        />
      )}
    </div>
  );
}
