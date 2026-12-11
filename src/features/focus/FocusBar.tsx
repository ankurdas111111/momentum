import { useEffect, useRef, useState } from "react";
import { useApp } from "../../app/nav";
import { Button } from "../../components/Button";
import { Confirm } from "../../components/Dialog";
import { MoreMenu } from "../../components/Display";
import { api } from "../../lib/api";
import { clock, minutes } from "../../lib/format";
import { stepInfo } from "../../lib/steps";
import { toast, useAction, useQuery } from "../../lib/store";
import { useSessionClock } from "../../hooks/useSessionClock";
import { TimeUpPanel, type TimeUpChoice } from "./TimeUpPanel";

/** "Java · step 6 of 13: Exceptions…" → "Java: Exceptions…", so the topic stays readable in a narrow window
 *  (audit 2026-12-07). The full title is in the tooltip and on Today. */
function compactTitle(title: string): string {
  return title.replace(/^(.+?) · step \d+ of \d+: /, "$1: ");
}

/** Docked focus timer. The timer never completes a task by itself: "Complete" asks for evidence. */
export function FocusBar() {
  const { data } = useQuery(() => api.getToday());
  const { complete } = useApp();
  const { run, busy } = useAction();
  const [confirmAbandon, setConfirmAbandon] = useState(false);
  const s = data?.activeSession;
  const { running, elapsed, planned, over } = useSessionClock(s);
  // Time's up: a large panel asks what to do next (owner request 2026-12-08). "Keep going" snoozes it
  // until a later point in the same session, when it asks again.
  const [snooze, setSnooze] = useState<{ id: string; until: number } | null>(null);
  const snoozed = !!s && snooze?.id === s.id && elapsed < snooze.until;
  const task = s ? data?.tasks.find((t) => t.id === s.taskId) : undefined;
  // The step's own estimate can run out before the block does (part of it was done on an earlier day):
  // ask to carry on with the next step in the same time (owner request 2026-12-08). Only when the step
  // still had time left when this session started, so a step already past its estimate doesn't nag.
  const step = stepInfo(data, task?.id, Math.floor(elapsed / 60));
  const stepReached = !!step && !!step.nextTitle && step.leftAtStart > 0 && step.left <= 0;
  const stepAlerting = !!s && running && !over && stepReached && !snoozed;
  const alerting = !!s && running && ((over && !snoozed) || stepAlerting);
  const alertedFor = useRef<string | null>(null);
  useEffect(() => {
    if (!alerting || !s) return;
    const key = `${s.id}:${snooze?.id === s.id ? snooze.until : 0}`;
    if (alertedFor.current !== key) {
      alertedFor.current = key;
      api.requestAttention().catch(() => {});
    }
    const previous = document.title;
    document.title = stepAlerting ? "Step time reached · Momentum" : "Time's up · Momentum";
    return () => {
      document.title = previous;
    };
  }, [alerting, stepAlerting, s]);
  if (!s) return null;
  const choose = (c: TimeUpChoice) => {
    const later = (mins: number) => setSnooze({ id: s.id, until: elapsed + mins * 60 });
    switch (c) {
      case "complete":
        // The evidence dialog takes over; if it's cancelled, ask again in 5 minutes.
        later(5);
        if (task) complete(task);
        break;
      case "next":
        later(5);
        if (task) complete(task, { startNext: true });
        break;
      case "rest":
        setSnooze({ id: s.id, until: planned });
        break;
      case "more10":
      case "more25":
        later(c === "more10" ? 10 : 25);
        if (over) toast("Bonus time: every minute past the plan earns double XP.", "info", 5000);
        break;
      case "break":
        void run(() => api.pauseFocus(), "Paused. Resume from the bar when you're back.");
        break;
      case "stop":
        void run(() => api.stopFocus(), "Stopped. The time is kept and the task stays open.");
        break;
    }
  };
  const pct = Math.min(100, (elapsed / Math.max(planned, 1)) * 100);

  return (
    <div
      className={`focusbar cat-${task?.category ?? "other"} ${over && running ? "is-overtime" : ""} ${alerting ? "is-alerting" : ""}`}
      role="region"
      aria-label="Focus session"
    >
      <div className="focusbar-progress" style={{ width: `${pct}%` }} aria-hidden />
      <div className="focusbar-inner">
        <span className={`focus-dot ${running ? "live" : ""}`} aria-hidden />
        <div className="grow">
          <div className="truncate" style={{ fontWeight: 550 }} title={s.taskTitle}>
            {compactTitle(s.taskTitle)}
          </div>
          <div className="xs muted truncate focus-status">
            {over ? (
              <strong className="focus-timeup">Time's up</strong>
            ) : running ? (
              "Focusing"
            ) : (
              "Paused"
            )}{" "}
            · planned {minutes(s.plannedMinutes)}
            {over && " · complete it, or keep going"}
          </div>
          <span className="sr-only" role="alert">
            {alerting ? `Time's up. ${minutes(s.plannedMinutes)} planned for ${s.taskTitle}.` : ""}
          </span>
        </div>
        <span className="focus-clock num" aria-live="off" aria-label={`Elapsed ${clock(elapsed)}`}>
          {clock(elapsed)}
        </span>
        {running ? (
          <Button size="sm" icon="pause" disabled={busy} onClick={() => run(() => api.pauseFocus())}>
            Pause
          </Button>
        ) : (
          <Button size="sm" icon="play" disabled={busy} onClick={() => run(() => api.resumeFocus())}>
            Resume
          </Button>
        )}
        <span className="focus-wide">
          <Button size="sm" disabled={busy} onClick={() => run(() => api.stopFocus(), "Stopped. The time is kept and the task stays open.")}>
            Stop
          </Button>
        </span>
        {task && (
          <Button size="sm" variant="primary" icon="check" onClick={() => complete(task)}>
            Complete
          </Button>
        )}
        <span className="focus-wide">
          <Button size="sm" variant="ghost" onClick={() => setConfirmAbandon(true)}>
            Abandon
          </Button>
        </span>
        {/* Narrow windows keep the task name readable: Stop and Abandon move into a menu (audit 2026-12-09). */}
        <span className="focus-narrow">
          <MoreMenu
            label="More session actions"
            items={[
              { label: "Stop (keep the time)", onSelect: () => void run(() => api.stopFocus(), "Stopped. The time is kept and the task stays open.") },
              { label: "Abandon…", danger: true, separatorBefore: true, onSelect: () => setConfirmAbandon(true) },
            ]}
          />
        </span>
      </div>
      {confirmAbandon && (
        <Confirm
          title="Abandon this session?"
          body="The timer stops and this session's time is not counted. Use Stop instead to keep the time."
          confirmLabel="Abandon session"
          danger
          onConfirm={() => run(() => api.abandonFocus())}
          onClose={() => setConfirmAbandon(false)}
        />
      )}
      {alerting && (
        <TimeUpPanel
          session={s}
          task={task}
          elapsed={elapsed}
          busy={busy}
          onChoose={choose}
          step={stepAlerting && step ? { minutes: step.stepMinutes, logged: step.logged, nextTitle: step.nextTitle } : null}
        />
      )}
    </div>
  );
}
