import { useEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { Icon, type IconName } from "../../components/Icon";
import { Ring } from "../../components/Ring";
import { clock, minutes } from "../../lib/format";
import type { ActiveSession, Task } from "../../lib/types";

export type TimeUpChoice = "complete" | "next" | "more10" | "more25" | "rest" | "break" | "stop";

type ChoiceDef = { key: TimeUpChoice; icon: IconName; label: string; hint: string; primary?: boolean };

const CHOICES: ChoiceDef[] = [
  { key: "complete", icon: "check", label: "Complete", hint: "Record what you did and how far you got.", primary: true },
  { key: "next", icon: "play", label: "Finish and start the next step", hint: "Marks this step done with one line of evidence, then times the next step." },
  { key: "more10", icon: "play", label: "Keep going, 10 min", hint: "Extra minutes earn double XP. Asks again in 10 minutes." },
  { key: "more25", icon: "play", label: "Keep going, 25 min", hint: "Extra minutes earn double XP. Asks again in 25 minutes." },
  { key: "break", icon: "pause", label: "Take a break", hint: "Pauses the timer. Resume when you're back." },
  { key: "stop", icon: "stop", label: "Stop for now", hint: "Keeps the time; the task stays open." },
];

/** The step's own estimate ran out before the block did: offer to carry on with the next step in the same
 *  time (owner request 2026-12-08). The day's total stays the same. */
function stepChoices(nextTitle: string | null, blockLeft: number): ChoiceDef[] {
  return [
    {
      key: "next",
      icon: "play",
      label: "Yes: finish and start the next step",
      hint: `${nextTitle ?? "The next step"} gets the ${minutes(blockLeft)} left in this block. One line of evidence first.`,
      primary: true,
    },
    { key: "more10", icon: "play", label: "Not yet: 10 more minutes on this step", hint: "Asks again in 10 minutes." },
    { key: "rest", icon: "play", label: "Stay on this step for the whole block", hint: "Asks again when the planned time is up." },
  ];
}

/** Time's up (owner request 2026-12-08): a large panel over the app that waits for a decision. It can't be
 *  dismissed by clicking outside or pressing Escape; every way out is a deliberate choice. */
export function TimeUpPanel({
  session,
  task,
  elapsed,
  onChoose,
  busy,
  step,
}: {
  session: ActiveSession;
  task: Task | undefined;
  elapsed: number;
  onChoose: (c: TimeUpChoice) => void;
  busy: boolean;
  /** Set when the step's estimate (not the block) is what ran out. */
  step?: { minutes: number; logged: number; nextTitle: string | null } | null;
}) {
  const panel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    panel.current?.querySelector<HTMLButtonElement>("button")?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        return;
      }
      if (e.key !== "Tab" || !panel.current) return;
      const items = [...panel.current.querySelectorAll<HTMLButtonElement>("button:not([disabled])")];
      const first = items[0];
      const last = items[items.length - 1];
      if (!first || !last) return;
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    };
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("keydown", onKey, true);
      opener?.focus?.();
    };
  }, []);

  const planned = session.plannedMinutes * 60;
  const over = Math.max(0, elapsed - planned);
  const hasNext = !!task?.planStepId;
  const choices = step
    ? stepChoices(step.nextTitle, Math.max(0, Math.floor((planned - elapsed) / 60)))
    : CHOICES.filter((c) => (c.key !== "complete" || task) && (c.key !== "next" || hasNext) && c.key !== "rest");
  return createPortal(
    <div className="timeup-backdrop">
      <div
        ref={panel}
        className={`timeup-panel cat-${task?.category ?? "other"}`}
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="timeup-title"
        aria-describedby="timeup-desc"
      >
        <div className="timeup-head">
          <div className="timeup-ring">
            <Ring value={planned} max={planned} size={168} stroke={12} />
            <div className="timeup-ring-center">
              <span className="timeup-clock num">{clock(elapsed)}</span>
              <span className="xs muted num">{step ? "step time done" : over > 0 ? `${minutes(Math.floor(over / 60))} over` : "planned time done"}</span>
            </div>
          </div>
          <div className="grow">
            <span className="eyebrow">
              {step ? `Step time reached · ${minutes(step.minutes)} planned for this step` : `Time's up · ${minutes(session.plannedMinutes)} planned`}
            </span>
            <h2 id="timeup-title" className="timeup-title">
              {session.taskTitle}
            </h2>
            <p id="timeup-desc" className="muted">
              {step
                ? `You've put ${minutes(step.logged)} into this step. Done with it? Carry on with the next step in the same block; today's total stays the same.`
                : "Choose what happens next. The timer keeps running until you decide."}
            </p>
          </div>
        </div>
        <div className="timeup-choices">
          {choices.map((c) => (
            <button
              key={c.key}
              type="button"
              className={`timeup-choice ${c.primary ? "is-primary" : ""}`}
              disabled={busy}
              onClick={() => onChoose(c.key)}
            >
              <Icon name={c.icon} size={20} />
              <span className="grow">
                <span className="timeup-choice-label">{c.label}</span>
                <span className="timeup-choice-hint">{c.hint}</span>
              </span>
            </button>
          ))}
        </div>
      </div>
    </div>,
    document.body,
  );
}
