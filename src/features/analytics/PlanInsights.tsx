import { useState } from "react";
import { useApp } from "../../app/nav";
import { Badge } from "../../components/Display";
import { Button } from "../../components/Button";
import { Icon } from "../../components/Icon";
import { minutes, plural, shortDate } from "../../lib/format";
import type { Analytics, ProgressView, TrackInsight } from "../../lib/types";

/** Weakest first, then the rest; tracks the plan hasn't reached yet and finished ones last. */
const ORDER: Record<string, number> = { weak: 0, steady: 1, early: 2, strong: 3, not_started: 4, finished: 5 };
const STATUS: Record<string, { label: string; tone: "warn" | "success" | "neutral" | "accent" }> = {
  weak: { label: "Needs attention", tone: "warn" },
  steady: { label: "Steady", tone: "neutral" },
  early: { label: "Too early to tell", tone: "neutral" },
  strong: { label: "Strong", tone: "success" },
  not_started: { label: "Not started", tone: "neutral" },
  finished: { label: "Finished", tone: "accent" },
};
/** Projections and trends wait for this many active days (a couple of days can't show a pace). */
const MIN_ACTIVE_DAYS = 7;

const pct = (n: number, d: number) => (d > 0 ? Math.round((n / d) * 100) : 0);
const left = (t: TrackInsight) => Math.max(0, t.planMinutes - t.donePlanMinutes);

/** "40 min under" / "1 h over": recorded time on finished steps against their estimates. */
function variance(t: TrackInsight): string | null {
  if (t.measuredSteps === 0 || t.measuredEstimate === 0) return null;
  const diff = t.measuredSpent - t.measuredEstimate;
  if (Math.abs(diff) < 5) return "On estimate";
  return `${minutes(Math.abs(diff))} ${diff > 0 ? "over" : "under"}`;
}

function ago(days: number): string {
  return days <= 0 ? "Today" : days === 1 ? "Yesterday" : `${days} days ago`;
}

function goFor(track: string): "dsa" | "plan" {
  return track === "dsa" ? "dsa" : "plan";
}

/** One sentence and three figures: how much of the plan is done, recent time, and where the pace leads. */
export function PlanHeadline({ a, p, range }: { a: Analytics; p: ProgressView | undefined; range: number }) {
  const total = a.tracks.reduce((s, t) => s + t.planMinutes, 0);
  const done = a.tracks.reduce((s, t) => s + t.donePlanMinutes, 0);
  const steps = a.tracks.reduce((s, t) => s + t.stepsTotal, 0);
  const stepsDone = a.tracks.reduce((s, t) => s + t.stepsDone, 0);
  const studied = a.tracks.reduce((s, t) => s + t.studiedInRange, 0);
  const enough = a.activeDays >= MIN_ACTIVE_DAYS;
  const projection = !p
    ? null
    : p.status === "finished"
      ? { value: "Done", note: "Every step is finished." }
      : !enough
        ? { value: "Not yet", note: `Appears after ${MIN_ACTIVE_DAYS} active days (${plural(a.activeDays, "day")} so far).` }
        : p.projectedFinish
          ? {
              value: shortDate(p.projectedFinish),
              note:
                p.projectedFinish > p.targetDate
                  ? `At your 7-day pace (${minutes(p.avgLast7)} a day). Reaching ${shortDate(p.targetDate)} needs about ${minutes(p.requiredPerDay)} a day.`
                  : `At your 7-day pace (${minutes(p.avgLast7)} a day), ahead of your ${shortDate(p.targetDate)} target.`,
            }
          : { value: "Paused", note: "No study in the last 7 days to project from." };
  return (
    <div className="panel panel-pad plan-headline">
      <p className="plan-sentence">
        You've finished <strong className="num">{pct(done, total)}%</strong> of your plan ({stepsDone} of {steps} steps) and studied{" "}
        <strong className="num">{minutes(studied)}</strong> of plan work in the last {range} days.
      </p>
      <div className="plan-figures">
        <div>
          <div className="xs muted">Plan done</div>
          <div className="kpi-value num">{pct(done, total)}%</div>
          <div className="xs muted num">
            {minutes(done)} of {minutes(total)} estimated
          </div>
        </div>
        <div>
          <div className="xs muted">Studied, last {range} days</div>
          <div className="kpi-value num">{minutes(studied)}</div>
          <div className="xs muted">
            on {plural(a.activeDays, "day")} of {a.days.filter((d) => !d.isFuture).length}
          </div>
        </div>
        {projection && (
          <div>
            <div className="xs muted">Projected finish</div>
            <div className="kpi-value num">{projection.value}</div>
            <div className="xs muted">{projection.note}</div>
          </div>
        )}
      </div>
    </div>
  );
}

/** Strong areas and the ones that need attention, each with its main reason and one next step. */
export function StrongAndWeak({ a, range }: { a: Analytics; range: number }) {
  const { go } = useApp();
  const weak = a.tracks.filter((t) => t.verdict === "weak");
  const strong = a.tracks.filter((t) => t.verdict === "strong");
  if (weak.length === 0 && strong.length === 0) {
    return (
      <div className="panel panel-pad sw-empty">
        <Icon name="clock" />
        <div className="small">
          <strong>Not enough history yet to call strong or weak areas.</strong>{" "}
          <span className="muted">
            A track is judged once it has about 1.5 hours planned in the last {range} days or two finished steps with recorded time. Until then the
            table below shows the raw facts.
          </span>
        </div>
      </div>
    );
  }
  return (
    <div className="sw-grid">
      <section className="panel panel-pad sw-col" aria-labelledby="sw-weak">
        <h3 id="sw-weak" className="sw-head">
          <span className="sw-dot warn" aria-hidden /> Needs attention
        </h3>
        {weak.length === 0 ? (
          <p className="small muted">Nothing right now. Every track with enough data is on course.</p>
        ) : (
          <ul className="sw-list">
            {weak.map((t) => (
              <li key={t.track}>
                <div className="sw-title">{t.label}</div>
                <div className="small">{t.concerns[0]}</div>
                <div className="xs muted">{t.next}</div>
                <Button size="sm" variant="ghost" icon="arrowRight" onClick={() => go(goFor(t.track))}>
                  Open {t.track === "dsa" ? "DSA" : "My plan"}
                </Button>
              </li>
            ))}
          </ul>
        )}
      </section>
      <section className="panel panel-pad sw-col" aria-labelledby="sw-strong">
        <h3 id="sw-strong" className="sw-head">
          <span className="sw-dot good" aria-hidden /> Strong
        </h3>
        {strong.length === 0 ? (
          <p className="small muted">No track stands out yet. Finishing steps at or under their estimate is what shows here.</p>
        ) : (
          <ul className="sw-list">
            {strong.map((t) => (
              <li key={t.track}>
                <div className="sw-title">{t.label}</div>
                <div className="small">{t.strengths[0]}</div>
                {t.strengths.length > 1 && <div className="xs muted">{t.strengths.slice(1).join(" ")}</div>}
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

function Bar({ value, max, tone }: { value: number; max: number; tone?: "plan" }) {
  return (
    <span className={`mini-bar ${tone ?? ""}`} aria-hidden>
      <span style={{ width: `${Math.min(100, pct(value, max))}%` }} />
    </span>
  );
}

function TrackDetail({ t, range }: { t: TrackInsight; range: number }) {
  const { go } = useApp();
  return (
    <div className="track-detail">
      <div className="track-detail-grid">
        <div>
          <div className="xs muted">Why this status</div>
          {t.concerns.length + t.strengths.length === 0 ? (
            <p className="small muted">No strong signal either way in the last {range} days.</p>
          ) : (
            <ul className="reason-list small">
              {t.concerns.map((c) => (
                <li key={c} className="concern">
                  {c}
                </li>
              ))}
              {t.strengths.map((c) => (
                <li key={c} className="strength">
                  {c}
                </li>
              ))}
            </ul>
          )}
        </div>
        <div>
          <div className="xs muted">Follow-through, last {range} days</div>
          <p className="small num">
            {t.tasksPlanned === 0
              ? "No tasks planned for it yet."
              : `Planned ${t.tasksPlanned} · done ${t.tasksDone} · skipped ${t.tasksSkipped} · not done ${t.tasksPlanned - t.tasksDone - t.tasksSkipped}`}
          </p>
          <p className="small num">
            {minutes(t.studiedInRange)} studied of {minutes(t.plannedInRange)} planned
          </p>
        </div>
        <div>
          <div className="xs muted">Current step</div>
          {t.currentStep ? (
            <>
              <p className="small">{t.currentStep}</p>
              <p className="xs muted num">
                {minutes(t.currentSpent)} so far{t.currentEstimate ? ` of ${minutes(t.currentEstimate)} estimated` : ""}
              </p>
            </>
          ) : (
            <p className="small muted">All steps done.</p>
          )}
        </div>
      </div>
      <div className="row" style={{ marginTop: 10 }}>
        <span className="small grow">{t.next}</span>
        <Button size="sm" icon="arrowRight" onClick={() => go(goFor(t.track))}>
          Open {t.track === "dsa" ? "DSA" : "My plan"}
        </Button>
      </div>
    </div>
  );
}

/** Every track side by side: status, progress, time against the estimate, and recency. Click a row for the reasons. */
export function TrackTable({ a, range }: { a: Analytics; range: number }) {
  const [open, setOpen] = useState<string | null>(null);
  const rows = [...a.tracks].sort((x, y) => (ORDER[x.verdict] ?? 1) - (ORDER[y.verdict] ?? 1) || y.planMinutes - x.planMinutes);
  return (
    <div className="panel table-wrap">
      <table className="table track-table">
        <caption className="sr-only">Plan tracks with status, progress, time against estimate and when each was last studied</caption>
        <thead>
          <tr>
            <th scope="col">Track</th>
            <th scope="col">Status</th>
            <th scope="col">Steps done</th>
            <th scope="col">Finished steps vs estimate</th>
            <th scope="col" className="num-col">
              Last {range} days
            </th>
            <th scope="col">Last studied</th>
            <th scope="col">
              <span className="sr-only">Details</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {rows.map((t) => {
            const s = STATUS[t.verdict] ?? { label: "Steady", tone: "neutral" as const };
            const isOpen = open === t.track;
            const v = variance(t);
            const over = (t.estimateRatio ?? 0) >= 1.3 && t.measuredSteps >= 2;
            return [
              <tr key={t.track} className={`track-row ${isOpen ? "open" : ""}`} onClick={() => setOpen(isOpen ? null : t.track)}>
                <th scope="row">{t.label}</th>
                <td>
                  <Badge tone={s.tone}>{s.label}</Badge>
                </td>
                <td>
                  <div className="cell-bar">
                    <Bar value={t.stepsDone} max={t.stepsTotal} />
                    <span className="num small">
                      {t.stepsDone}/{t.stepsTotal} · {pct(t.stepsDone, t.stepsTotal)}%
                    </span>
                  </div>
                </td>
                <td className="small num">
                  {v === null ? <span className="faint">No finished step timed yet</span> : <span className={over ? "warn-text" : ""}>{v}</span>}
                  {t.measuredSteps > 0 && <span className="xs muted"> · {plural(t.measuredSteps, "step")}</span>}
                </td>
                <td className="num-col small num">{t.studiedInRange > 0 ? minutes(t.studiedInRange) : <span className="faint">0</span>}</td>
                <td className="small">{t.daysSince === null ? <span className="faint">Never</span> : <span className={t.daysSince >= 4 && t.verdict !== "finished" ? "warn-text" : ""}>{ago(t.daysSince)}</span>}</td>
                <td>
                  <button
                    type="button"
                    className="btn btn-ghost btn-sm icon-btn"
                    aria-expanded={isOpen}
                    aria-label={`${isOpen ? "Hide" : "Show"} details for ${t.label}`}
                    onClick={(e) => {
                      e.stopPropagation();
                      setOpen(isOpen ? null : t.track);
                    }}
                  >
                    <Icon name={isOpen ? "chevronDown" : "chevronRight"} size={14} />
                  </button>
                </td>
              </tr>,
              isOpen && (
                <tr key={`${t.track}-detail`} className="track-detail-row">
                  <td colSpan={7}>
                    <TrackDetail t={t} range={range} />
                  </td>
                </tr>
              ),
            ];
          })}
        </tbody>
      </table>
    </div>
  );
}

/** Where the last N days of study went against where the remaining plan needs time. */
export function TimeVsPlan({ a, range }: { a: Analytics; range: number }) {
  const studied = a.tracks.reduce((s, t) => s + t.studiedInRange, 0);
  const remaining = a.tracks.reduce((s, t) => s + left(t), 0);
  const rows = a.tracks.filter((t) => t.studiedInRange > 0 || left(t) > 0);
  if (rows.length === 0) return null;
  return (
    <div className="panel panel-pad">
      <ul className="tvp-list">
        {rows.map((t) => {
          const mine = pct(t.studiedInRange, studied);
          const need = pct(left(t), remaining);
          return (
            <li key={t.track} className={`tvp-row cat-${t.track}`}>
              <span className="tvp-label small">{t.label}</span>
              <div className="tvp-bars">
                <div className="tvp-bar">
                  <span className="tvp-fill time" style={{ width: `${mine}%` }} />
                  <span className="xs num">
                    {mine}% <span className="muted">· {minutes(t.studiedInRange)}</span>
                  </span>
                </div>
                <div className="tvp-bar">
                  <span className="tvp-fill need" style={{ width: `${need}%` }} />
                  <span className="xs num muted">
                    {need}% · {minutes(left(t))} left
                  </span>
                </div>
              </div>
            </li>
          );
        })}
      </ul>
      <ul className="legend" style={{ marginTop: 12 }}>
        <li>
          <span className="tvp-key time" aria-hidden /> Your study time, last {range} days ({minutes(studied)})
        </li>
        <li>
          <span className="tvp-key need" aria-hidden /> Share of the plan still to do ({minutes(remaining)})
        </li>
      </ul>
      <p className="xs muted" style={{ marginTop: 8 }}>
        Your plan runs tracks one after another, so a later track at 0% is expected. A gap matters for the tracks Today is scheduling now.
      </p>
    </div>
  );
}

/** Study minutes per day, stacked by track in the track colours (research 2026-12-07, R2: Toggl's week bars).
 *  Numbers stay available in the tooltip of each segment and in the table below. */
export function TrackDayChart({ a }: { a: Analytics }) {
  const days = a.days.filter((d) => !d.isFuture);
  const byDay = new Map<string, { track: string; minutes: number }[]>();
  for (const r of a.trackDays) byDay.set(r.date, [...(byDay.get(r.date) ?? []), { track: r.track, minutes: r.minutes }]);
  const order = a.tracks.map((t) => t.track);
  const totals = days.map((d) => (byDay.get(d.date) ?? []).reduce((s, x) => s + x.minutes, 0));
  const studied = totals.reduce((s, n) => s + n, 0);
  if (studied === 0) {
    return <p className="small muted">No plan work recorded in this range yet. Time a session and it shows up here, coloured by track.</p>;
  }
  const W = 900;
  const H = 170;
  const padL = 34;
  const padB = 22;
  const top = Math.max(60, Math.ceil(Math.max(...totals) / 60) * 60);
  const plotH = H - 8 - padB;
  const slot = (W - padL - 6) / Math.max(1, days.length);
  const bw = Math.max(3, slot * 0.6);
  const y = (m: number) => 8 + plotH - (m / top) * plotH;
  const every = days.length <= 14 ? 1 : days.length <= 31 ? 3 : 7;
  const present = order.filter((tr) => a.trackDays.some((r) => r.track === tr));
  return (
    <div>
      <svg className="chart-svg" viewBox={`0 0 ${W} ${H}`} role="img" aria-label={`Study minutes per day by track over ${days.length} days, ${minutes(studied)} in total.`}>
        {[0, top / 2, top].map((g) => (
          <g key={g}>
            <line className="grid-line" x1={padL} x2={W - 6} y1={y(g)} y2={y(g)} />
            <text className="chart-label" x={padL - 6} y={y(g) + 4} textAnchor="end">
              {g === 0 ? "0" : `${g / 60}h`}
            </text>
          </g>
        ))}
        {days.map((d, i) => {
          const x = padL + i * slot + (slot - bw) / 2;
          let acc = 0;
          const parts = (byDay.get(d.date) ?? []).sort((p, q) => order.indexOf(p.track) - order.indexOf(q.track));
          return (
            <g key={d.date}>
              {parts.map((p) => {
                const y0 = y(acc + p.minutes);
                const h = y(acc) - y0;
                acc += p.minutes;
                return (
                  <rect key={p.track} className={`cat-${p.track} track-bar`} x={x} y={y0} width={bw} height={Math.max(1, h - 1)} rx={2} style={{ fill: "var(--cat)" }}>
                    <title>{`${shortDate(d.date)} · ${TRACK_NAME(p.track)}: ${minutes(p.minutes)}`}</title>
                  </rect>
                );
              })}
              {i % every === 0 && (
                <text className={`chart-label ${d.isToday ? "is-today" : ""}`} x={x + bw / 2} y={H - 6} textAnchor="middle">
                  {shortDate(d.date)}
                </text>
              )}
            </g>
          );
        })}
      </svg>
      <ul className="legend" style={{ marginTop: 8 }}>
        {present.map((tr) => (
          <li key={tr} className={`cat-${tr}`}>
            <span className="tvp-key" style={{ background: "var(--cat)", border: 0 }} aria-hidden /> {TRACK_NAME(tr)}
          </li>
        ))}
      </ul>
    </div>
  );
}

const TRACK_NAME = (t: string) => ({ java: "Java", dsa: "DSA", lld: "LLD", spring: "Spring Boot", backend: "Backend", capstone: "Capstone", interview: "Interview prep" } as Record<string, string>)[t] ?? t;
