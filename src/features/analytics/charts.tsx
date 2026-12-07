import { minutes, shortDate } from "../../lib/format";
import type { DayStat } from "../../lib/types";

export const LEVEL_NAMES = [
  "None",
  "Exposure",
  "Understanding",
  "Assisted implementation",
  "Independent implementation",
  "Independent explanation",
] as const;

export const MASTERY_NAMES = [
  "Not attempted",
  "Attempted independently",
  "Solved with hints",
  "Solution understood",
  "Re-solved independently",
  "Can explain independently",
] as const;

const W = 900;
const H = 190;
const PAD_L = 34;
const PAD_R = 6;
const PAD_T = 8;
const PAD_B = 22;

const plannedOf = (d: DayStat) => d.capacityMinutes ?? 0;

/** Planned (outline) vs studied (filled) minutes per day. Meaning never rests on colour alone. */
export function PlannedChart({ days, summary }: { days: DayStat[]; summary: string }) {
  const peak = Math.max(60, ...days.map((d) => Math.max(plannedOf(d), d.minutes)));
  const top = Math.ceil(peak / 60) * 60;
  const plotH = H - PAD_T - PAD_B;
  const slot = (W - PAD_L - PAD_R) / Math.max(1, days.length);
  const bw = Math.max(2, slot * 0.62);
  const y = (m: number) => PAD_T + plotH - (m / top) * plotH;
  const tickEvery = days.length <= 14 ? 1 : days.length <= 31 ? 2 : 7;
  const grid = [0, top / 2, top];

  return (
    <svg className="chart-svg" viewBox={`0 0 ${W} ${H}`} role="img" aria-label={summary}>
      {grid.map((g) => (
        <g key={g}>
          <line className="grid-line" x1={PAD_L} x2={W - PAD_R} y1={y(g)} y2={y(g)} />
          <text className="chart-label" x={PAD_L - 6} y={y(g) + 4} textAnchor="end">
            {g}
          </text>
        </g>
      ))}
      {days.map((d, i) => {
        const x = PAD_L + i * slot + (slot - bw) / 2;
        const planned = plannedOf(d);
        return (
          <g key={d.date}>
            <title>{`${shortDate(d.date)}: ${d.minutes} of ${planned} min`}</title>
            {d.minutes > 0 && <rect className="bar-done" x={x} y={y(d.minutes)} width={bw} height={y(0) - y(d.minutes)} rx={2} />}
            {planned > 0 && <rect className={`bar-plan ${d.isFuture ? "future" : ""}`} x={x} y={y(planned)} width={bw} height={y(0) - y(planned)} rx={2} />}
            {i % tickEvery === 0 && (
              <text className={`chart-label ${d.isToday ? "is-today" : ""}`} x={x + bw / 2} y={H - 6} textAnchor="middle">
                {shortDate(d.date)}
              </text>
            )}
          </g>
        );
      })}
    </svg>
  );
}

export function ChartLegend() {
  return (
    <ul className="legend" aria-label="Chart key">
      <li>
        <span className="swatch swatch-plan" aria-hidden /> Planned minutes (outline)
      </li>
      <li>
        <span className="swatch swatch-done" aria-hidden /> Studied minutes (filled)
      </li>
    </ul>
  );
}

/** Stacked evidence bar: one segment per level 0-5, sized by share of items. */
export function LadderBar({ levels, total, label }: { levels: number[]; total: number; label: string }) {
  return (
    <div className="ladder-bar" role="img" aria-label={label}>
      {total > 0 &&
        levels.map((c, i) => (c > 0 ? <span key={LEVEL_NAMES[i] ?? i} style={{ width: `${(c / total) * 100}%`, background: `var(--lvl-${i})` }} /> : null))}
    </div>
  );
}

export function LadderLegend() {
  return (
    <ul className="legend" aria-label="Evidence levels">
      {LEVEL_NAMES.map((name, i) => (
        <li key={name}>
          <span className="swatch" style={{ background: `var(--lvl-${i})`, boxShadow: "inset 0 0 0 1px var(--border-strong)" }} aria-hidden />
          {i} {name}
        </li>
      ))}
    </ul>
  );
}

export function HBar({ label, value, max, text }: { label: string; value: number; max: number; text?: string }) {
  const pct = max > 0 ? Math.min(100, (value / max) * 100) : 0;
  return (
    <div className={`hbar ${value === 0 ? "zero" : ""}`}>
      <span className="small truncate" title={label}>
        {label}
      </span>
      <div className="hbar-track" aria-hidden>
        <span style={{ width: `${pct}%` }} />
      </div>
      <span className="hbar-value num">{text ?? minutes(value)}</span>
    </div>
  );
}
