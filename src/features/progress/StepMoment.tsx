import { useEffect, useState } from "react";
import { Icon } from "../../components/Icon";
import { confetti } from "../../lib/confetti";
import { TRACK_LABEL } from "../setup/PlanUpload";

export const STEP_DONE_EVENT = "momentum:step-done";
export interface StepDone {
  track: string;
  title: string;
  done: number;
  total: number;
  next: string | null;
}

const SHOW_MS = 2600;
/** When the last step moment started, so the day-won moment can wait for it to finish. */
export let lastStepMomentAt = 0;

/** The step-completion moment (research 2026-12-07, R5 + NN/g microinteractions): brief, purposeful, never
 *  blocking. Names the step, moves the track's bar from the old count to the new one, reveals what's next. */
export function StepMoment({ enabled }: { enabled: boolean }) {
  const [moment, setMoment] = useState<StepDone | null>(null);
  const [filled, setFilled] = useState(false);

  useEffect(() => {
    const on = (e: Event) => {
      const d = (e as CustomEvent<StepDone>).detail;
      if (!enabled || !d) return;
      lastStepMomentAt = Date.now();
      setFilled(false);
      setMoment(d);
      requestAnimationFrame(() => requestAnimationFrame(() => setFilled(true)));
      confetti(900);
    };
    window.addEventListener(STEP_DONE_EVENT, on);
    return () => window.removeEventListener(STEP_DONE_EVENT, on);
  }, [enabled]);

  useEffect(() => {
    if (!moment) return;
    const t = setTimeout(() => setMoment(null), SHOW_MS);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setMoment(null);
    window.addEventListener("keydown", esc);
    return () => {
      clearTimeout(t);
      window.removeEventListener("keydown", esc);
    };
  }, [moment]);

  if (!moment) return null;
  const label = TRACK_LABEL[moment.track] ?? moment.track;
  const pct = (n: number) => (moment.total > 0 ? Math.round((n / moment.total) * 100) : 0);
  const finishedTrack = moment.done >= moment.total;
  return (
    <div className={`step-moment cat-${moment.track}`} role="status" aria-live="polite" onClick={() => setMoment(null)}>
      <div className="step-moment-card">
        <span className="step-moment-check" aria-hidden>
          <Icon name="check" size={22} />
        </span>
        <span className="eyebrow">{finishedTrack ? `${label} plan complete` : `Step done · ${label}`}</span>
        <div className="step-moment-title">{moment.title}</div>
        <div className="step-moment-bar" aria-hidden>
          <span style={{ width: `${filled ? pct(moment.done) : pct(moment.done - 1)}%` }} />
        </div>
        <div className="xs muted num">
          {moment.done} of {moment.total} steps · {pct(moment.done)}%
        </div>
        {moment.next && !finishedTrack && <div className="small step-moment-next">Next up: {moment.next}</div>}
      </div>
    </div>
  );
}
