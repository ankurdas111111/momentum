import { useState } from "react";
import { EmptyState, ErrorState, PageSkeleton, Segmented } from "../../components/Display";
import { api } from "../../lib/api";
import { minutes, MODE_LABEL, shortDate } from "../../lib/format";
import { useQuery } from "../../lib/store";
import type { Analytics } from "../../lib/types";
import { ChartLegend, PlannedChart } from "./charts";
import { DsaSection } from "./DsaSection";
import { AreasTable, WeakSpots } from "./WeakSpots";
import { PlanHeadline, StrongAndWeak, TimeVsPlan, TrackDayChart, TrackTable } from "./PlanInsights";

const RANGES = [
  { value: "14", label: "14 days" },
  { value: "28", label: "28 days" },
  { value: "90", label: "90 days" },
];

function Kpi({ label, value, note, pct, tone }: { label: string; value: string; note: string; pct?: number; tone?: "good" | "warn" }) {
  return (
    <div className={`kpi ${tone ?? ""}`}>
      <div className="xs muted kpi-label">{label}</div>
      <div className="kpi-value num">{value}</div>
      {pct !== undefined && (
        <div className="kpi-bar" aria-hidden>
          <span style={{ width: `${Math.min(100, Math.round(pct * 100))}%` }} />
        </div>
      )}
      <div className="xs muted">{note}</div>
    </div>
  );
}

function Summary({ a }: { a: Analytics }) {
  const past = a.days.filter((d) => !d.isFuture).length || 1;
  const done = a.plannedMinutes > 0 ? a.completedMinutes / a.plannedMinutes : 0;
  const sessions = a.sessionsCompleted + a.sessionsAbandoned;
  const finished = sessions > 0 ? a.sessionsCompleted / sessions : 0;
  const tone = (r: number) => (r >= 0.8 ? "good" : r < 0.5 ? "warn" : undefined);
  return (
    <div className="kpi-grid">
      <Kpi label="Studied" value={minutes(a.completedMinutes)} note={`${Math.round(done * 100)}% of ${minutes(a.plannedMinutes)} planned`} pct={done} tone={tone(done)} />
      <Kpi label="Active days" value={`${a.activeDays} / ${past}`} note={`${a.missedDays} missed, came back ${a.recoveries}×`} pct={a.activeDays / past} tone={tone(a.activeDays / past)} />
      <Kpi label="Focus sessions finished" value={`${a.sessionsCompleted}`} note={sessions > 0 ? `${Math.round(finished * 100)}% finished, ${a.sessionsAbandoned} ended early` : "No sessions yet"} pct={sessions > 0 ? finished : undefined} tone={sessions > 0 ? tone(finished) : undefined} />
      {a.tracks.length > 0 ? (
        <Kpi
          label="Plan steps finished"
          value={`${a.tracks.reduce((s, t) => s + t.stepsDoneInRange, 0)}`}
          note={`In the last ${a.days.length} days`}
        />
      ) : (
        <Kpi label="Done on your own" value={`${a.independentAttempts}`} note="Solved or explained without help" />
      )}
    </div>
  );
}

function PlannedVsDone({ a }: { a: Analytics }) {
  const summary = `Minutes studied against minutes planned for each of the last ${a.days.length} days. ${a.completedMinutes} studied of ${a.plannedMinutes} planned, across ${a.activeDays} active days.`;
  return (
    <div className="panel panel-pad stack">
      <PlannedChart days={a.days} summary={summary} />
      <ChartLegend />
      <details className="data-details">
        <summary>Show the numbers</summary>
        <div className="table-wrap data-scroll">
          <table className="table">
            <caption className="sr-only">Planned and studied minutes per day</caption>
            <thead>
              <tr>
                <th scope="col">Date</th>
                <th scope="col">Planned</th>
                <th scope="col">Studied</th>
                <th scope="col">Mode</th>
              </tr>
            </thead>
            <tbody>
              {a.days.map((d) => (
                <tr key={d.date}>
                  <td>{shortDate(d.date)}</td>
                  <td className="num">{d.capacityMinutes ?? 0} min</td>
                  <td className="num">
                    {d.isFuture ? "Upcoming" : `${d.minutes} min`}
                    {d.metMinimum && " (minimum met)"}
                  </td>
                  <td>{d.mode ? MODE_LABEL[d.mode] : "None"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </div>
  );
}

function Section({ id, title, sub, children }: { id: string; title: string; sub?: string; children: React.ReactNode }) {
  return (
    <section aria-labelledby={id}>
      <h2 id={id} className="section-title">
        {title}
      </h2>
      {sub && <p className="small muted section-sub">{sub}</p>}
      {children}
    </section>
  );
}

export function Overview() {
  const [range, setRange] = useState("28");
  const { data: a, error, reload } = useQuery(() => api.getAnalytics(Number(range)), [range]);
  const progress = useQuery(() => api.getProgress());
  if (error && !a) return <ErrorState error={error} onRetry={reload} />;
  if (!a) return <PageSkeleton />;
  const days = Number(range);
  const hasPlan = a.tracks.length > 0;
  // The built-in topics and the problem log only matter once something was recorded there.
  const legacyData = a.evidence.some((e) => e.levels.slice(1).some((n) => n > 0)) || a.dsaPatterns.some((p) => p.problems > 0);

  const effort =
    a.days.length === 0 ? (
      <EmptyState title="Nothing to show yet">Once you plan and study, each day appears here.</EmptyState>
    ) : (
      <>
        <Summary a={a} />
        <PlannedVsDone a={a} />
      </>
    );

  return (
    <div className="stack" style={{ gap: "var(--space-6)" }}>
      <div className="an-toolbar">
        <span className="small muted">{hasPlan ? `Based on your plan and the last ${days} days.` : ""}</span>
        <Segmented label="Time range" value={range} options={RANGES} onChange={setRange} />
      </div>

      {hasPlan ? (
        <>
          <PlanHeadline a={a} p={progress.data} range={days} />
          <Section id="an-sw" title="Strong areas and what needs attention" sub="Judged per track from recorded time, finished steps and planned tasks. Open a row below to see the evidence.">
            <StrongAndWeak a={a} range={days} />
          </Section>
          <Section id="an-tracks" title="Every track">
            <TrackTable a={a} range={days} />
          </Section>
          <Section id="an-tvp" title="Where your time goes" sub="Each day's study by track, then your recent time per track next to how much of the remaining plan each track holds.">
            <div className="stack" style={{ gap: "var(--space-4)" }}>
              <div className="panel panel-pad">
                <TrackDayChart a={a} />
              </div>
              <TimeVsPlan a={a} range={days} />
            </div>
          </Section>
          <Section id="an-effort" title="Effort and consistency">
            <div className="stack" style={{ gap: "var(--space-4)" }}>
              {effort}
            </div>
          </Section>
          {legacyData && (
            <details className="data-details an-legacy">
              <summary>Built-in topics and DSA problem log</summary>
              <div className="stack" style={{ gap: "var(--space-6)", marginTop: "var(--space-4)" }}>
                <WeakSpots a={a} />
                <AreasTable readiness={a.readiness} evidence={a.evidence} />
                <DsaSection a={a} />
              </div>
            </details>
          )}
        </>
      ) : (
        <>
          <WeakSpots a={a} />
          {a.days.length > 0 && <Summary a={a} />}
          <AreasTable readiness={a.readiness} evidence={a.evidence} />
          <DsaSection a={a} />
          {a.days.length === 0 ? (
            <EmptyState title="Nothing to show yet">Once you plan and study, each day appears here.</EmptyState>
          ) : (
            <section aria-labelledby="an-chart">
              <h2 id="an-chart" className="section-title">
                Planned vs completed
              </h2>
              <PlannedVsDone a={a} />
            </section>
          )}
        </>
      )}
    </div>
  );
}
