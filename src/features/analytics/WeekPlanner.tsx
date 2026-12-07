import { useState } from "react";
import { useApp } from "../../app/nav";
import { Button } from "../../components/Button";
import { Segmented } from "../../components/Display";
import { api } from "../../lib/api";
import { longDate } from "../../lib/format";
import { useAction } from "../../lib/store";
import type { DayStat, StudyMode } from "../../lib/types";

// Same names and order as the sidebar's day switch (Low / Normal / High). High adds an extra task on
// the day itself, so it is chosen from the sidebar on that day, not planned ahead.
const SIZES: { value: StudyMode; label: string }[] = [
  { value: "reduced", label: "Low" },
  { value: "full", label: "Normal" },
];
const sizeOf = (m: StudyMode | null | undefined): StudyMode => (m === "full" || !m ? "full" : "reduced");

export function WeekPlanner({ days }: { days: DayStat[] }) {
  const { go } = useApp();
  const { run } = useAction();
  // Show the chosen mode immediately; dropped again if the save fails.
  const [pending, setPending] = useState<Record<string, StudyMode>>({});

  const choose = async (date: string, mode: StudyMode) => {
    setPending((p) => ({ ...p, [date]: mode }));
    const ok = await run(async () => {
      await api.setDayMode(date, mode);
      return true;
    }, `${mode === "full" ? "Normal" : "Low"} day planned.`);
    if (!ok) {
      setPending((p) => {
        const { [date]: _dropped, ...rest } = p;
        return rest;
      });
    }
  };

  return (
    <section aria-labelledby="wr-plan">
      <h2 id="wr-plan" className="section-title">
        Next week
      </h2>
      <div className="panel panel-pad">
        <p className="small muted" style={{ marginBottom: "var(--space-3)" }}>
          Pick how full each day should be. Tasks are generated on the day from your schedule template; choose High on the day from the
          sidebar if you have extra time.
        </p>
        {days.map((d) => (
          <div key={d.date} className="planner-row">
            <span style={{ fontWeight: 550 }}>{longDate(d.date)}</span>
            <Segmented
              label={`Day size for ${longDate(d.date)}`}
              value={pending[d.date] ?? sizeOf(d.mode)}
              options={SIZES}
              onChange={(m) => void choose(d.date, m)}
            />
          </div>
        ))}
        <div style={{ marginTop: "var(--space-3)" }}>
          <Button variant="ghost" icon="arrowRight" onClick={() => go("settings", { tab: "schedule" })}>
            Edit schedule template
          </Button>
        </div>
      </div>
    </section>
  );
}
