import { Segmented } from "../../components/Display";
import { api } from "../../lib/api";
import { useAction, useQuery } from "../../lib/store";
import type { DayLevel, TodayView } from "../../lib/types";

// Light / Steady / Bonus (owner feedback 2026-12-11): Steady is the day's full win; Bonus is never owed, so it
// is offered only once Steady is done (on the won-day card) and appears here just to be taken back.
const LEVELS: { value: DayLevel; label: string }[] = [
  { value: "low", label: "Light" },
  { value: "normal", label: "Steady" },
];
const WITH_BONUS: { value: DayLevel; label: string }[] = [...LEVELS, { value: "high", label: "Bonus" }];

export const LEVEL_DONE: Record<DayLevel, string> = {
  rest: "Rest day. Get well; your streak is safe.",
  minimum: "25 easy minutes. Stop whenever you like.",
  low: "Light day: just tonight's study, the easy way. Re-solve something familiar or read with small examples. It still counts.",
  normal: "Steady day. This is the whole win; work already done still counts.",
  high: "Bonus round added. Only while the energy lasts; stopping early is fine.",
};

// Minimum is no longer offered; an older Minimum day shows as Low.
const levelOf = (v: TodayView): DayLevel => (v.highDay ? "high" : v.mode === "full" ? "normal" : "low");

/** Today's Light / Steady (and Bonus once taken), in the sidebar so it's one click away from any page. */
export function DayLevelSwitch() {
  const { data: view } = useQuery(() => api.getToday());
  const { run, busy } = useAction();
  if (!view) return null;
  if (view.restDay) {
    return (
      <div className="day-switch" data-level="rest">
        <div className="day-switch-label">Today</div>
        <div className="day-switch-rest small">{view.dayOff ? "Day off" : "Rest day"}</div>
        <button className="link-btn xs day-switch-alt" disabled={busy} onClick={() => run(() => api.setDayLevel(view.date, "low"), LEVEL_DONE.low)}>
          {view.dayOff ? "Study a Light day instead" : "Back to a Light day"}
        </button>
      </div>
    );
  }
  return (
    <div className="day-switch" data-level={levelOf(view)}>
      <div className="day-switch-label">Today</div>
      <Segmented label="How much today" value={levelOf(view)} options={view.highDay ? WITH_BONUS : LEVELS} onChange={(l) => {
          // Same size again, or a change still saving: nothing to do (review 2026-12-08).
          if (busy || l === levelOf(view)) return;
          void run(() => api.setDayLevel(view.date, l), LEVEL_DONE[l]);
        }} />
      {/* Sick or worn out (owner request 2026-12-11): no tasks, the streak holds. */}
      <button className="link-btn xs day-switch-alt" disabled={busy} onClick={() => run(() => api.setDayLevel(view.date, "rest"), LEVEL_DONE.rest)}>
        Unwell? Take a rest day
      </button>
    </div>
  );
}
