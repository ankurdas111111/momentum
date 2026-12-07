import { Segmented } from "../../components/Display";
import { api } from "../../lib/api";
import { useAction, useQuery } from "../../lib/store";
import type { DayLevel, TodayView } from "../../lib/types";

const LEVELS: { value: DayLevel; label: string }[] = [
  { value: "low", label: "Low" },
  { value: "normal", label: "Normal" },
  { value: "high", label: "High" },
];

export const LEVEL_DONE: Record<DayLevel, string> = {
  minimum: "Minimum day.",
  low: "Low day: no workday task, the time goes to your night blocks. Work already done still counts.",
  normal: "Normal day. Work already done still counts; the rest now fits.",
  high: "High day: extra time added. Nice.",
};

// Minimum is no longer offered; an older Minimum day shows as Low.
const levelOf = (v: TodayView): DayLevel => (v.highDay ? "high" : v.mode === "full" ? "normal" : "low");

/** Today's Low / Normal / High, in the sidebar so it's one click away from any page. */
export function DayLevelSwitch() {
  const { data: view } = useQuery(() => api.getToday());
  const { run, busy } = useAction();
  if (!view) return null;
  return (
    <div className="day-switch">
      <div className="day-switch-label">Today</div>
      <Segmented label="How much today" value={levelOf(view)} options={LEVELS} onChange={(l) => {
          // Same size again, or a change still saving: nothing to do (review 2026-12-08).
          if (busy || l === levelOf(view)) return;
          void run(() => api.setDayLevel(view.date, l), LEVEL_DONE[l]);
        }} />
    </div>
  );
}
