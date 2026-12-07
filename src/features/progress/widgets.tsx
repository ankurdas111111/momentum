import { useEffect, useRef, useState } from "react";
import { useApp } from "../../app/nav";
import { Icon } from "../../components/Icon";
import { api } from "../../lib/api";
import { confetti } from "../../lib/confetti";
import { minutes } from "../../lib/format";
import { quoteFor } from "../../lib/quotes";
import { toast, useQuery } from "../../lib/store";
import type { LevelInfo, ProgressView, Quest } from "../../lib/types";

export const hours = (m: number) => (m >= 600 ? `${Math.round(m / 60)} h` : minutes(m));

export function shortDate(d: string): string {
  return new Date(`${d}T00:00:00`).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
}

/** One sentence on where the user stands against the target date. */
export function paceSentence(p: ProgressView): string {
  const target = shortDate(p.targetDate);
  switch (p.status) {
    case "no_plan":
      return "Upload your study plan in Plan setup to see the hours left.";
    case "finished":
      return "Every step of your plan is done. Upload the next one when you're ready.";
    case "not_started":
      return `Study ${minutes(p.requiredPerDay)} a day and you finish by ${target}.`;
    case "ahead":
      return `Ahead of plan. At your 7-day pace you finish on ${shortDate(p.projectedFinish!)}, before ${target}.`;
    case "on_track":
      return `On track for ${target}. Keep ${minutes(p.requiredPerDay)} a day.`;
    default:
      if (p.daysLeft === 0) return `The target date has passed with ${hours(p.remainingMinutes)} left. Pick a new date.`;
      return p.projectedFinish
        ? `Behind: at your 7-day pace you finish on ${shortDate(p.projectedFinish)}. Add ${minutes(Math.max(5, p.requiredPerDay - p.avgLast7))} a day to finish by ${target}.`
        : `Behind. Study ${minutes(p.requiredPerDay)} a day to finish by ${target}.`;
  }
}

export const STATUS_LABEL: Record<string, string> = {
  ahead: "Ahead",
  on_track: "On track",
  behind: "Behind",
  not_started: "Let's start",
  finished: "Done",
  no_plan: "No plan yet",
};

export function XpBar({ level, compact }: { level: LevelInfo; compact?: boolean }) {
  const pct = Math.min(100, Math.round((level.intoLevel / Math.max(1, level.levelSize)) * 100));
  return (
    <div className={`xp ${compact ? "xp-compact" : ""}`}>
      <div className="xp-track bar-in" role="progressbar" aria-valuemin={0} aria-valuemax={level.levelSize} aria-valuenow={level.intoLevel} aria-label={`Level ${level.level} progress`}>
        <div className="xp-fill" style={{ width: `${pct}%` }} />
      </div>
      {!compact && (
        <div className="xs muted num" style={{ marginTop: 6 }}>
          {level.intoLevel} / {level.levelSize} XP to level {level.level + 1}
        </div>
      )}
    </div>
  );
}

/** Sidebar level chip, always visible; opens the Progress page. Glows with a "+N XP" when XP is earned. */
export function LevelChip() {
  const { data } = useQuery(() => api.getProgress());
  const { go } = useApp();
  const prev = useRef<number | null>(null);
  const [gain, setGain] = useState<{ n: number; key: number } | null>(null);
  const xp = data?.level.xp;
  useEffect(() => {
    if (xp === undefined) return;
    if (prev.current !== null && xp > prev.current) setGain({ n: xp - prev.current, key: Date.now() });
    prev.current = xp;
  }, [xp]);
  useEffect(() => {
    if (!gain) return;
    const t = setTimeout(() => setGain(null), 1400);
    return () => clearTimeout(t);
  }, [gain]);
  if (!data) return null;
  const l = data.level;
  return (
    <button className={`level-chip ${gain ? "gained" : ""}`} onClick={() => go("progress")} title={`${l.xp} XP. Open Progress`}>
      <span className="level-num num" aria-hidden>
        {l.level}
      </span>
      <span className="level-text">
        <span className="small" style={{ fontWeight: 600 }}>
          Level {l.level} · {l.title}
        </span>
        <XpBar level={l} compact />
      </span>
      {gain && (
        <span key={gain.key} className="xp-float num" aria-live="polite">
          +{gain.n} XP
        </span>
      )}
    </button>
  );
}

export function QuestList({ quests }: { quests: Quest[] }) {
  const done = quests.filter((q) => q.done).length;
  // Pop only quests that turn done while this list is on screen, not on every page view.
  const seen = useRef<Set<string> | null>(null);
  const [fresh, setFresh] = useState<Set<string>>(new Set());
  useEffect(() => {
    const now = new Set(quests.filter((q) => q.done).map((q) => q.key));
    if (seen.current) {
      const added = [...now].filter((k) => !seen.current!.has(k));
      if (added.length) {
        setFresh(new Set(added));
        const t = setTimeout(() => setFresh(new Set()), 900);
        seen.current = now;
        return () => clearTimeout(t);
      }
    }
    seen.current = now;
  }, [quests]);
  return (
    <div>
      <div className="row" style={{ justifyContent: "space-between", marginBottom: 8 }}>
        <span className="eyebrow-plain">Today's quests</span>
        <span className="xs muted num">
          {done} of {quests.length}
        </span>
      </div>
      <ul className="quests">
        {quests.map((q) => (
          <li key={q.key} className={`quest ${q.done ? "done" : ""} ${fresh.has(q.key) ? "just-done" : ""}`}>
            <span className="quest-check" aria-hidden>
              {q.done && <Icon name="check" size={12} />}
            </span>
            <span className="grow">
              <span className="small" style={{ fontWeight: 550 }}>
                {q.title}
              </span>
              <span className="xs muted" style={{ display: "block" }}>
                {q.detail}
              </span>
            </span>
            <span className="quest-xp xs num">+{q.xp} XP</span>
            <span className="sr-only">{q.done ? "done" : "not done yet"}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

export function QuoteLine({ date }: { date: string }) {
  const [shift, setShift] = useState(0);
  const q = quoteFor(date, shift);
  return (
    <figure className="quote">
      <blockquote>“{q.text}”</blockquote>
      <figcaption className="xs muted">
        {q.by}
        <button className="link-btn xs" onClick={() => setShift((s) => s + 1)} aria-label="Show another quote">
          Another
        </button>
      </figcaption>
    </figure>
  );
}

/** Today's countdown: days left, hours left and the pace needed. Opens Progress. */
export function CountdownCard() {
  const { data: p } = useQuery(() => api.getProgress());
  const { go } = useApp();
  if (!p) return null;
  return (
    <button className={`countdown status-${p.status}`} onClick={() => go("progress")}>
      <div className="row" style={{ justifyContent: "space-between" }}>
        <span className="eyebrow-plain">Countdown to {shortDate(p.targetDate)}</span>
        <span className="countdown-pill xs">{STATUS_LABEL[p.status] ?? p.status}</span>
      </div>
      <div className="countdown-nums">
        <div>
          <span className="big-number num">{p.daysLeft}</span>
          <span className="xs muted"> days left</span>
        </div>
        <div>
          <span className="big-number num">{Math.round(p.remainingMinutes / 60)}</span>
          <span className="xs muted"> h of plan left</span>
        </div>
      </div>
      <div className="xs muted" style={{ textAlign: "left" }}>
        {paceSentence(p)}
      </div>
    </button>
  );
}

const SEEN_LEVEL = "momentum.seenLevel";
const QUESTS_DONE = "momentum.questsCelebrated";

function store<T>(key: string, value?: T): T | null {
  try {
    if (value !== undefined) localStorage.setItem(key, JSON.stringify(value));
    return JSON.parse(localStorage.getItem(key) ?? "null") as T | null;
  } catch {
    return null; // storage unavailable: a celebration may repeat once, harmless
  }
}

/**
 * Milestone moments, kept rare on purpose: a level-up card (bigger when the rank changes) and one
 * "all quests done" celebration per day. Every other gain is the small "+XP" in the sidebar.
 */
export function Celebrations({ enabled }: { enabled: boolean }) {
  const { data } = useQuery(() => api.getProgress());
  const [moment, setMoment] = useState<{ level: LevelInfo; newRank: boolean } | null>(null);

  useEffect(() => {
    if (!data) return;
    const l = data.level;
    const seen = store<{ level: number; title: string }>(SEEN_LEVEL);
    if (!seen || l.level !== seen.level) store(SEEN_LEVEL, { level: l.level, title: l.title });
    if (seen && l.level > seen.level) {
      const newRank = l.title !== seen.title;
      setMoment({ level: l, newRank });
      if (enabled) {
        confetti(newRank ? 2600 : 1800);
        if (newRank) setTimeout(() => confetti(2000), 700);
      }
    }
    const allDone = data.quests.length > 0 && data.quests.every((q) => q.done);
    if (allDone && store<string>(QUESTS_DONE) !== data.today) {
      store(QUESTS_DONE, data.today);
      toast("All of today's quests done. That's a perfect day!", "info", 7000);
      if (enabled) confetti(1400);
    }
  }, [data, enabled]);

  if (!moment) return null;
  return <LevelUpCard level={moment.level} newRank={moment.newRank} onClose={() => setMoment(null)} />;
}

function LevelUpCard({ level, newRank, onClose }: { level: LevelInfo; newRank: boolean; onClose: () => void }) {
  const button = useRef<HTMLButtonElement>(null);
  const [leaving, setLeaving] = useState(false);
  const close = () => {
    setLeaving(true);
    setTimeout(onClose, 160);
  };
  useEffect(() => {
    button.current?.focus();
    const t = setTimeout(close, 7000);
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && close();
    window.addEventListener("keydown", onKey);
    return () => {
      clearTimeout(t);
      window.removeEventListener("keydown", onKey);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  return (
    <div className={`levelup-scrim ${leaving ? "leaving" : ""}`} onClick={close}>
      <div className="levelup-card" role="dialog" aria-modal="true" aria-labelledby="levelup-title" onClick={(e) => e.stopPropagation()}>
        <div className="levelup-rays" aria-hidden />
        <div className="levelup-badge num" aria-hidden>
          {level.level}
        </div>
        <div className="eyebrow-plain">{newRank ? "New rank unlocked" : "Level up"}</div>
        <h2 id="levelup-title" className="levelup-title">
          {newRank ? level.title : `Level ${level.level}`}
        </h2>
        <p className="muted small">
          {newRank
            ? `You reached level ${level.level}. Every minute of practice got you here.`
            : `${level.xp.toLocaleString()} XP earned so far. ${level.levelSize - level.intoLevel} XP to level ${level.level + 1}.`}
        </p>
        <button ref={button} className="btn btn-primary" onClick={close}>
          Keep going
        </button>
      </div>
    </div>
  );
}
