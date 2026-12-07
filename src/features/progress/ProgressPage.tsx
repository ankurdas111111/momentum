import { useApp } from "../../app/nav";
import { useState } from "react";
import { Button } from "../../components/Button";
import { ErrorState, PageSkeleton, Progress } from "../../components/Display";
import { api } from "../../lib/api";
import { minutes } from "../../lib/format";
import { useAction, useQuery } from "../../lib/store";
import { useCountUp } from "../../hooks/useCountUp";
import { PlanSetupDialog } from "../setup/PlanSetupDialog";
import { hours, paceSentence, QuestList, QuoteLine, shortDate, STATUS_LABEL, XpBar } from "./widgets";
import "./progress.css";

function Stat({ value, format = String, unit, label, tone }: { value: number; format?: (n: number) => string; unit?: string; label: string; tone?: string }) {
  const shown = useCountUp(value);
  return (
    <div className={`stat-tile ${tone ?? ""}`}>
      <div>
        <span className="stat-value num">{format(shown)}</span>
        {unit && <span className="muted small"> {unit}</span>}
      </div>
      <div className="xs muted">{label}</div>
    </div>
  );
}

function XpTotal({ xp }: { xp: number }) {
  return <>{useCountUp(xp, 900).toLocaleString()}</>;
}

/** Whole percent; a started plan under 1% reads "<1%" rather than 0%. */
function percent(value: number, max: number): string {
  if (max <= 0) return "0%";
  const pct = (value / max) * 100;
  return pct > 0 && pct < 1 ? "<1%" : `${Math.round(pct)}%`;
}

export default function ProgressPage() {
  const { data: p, error, reload } = useQuery(() => api.getProgress());
  const { run, busy } = useAction();
  const { go } = useApp();
  const [editing, setEditing] = useState(false);
  const [date, setDate] = useState("");
  const [setup, setSetup] = useState(false);
  if (error && !p) return <ErrorState error={error} onRetry={reload} />;
  if (!p) return <PageSkeleton />;

  const donePlan = p.planMinutes - p.remainingMinutes;
  const pace = p.requiredPerDay === 0 ? undefined : p.avgLast7 >= p.requiredPerDay ? "good" : p.avgLast7 > 0 ? "warn" : "";

  return (
    <>
      <header className="page-head">
        <div>
          <h1 className="page-title">Progress</h1>
          <p className="page-sub">
            Target: {shortDate(p.targetDate)}
            {!editing && (
              <button
                className="link-btn"
                style={{ marginLeft: 8 }}
                onClick={() => {
                  setDate(p.targetDate);
                  setEditing(true);
                }}
              >
                Change
              </button>
            )}
          </p>
          {editing && (
            <form
              className="row"
              style={{ marginTop: 8 }}
              onSubmit={async (e) => {
                e.preventDefault();
                const ok = await run(() => api.setTargetDate(date), "Target date saved.");
                if (ok !== undefined) setEditing(false);
              }}
            >
              <input className="input" type="date" value={date} min={p.today} onChange={(e) => setDate(e.target.value)} aria-label="Target date" />
              <Button type="submit" size="sm" variant="primary" disabled={busy || !date}>
                Save
              </Button>
              <Button size="sm" variant="ghost" onClick={() => setEditing(false)}>
                Cancel
              </Button>
            </form>
          )}
        </div>
      </header>

      <section className={`panel progress-hero stagger status-${p.status}`} aria-label="Countdown">
        <div className="row" style={{ justifyContent: "space-between", flexWrap: "wrap" }}>
          <span className="countdown-pill small">{STATUS_LABEL[p.status] ?? p.status}</span>
          {p.status === "no_plan" && (
            <Button size="sm" variant="primary" onClick={() => setSetup(true)}>
              Upload plan
            </Button>
          )}
        </div>
        <div className="stat-grid">
          <Stat value={p.daysLeft} unit="days" label={`left until ${shortDate(p.targetDate)}`} />
          <Stat value={Math.round(p.remainingMinutes / 60)} unit="h" label="of your plan left" />
          <Stat value={p.requiredPerDay} format={minutes} label="needed per day" />
          <Stat value={p.avgLast7} format={minutes} label="your pace (last 7 days)" tone={pace} />
        </div>
        <p className="progress-sentence">{paceSentence(p)}</p>
        {p.planMinutes > 0 && (
          <div>
            <div className="row xs muted" style={{ justifyContent: "space-between", marginBottom: 6 }}>
              <span>Plan done</span>
              <span className="num">
                {hours(donePlan)} of {hours(p.planMinutes)} · <strong>{percent(donePlan, p.planMinutes)}</strong>
              </span>
            </div>
            <Progress value={donePlan} max={p.planMinutes} label="Plan hours done" />
          </div>
        )}
        {p.unestimatedSteps > 0 && (
          <p className="xs muted" style={{ marginTop: 8 }}>
            {p.unestimatedSteps} steps have no time estimate and aren't counted. Add total_minutes to them in your CSV.
          </p>
        )}
      </section>

      <div className="progress-grid stagger">
        <section className="panel progress-card" aria-label="Level">
          <div className="row" style={{ gap: 14 }}>
            <span className="level-num big num" aria-hidden>
              {p.level.level}
            </span>
            <div className="grow">
              <div style={{ fontWeight: 650, fontSize: "var(--text-md)" }}>
                Level {p.level.level} · {p.level.title}
              </div>
              <div className="xs muted num">
                <XpTotal xp={p.level.xp} /> XP in total
              </div>
            </div>
          </div>
          <div style={{ marginTop: 12 }}>
            <XpBar level={p.level} />
          </div>
          <ul className="xp-rules xs muted">
            <li>1 XP per minute studied, 2 XP per minute past a session's planned time</li>
            <li>+50 XP per finished task</li>
            <li>+150 XP per finished plan step</li>
            <li>+20 XP for every day you hit your minimum</li>
          </ul>
        </section>

        <section className="panel progress-card" aria-label="Today's quests">
          <QuestList quests={p.quests} />
        </section>
      </div>

      {p.tracks.length > 0 && (
        <section className="panel progress-card" aria-label="Tracks" style={{ marginTop: 16 }}>
          <div className="row" style={{ justifyContent: "space-between", marginBottom: 10 }}>
            <span className="eyebrow-plain">Tracks</span>
            <button type="button" className="link-btn xs" onClick={() => go("analytics")}>
              Strong and weak areas in Analytics
            </button>
          </div>
          <ul className="track-bars">
            {p.tracks.map((t) => (
              <li key={t.track}>
                <div className="row" style={{ justifyContent: "space-between" }}>
                  <span className="small" style={{ fontWeight: 600 }}>
                    {t.label}
                  </span>
                  <span className="xs muted num">
                    {t.stepsDone} of {t.stepsTotal} steps · {t.remainingMinutes > 0 ? `${hours(t.remainingMinutes)} left` : "done"}
                  </span>
                </div>
                <Progress value={t.stepsDone} max={t.stepsTotal} label={`${t.label} steps done`} />
              </li>
            ))}
          </ul>
        </section>
      )}

      <section className="panel progress-card" style={{ marginTop: 16 }}>
        <QuoteLine date={p.today} />
      </section>

      {setup && <PlanSetupDialog onClose={() => setSetup(false)} />}
    </>
  );
}
