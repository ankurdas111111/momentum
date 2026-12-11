import { useState } from "react";
import { useApp } from "../../app/nav";
import { Button } from "../../components/Button";
import { Ring } from "../../components/Ring";
import { cleanDescription, finishByOf } from "../../components/CategoryIcon";
import { useSessionClock } from "../../hooks/useSessionClock";
import { api } from "../../lib/api";
import { clock, minutes } from "../../lib/format";
import { calmTitle, firstMove } from "../../lib/calm";
import { stepInfo } from "../../lib/steps";
import { useAction } from "../../lib/store";
import type { Task, TodayView } from "../../lib/types";
import { eveningKey, obstacleKey, store } from "../../lib/evening";



/** The one living element on Today while a session runs: a ring of elapsed against planned time in the
 *  track's colour, with the clock large enough to read from across the desk (research 2026-12-07, R1/R2). */
export function LiveHero({ view }: { view: TodayView }) {
  const s = view.activeSession!;
  const task = view.tasks.find((t) => t.id === s.taskId);
  const { running, elapsed, planned, over } = useSessionClock(s);
  const { complete } = useApp();
  const { run, busy } = useAction();
  const obstacle = store.get(obstacleKey(view.date));
  const left = Math.max(0, planned - elapsed);
  const step = stepInfo(view, task?.id, Math.floor(elapsed / 60));
  const stepDone = !!step && step.left <= 0 && !!step.nextTitle;
  // One status line instead of the description plus a step line (audit 2026-12-09, F-DENSITY-livehero-01).
  const due = task ? finishByOf(task.description) : null;
  // Step totals only when they matter in this session: reached, or ending before the timer (owner feedback 2026-12-11).
  const stepText = !step
    ? null
    : step.left <= 0
      ? `Step time reached${step.nextTitle ? ` · next: ${step.nextTitle}` : ""}`
      : step.left * 60 < left
        ? `This step ends in ${minutes(step.left)}${step.nextTitle ? ` · then ${step.nextTitle}` : ""}`
        : null;
  const first = task ? firstMove(task) : null;
  const status = [stepText ?? (first ? `Start with: ${first}` : task?.description && !task.planStepId ? cleanDescription(task.description) : null), due ? `due ${due}` : null]
    .filter(Boolean)
    .join(" · ");
  return (
    <section className={`live-hero cat-${task?.category ?? "other"} ${running ? "is-running" : ""} ${over ? "is-over" : ""}`} aria-label="Session in progress">
      <div className="live-ring">
        <Ring value={elapsed} max={planned} size={128} stroke={9} />
        <div className="live-ring-center">
          <span className="live-clock num">{clock(elapsed)}</span>
          <span className="xs muted num">{over ? "time's up" : `${minutes(Math.ceil(left / 60))} left`}</span>
        </div>
      </div>
      <div className="grow live-body">
        <span className="eyebrow">{running ? "In focus now" : "Paused"}</span>
        <h2 className="live-title" title={s.taskTitle}>{calmTitle(s.taskTitle)}</h2>
        {status && (
          <p className="small muted num live-status truncate" title={task?.description ? cleanDescription(task.description) : status}>
            {status}
          </p>
        )}
        {obstacle && <p className="xs muted">Watch out for: {obstacle}</p>}
        <div className="live-actions">
          {running ? (
            <Button icon="pause" disabled={busy} onClick={() => run(() => api.pauseFocus())}>
              Pause
            </Button>
          ) : (
            <Button variant="primary" icon="play" disabled={busy} onClick={() => run(() => api.resumeFocus())}>
              Resume
            </Button>
          )}
          {task && stepDone && (
            <Button variant="primary" icon="play" onClick={() => complete(task, { startNext: true })}>
              Finish and start next step
            </Button>
          )}
          {task && (
            <Button variant={stepDone ? "ghost" : over ? "primary" : "default"} icon="check" onClick={() => complete(task)}>
              Complete
            </Button>
          )}
        </div>
      </div>
    </section>
  );
}

/** Start-of-evening ritual (research R3): tonight's blocks with their deadlines and one obstacle, then one
 *  button that starts the first block. Shown once per evening; "Not now" hides it until tomorrow. */
export function EveningCard({ view, tasks, finishBy, onDone }: { view: TodayView; tasks: Task[]; finishBy: Map<string, string>; onDone: () => void }) {
  const { run, busy } = useAction();
  const [obstacle, setObstacle] = useState(store.get(obstacleKey(view.date)) ?? "");
  const total = tasks.reduce((s, t) => s + t.estimatedMinutes, 0);
  const finish = () => {
    store.set(eveningKey(view.date), "1");
    if (obstacle.trim()) store.set(obstacleKey(view.date), obstacle.trim());
    onDone();
  };
  return (
    <section className="evening-card" aria-labelledby="evening-title">
      <span className="eyebrow">Tonight · {minutes(total)}</span>
      <h2 id="evening-title" className="live-title">
        Start the evening
      </h2>
      <ol className="evening-list">
        {tasks.map((t) => (
          <li key={t.id} className={`cat-${t.category}`}>
            <span className="evening-dot" aria-hidden />
            <span className="grow">{calmTitle(t.title)}</span>
            <span className="xs muted num">{minutes(t.estimatedMinutes)}</span>
            {t.planStepId && finishBy.get(t.planStepId) && <span className="due-chip xs">by {finishBy.get(t.planStepId)}</span>}
          </li>
        ))}
      </ol>
      <label className="evening-obstacle">
        <span className="xs muted">One thing that might get in the way tonight (optional)</span>
        <input className="input" value={obstacle} maxLength={120} placeholder="e.g. phone, tiredness, a meeting at 9" onChange={(e) => setObstacle(e.target.value)} />
      </label>
      <div className="row" style={{ marginTop: 12 }}>
        <Button
          variant="primary"
          size="lg"
          icon="play"
          className="btn-start-hero"
          disabled={busy || tasks.length === 0}
          onClick={async () => {
            finish();
            const first = tasks[0];
            if (first) await run(() => api.startFocus(first.id), "Evening started. One block at a time.");
          }}
        >
          Start the evening
        </Button>
        <Button variant="ghost" onClick={finish}>
          Not now
        </Button>
      </div>
    </section>
  );
}
