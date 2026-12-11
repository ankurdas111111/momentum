import { useEffect, useState } from "react";
import { Button } from "../../components/Button";
import { Badge, ErrorState, PageSkeleton, Progress, StatLine } from "../../components/Display";
import { api } from "../../lib/api";
import { addDays, CATEGORY_LABEL, minutes, plural, shortDate } from "../../lib/format";
import { useQuery } from "../../lib/store";
import type { Analytics, MyPlanView, WeekReview } from "../../lib/types";
import { TRACK_LABEL } from "../setup/PlanUpload";
import { HBar } from "./charts";
import { ReadinessPanel } from "./ReadinessPanel";
import { ReflectionForm } from "./ReflectionForm";
import { WeekPlanner } from "./WeekPlanner";

const categoryLabel = (c: string) => (CATEGORY_LABEL as Record<string, string>)[c] ?? c;

function Numbers({ r }: { r: WeekReview }) {
  return (
    <div className="panel panel-pad stat-grid">
      <StatLine label="Studied" value={minutes(r.actualMinutes)} hint={`of ${minutes(r.plannedMinutes)} planned`} />
      <StatLine label="Active days" value={r.activeDays} />
      <StatLine label="Sessions completed" value={r.sessionsCompleted} />
      <StatLine label="Tasks done" value={r.tasksDone} />
      <StatLine label="Planned but not done" value={r.tasksMissed} />
      <StatLine label="Progress steps" value={r.progressSteps} hint={`${r.independentSteps} independent`} />
      <StatLine label="Revisions done" value={r.revisionsDone} hint={`${r.revisionsDue} due`} />
    </div>
  );
}

function Details({ r, plan }: { r: WeekReview; plan: MyPlanView | null }) {
  const top = Math.max(0, ...r.topics.map((t) => t.minutes));
  return (
    <div className="review-grid">
      <div className="panel panel-pad">
        <div className="small muted" style={{ fontWeight: 600, marginBottom: "var(--space-2)" }}>
          Where the time went
        </div>
        {r.topics.length === 0 ? (
          <p className="small muted">No study time recorded this week.</p>
        ) : (
          r.topics.map((t) => <HBar key={t.category} label={categoryLabel(t.category)} value={t.minutes} max={top} />)
        )}
      </div>
      <div className="panel panel-pad stack">
        <div>
          <div className="small muted" style={{ fontWeight: 600, marginBottom: "var(--space-2)" }}>
            Weakest patterns
          </div>
          {r.weakest.length === 0 ? (
            <p className="small muted">Nothing stands out this week.</p>
          ) : (
            <ul className="plain-list">
              {r.weakest.map((w) => (
                <li key={w}>{w}</li>
              ))}
            </ul>
          )}
        </div>
        {plan && plan.tracks.length > 0 ? (
          <div>
            <div className="small muted" style={{ fontWeight: 600, marginBottom: "var(--space-2)" }}>
              Your plan now
            </div>
            {plan.tracks.map((t) => (
              <div key={t.track} className="milestone-row">
                <div className="spread">
                  <span className="small" style={{ fontWeight: 600 }}>
                    {TRACK_LABEL[t.track] ?? t.track}
                  </span>
                  <span className="xs muted num">
                    {t.done} of {t.total} steps
                  </span>
                </div>
                <Progress value={t.done} max={t.total} label={`${TRACK_LABEL[t.track] ?? t.track}: ${t.done} of ${t.total} steps done`} />
                {t.current && <div className="xs muted truncate">Next: {t.current}</div>}
              </div>
            ))}
          </div>
        ) : (
        <div>
          <div className="small muted" style={{ fontWeight: 600, marginBottom: "var(--space-2)" }}>
            Upcoming milestones
          </div>
          {r.upcomingMilestones.length === 0 ? (
            <p className="small muted">No milestones coming up.</p>
          ) : (
            r.upcomingMilestones.map((m) => (
              <div key={m.id} className="milestone-row">
                <div className="spread">
                  <span className="small" style={{ fontWeight: 600 }}>
                    {m.title}
                  </span>
                  <span className="xs muted num">
                    {m.itemsMet} of {m.itemsTotal} at target
                  </span>
                </div>
                <Progress value={m.itemsMet} max={m.itemsTotal} label={`${m.title}: ${m.itemsMet} of ${m.itemsTotal} items at target`} />
              </div>
            ))
          )}
        </div>
        )}
      </div>
    </div>
  );
}

/** With an uploaded plan, suggestions come from the per-track plan insights, not the built-in curriculum (audit 2026-12-07). */
function planSuggestions(a: Analytics): string[] {
  const weak = a.tracks.filter((t) => t.verdict === "weak").map((t) => `${t.label}: ${t.concerns[0]} ${t.next}`);
  if (weak.length > 0) return weak;
  const going = a.tracks.find((t) => t.currentStep && t.verdict !== "not_started");
  return going ? [`No track needs attention. Next up in ${going.label}: ${going.currentStep}.`] : [];
}

export function WeeklyReview() {
  const [anchor, setAnchor] = useState<string | undefined>(undefined);
  const [thisWeek, setThisWeek] = useState<string | undefined>(undefined);
  const { data: r, error, reload } = useQuery(() => api.getWeekReview(anchor), [anchor]);
  const plan = useQuery(() => api.getMyPlan());
  const insights = useQuery(() => api.getAnalytics(7));
  const hasPlan = (plan.data?.tracks.length ?? 0) > 0;

  // The first load (no anchor) is the current week; remember it to bound forward navigation.
  useEffect(() => {
    if (r && anchor === undefined && thisWeek === undefined) setThisWeek(r.weekStart);
  }, [r, anchor, thisWeek]);

  if (error && !r) return <ErrorState error={error} onRetry={reload} />;
  if (!r) return <PageSkeleton />;

  const next = addDays(r.weekStart, 7);
  const canNext = thisWeek !== undefined && next <= addDays(thisWeek, 7);
  const isCurrent = r.weekStart === thisWeek;

  return (
    <div className="stack" style={{ gap: "var(--space-6)" }}>
      <div className="an-toolbar">
        <div className="week-nav">
          <Button icon="back" aria-label="Previous week" onClick={() => setAnchor((a) => addDays(a ?? r.weekStart, -7))} />
          <span className="week-label" aria-live="polite">
            {shortDate(r.weekStart)} to {shortDate(r.weekEnd)}
          </span>
          <Button icon="chevronRight" aria-label="Next week" disabled={!canNext} onClick={() => setAnchor(next)} />
          {isCurrent ? <Badge tone="accent">This week</Badge> : <Button onClick={() => setAnchor(undefined)}>This week</Button>}
        </div>
        <p className="muted small">
          {plural(r.tasksDone, "task")} done · {minutes(r.actualMinutes)} studied
        </p>
      </div>

      {/* The weekly check-in starts here: ratings are about now, so only on the current week. */}
      {isCurrent && <ReadinessPanel />}
      <Numbers r={r} />
      <Details r={r} plan={plan.data ?? null} />

      <section aria-labelledby="wr-suggest">
        <h2 id="wr-suggest" className="section-title">
          Suggestions
        </h2>
        <div className="panel panel-pad">
          {(hasPlan && insights.data ? planSuggestions(insights.data) : r.suggestions).length === 0 ? (
            <p className="small muted">No suggestions this week. Keep going as you are.</p>
          ) : (
            <ul className="plain-list">
              {(hasPlan && insights.data ? planSuggestions(insights.data) : r.suggestions).map((s) => (
                <li key={s}>{s}</li>
              ))}
            </ul>
          )}
        </div>
      </section>

      <ReflectionForm key={r.weekStart} review={r} />
      <WeekPlanner days={r.nextWeek} />
    </div>
  );
}
