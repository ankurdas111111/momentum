import { useEffect, useRef, useState } from "react";
import { useApp } from "../../app/nav";
import { MoreMenu, type MenuItem } from "../../components/Display";
import { Button } from "../../components/Button";
import { Confirm } from "../../components/Dialog";
import { CategoryIcon, cleanDescription, finishByOf } from "../../components/CategoryIcon";
import { Icon } from "../../components/Icon";
import { api } from "../../lib/api";
import { addDays, CATEGORY_LABEL, minutes } from "../../lib/format";
import { calmTitle, firstMove } from "../../lib/calm";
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
  step,
}: {
  task: Task;
  today: string;
  focusedTaskId: string | null;
  timerActive: boolean;
  /** Position in its list, for the staggered entrance. */
  index?: number;
  /** "Session 1 of 2" when one plan step fills more than one block today. */
  session?: string;
  /** How far this card's plan step has got (earlier sessions and carried-over minutes included). */
  step?: StepBar;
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
        <div className="task-title" title={task.title !== calmTitle(task.title) ? task.title : undefined}>
          {calmTitle(task.title)}
        </div>
        <div className="task-meta">
          <span className="cat-chip">{CATEGORY_LABEL[task.category]}</span>
          <span className="num">{minutes(task.estimatedMinutes)}{done ? " planned" : ""}</span>
          {session && <span>{session}</span>}
          {!done && finishByOf(task.description) && <span className="due-text">due {finishByOf(task.description)}</span>}
          {spent > 0 && <span className="num">{minutes(spent)} spent</span>}
          {skipped && <span>Skipped today</span>}
          {task.priority === 1 && !done && <span>High priority</span>}
        </div>
        {!done && !skipped && step && <StepLine step={step} />}
        {done && task.evidence && (
          <div className="evidence-line selectable">“{task.evidence}”</div>
        )}
        {!done && !skipped && (firstMove(task) || (!task.planStepId && task.description)) && (
          <div className="task-desc">
            {firstMove(task) ? (
              <>
                <span className="first-move">Start with:</span> {firstMove(task)}
              </>
            ) : (
              cleanDescription(task.description)
            )}
          </div>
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

export type StepBar = {
  /** Minutes on the step so far, carried-over minutes included. */
  done: number;
  /** The step's estimate. */
  total: number;
  /** Extra minutes from the card that finished the previous step. */
  carried: number;
  /** The next step, when this card is long enough to reach it. */
  then: string | null;
};

/** A slim bar in the track's colour and one quiet caption. No step totals on Today (owner feedback 2026-12-11). */
function StepLine({ step }: { step: StepBar }) {
  const pct = step.total > 0 ? Math.min(100, Math.round((step.done / step.total) * 100)) : 0;
  const parts = [
    step.done >= step.total ? "Step time reached" : step.done > 0 ? `${pct}% of this step` : null,
    step.carried > 0 ? `${minutes(step.carried)} carried over` : null,
    step.then ? `then ${step.then}` : null,
  ].filter(Boolean);
  const text = parts.join(" · ");
  if (!text && step.done <= 0) return null;
  return (
    <div className="step-line" title={text}>
      {step.done > 0 && (
        <span className="step-bar" role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100} aria-label="Step progress">
          <span style={{ width: `${pct}%` }} />
        </span>
      )}
      <span className="xs num step-caption">{text}</span>
    </div>
  );
}
