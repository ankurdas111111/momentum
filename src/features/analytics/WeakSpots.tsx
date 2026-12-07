import { useState } from "react";
import { useApp } from "../../app/nav";
import type { NavParams, Route } from "../../app/nav";
import { Badge } from "../../components/Display";
import { Icon } from "../../components/Icon";
import { minutes, plural } from "../../lib/format";
import type { Analytics, AreaEvidence, PatternStat, Readiness } from "../../lib/types";
import { LadderBar, LadderLegend } from "./charts";

/** Share of an area's items at "assisted implementation" or above (levels 3-5). */
export function shareShown(e: AreaEvidence | undefined): number {
  if (!e || e.total === 0) return 0;
  return e.levels.slice(3).reduce((s, n) => s + n, 0) / e.total;
}

const ROUTE: Record<string, Route> = { dsa: "dsa", java: "learning", lld: "learning", spring: "spring", capstone: "capstone" };

/** Readiness rows name their area by label ("Java"), evidence rows by key ("java"): match either. */
const evidenceFor = (evidence: AreaEvidence[], area: string) => evidence.find((e) => e.area === area || e.label === area);
const routeFor = (area: string, e: AreaEvidence | undefined): Route => (/dsa/i.test(area) ? "dsa" : (ROUTE[e?.area ?? area] ?? "roadmap"));
const STATUS_RANK: Record<string, number> = { early: 0, building: 1, ready: 2 };

interface Spot {
  key: string;
  title: string;
  reason: string;
  /** 0 = weakest, 1 = strong. Drives the bar and the order. */
  score: number;
  action: string;
  go: [Route, NavParams?];
  /** Nothing done here yet: shown apart from real weak spots. */
  untouched: boolean;
}

/** Everything that needs attention, weakest first, each with the reason and one next step. */
export function weakSpots(a: Analytics): Spot[] {
  const label = (area: string) => evidenceFor(a.evidence, area)?.label ?? area;
  const spots: Spot[] = [];
  for (const p of a.dsaPatterns) {
    if (p.problems === 0 || (!p.weak && p.avgMastery >= 3 && p.due === 0)) continue;
    spots.push({
      key: `dsa:${p.pattern}`,
      title: `DSA · ${p.pattern}`,
      reason: `${p.resolved} of ${p.problems} solved on your own, mastery ${p.avgMastery.toFixed(1)} of 5${p.due > 0 ? `, ${p.due} due for a re-solve` : ""}.`,
      score: p.avgMastery / 5,
      action: p.due > 0 ? "Re-solve" : "Practise",
      go: ["dsa", { dsaFilter: { pattern: p.pattern } }],
      untouched: p.attempted === 0,
    });
  }
  for (const r of a.readiness) {
    if (r.status === "ready") continue;
    const e = evidenceFor(a.evidence, r.area);
    spots.push({
      key: `area:${r.area}`,
      title: label(r.area),
      reason: r.headline,
      score: r.status === "early" ? Math.min(0.33, shareShown(e)) : 0.34 + shareShown(e) * 0.4,
      action: "Open",
      go: [routeFor(r.area, e)],
      // DSA readiness has no evidence row; its patterns already appear as their own spots.
      untouched: e ? e.levels.slice(1).every((n) => n === 0) : !a.dsaPatterns.some((p) => p.attempted > 0),
    });
  }
  if (a.revisionBacklog > 0) {
    spots.push({
      key: "backlog",
      title: "Revision backlog",
      reason: `${plural(a.revisionBacklog, "item")} due for revision. Revising on time is what makes it stick.`,
      score: Math.max(0, 0.5 - a.revisionBacklog * 0.05),
      action: "Revise",
      go: ["dsa", { dsaFilter: { dueOnly: true } }],
      untouched: false,
    });
  }
  const pastDays = a.days.filter((d) => !d.isFuture).length;
  const ratio = a.plannedMinutes > 0 ? a.completedMinutes / a.plannedMinutes : 1;
  if (a.plannedMinutes > 0 && ratio < 0.8) {
    spots.push({
      key: "consistency",
      title: "Consistency",
      reason: `${Math.round(ratio * 100)}% of planned time studied (${minutes(a.completedMinutes)} of ${minutes(a.plannedMinutes)}), ${a.activeDays} active of ${pastDays} days.`,
      score: ratio * 0.8,
      action: "Plan today",
      go: ["today"],
      untouched: false,
    });
  }
  return spots.sort((x, y) => x.score - y.score);
}

const SHOWN = 5;

export function WeakSpots({ a }: { a: Analytics }) {
  const { go } = useApp();
  const [all, setAll] = useState(false);
  const spots = weakSpots(a);
  const weak = spots.filter((s) => !s.untouched);
  const fresh = spots.filter((s) => s.untouched);
  const shown = all ? weak : weak.slice(0, SHOWN);
  return (
    <section aria-labelledby="an-weak" className="panel panel-pad weak-panel">
      <div className="spread" style={{ marginBottom: 10 }}>
        <h2 id="an-weak" className="section-title" style={{ margin: 0 }}>
          Weak spots, weakest first
        </h2>
        {weak.length > SHOWN && (
          <button className="link-btn small" onClick={() => setAll((v) => !v)}>
            {all ? "Show top 5" : `Show all ${weak.length}`}
          </button>
        )}
      </div>
      {weak.length === 0 ? (
        <p className="weak-clear">
          <Icon name="check" size={16} /> No weak spots in what you've started. Keep going.
        </p>
      ) : (
        <ol className="weak-list">
          {shown.map((s, i) => {
            const severe = s.score < 0.34;
            return (
              <li key={s.key} className={`weak-item ${severe ? "severe" : ""}`} style={{ ["--i" as string]: i }}>
                <span className="weak-rank num" aria-hidden>
                  {i + 1}
                </span>
                <div className="grow" style={{ minWidth: 0 }}>
                  <div className="row-wrap" style={{ gap: 8 }}>
                    <strong>{s.title}</strong>
                    <Badge tone={severe ? "warn" : "neutral"}>{severe ? "Needs work" : "Watch"}</Badge>
                  </div>
                  <div className="small muted" style={{ marginTop: 2 }}>
                    {s.reason}
                  </div>
                  <div className="weak-bar" aria-hidden>
                    <span style={{ width: `${Math.max(4, Math.round(s.score * 100))}%` }} />
                  </div>
                </div>
                <button className="btn btn-sm" onClick={() => go(...s.go)}>
                  {s.action}
                  <Icon name="arrowRight" size={14} />
                </button>
              </li>
            );
          })}
        </ol>
      )}
      {fresh.length > 0 && (
        <div className="not-started">
          <span className="xs muted" style={{ fontWeight: 600 }}>
            Not started yet
          </span>
          {fresh.map((s) => (
            <button key={s.key} className="fresh-chip small" onClick={() => go(...s.go)} title={s.reason}>
              {s.title}
            </button>
          ))}
        </div>
      )}
    </section>
  );
}

const STATUS: Record<string, { label: string; tone: "neutral" | "accent" | "success" }> = {
  early: { label: "Early", tone: "neutral" },
  building: { label: "Building", tone: "accent" },
  ready: { label: "Interview-ready", tone: "success" },
};

/** Readiness and the evidence ladder in one table, weakest area first. */
export function AreasTable({ readiness, evidence }: { readiness: Readiness[]; evidence: AreaEvidence[] }) {
  const rows = readiness
    .map((r) => ({ r, e: evidenceFor(evidence, r.area) }))
    .sort((x, y) => (STATUS_RANK[x.r.status] ?? 0) - (STATUS_RANK[y.r.status] ?? 0) || shareShown(x.e) - shareShown(y.e));
  return (
    <section aria-labelledby="an-areas">
      <h2 id="an-areas" className="section-title">
        Areas, weakest first
      </h2>
      <div className="panel">
        <div className="divided">
          {rows.map(({ r, e }) => {
            const s = STATUS[r.status] ?? { label: r.status, tone: "neutral" as const };
            return (
              <div key={r.area} className="area-line">
                <div className="area-name">
                  <strong>{e?.label ?? r.area}</strong>
                  <Badge tone={s.tone}>{s.label}</Badge>
                </div>
                <div className="area-evidence">
                  {e && e.total > 0 ? <LadderBar levels={e.levels} total={e.total} label={`${e.label} evidence`} /> : <span className="xs faint">No items yet</span>}
                  <div className="xs muted">{r.headline}</div>
                </div>
                <details className="data-details area-rule">
                  <summary>Rule</summary>
                  <p className="rule selectable">{r.rule}</p>
                </details>
              </div>
            );
          })}
        </div>
        <div className="legend-levels">
          <LadderLegend />
        </div>
      </div>
    </section>
  );
}

/** Every DSA pattern as a bar of average mastery, weakest first. */
export function PatternBars({ patterns }: { patterns: PatternStat[] }) {
  const { go } = useApp();
  const list = patterns.filter((p) => p.problems > 0).sort((x, y) => x.avgMastery - y.avgMastery);
  if (list.length === 0) return <p className="small muted">Log DSA problems to see patterns here.</p>;
  return (
    <ul className="pattern-bars">
      {list.map((p) => (
        <li key={p.pattern}>
          <button className="pattern-line" onClick={() => go("dsa", { dsaFilter: { pattern: p.pattern } })} title={`Open ${p.pattern} problems`}>
            <span className="pattern-name small">{p.pattern}</span>
            <span className={`pattern-track ${p.weak ? "weak" : ""}`} aria-hidden>
              <span style={{ width: `${Math.max(3, (p.avgMastery / 5) * 100)}%` }} />
            </span>
            <span className="xs muted num pattern-meta">
              {p.avgMastery.toFixed(1)}/5 · {p.resolved}/{p.problems}
              {p.due > 0 && <Badge tone="warn">{p.due} due</Badge>}
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}
