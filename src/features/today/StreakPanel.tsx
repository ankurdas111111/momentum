import { Icon } from "../../components/Icon";
import { plural, weekdayShort } from "../../lib/format";
import type { DayStat, StreakInfo } from "../../lib/types";

const BADGES = [3, 7, 14, 30, 60, 100];

export function StreakPanel({ streak, week, minimum, compact }: { streak: StreakInfo; week: DayStat[]; minimum: number; compact?: boolean }) {
  if (compact) return <CompactStreak streak={streak} week={week} minimum={minimum} />;
  return (
    <div>
      <div className="spread">
        <div className="streak">
          <Icon name="flame" size={26} label="Streak" />
          <div>
            <div className="big-number num">{streak.current}</div>
            <div className="xs muted">{streak.current === 1 ? "day streak" : "day streak"}</div>
          </div>
        </div>
        <div className="xs muted" style={{ textAlign: "right" }}>
          Best {plural(streak.best, "day")}
          {streak.nextBadge && (
            <div>
              {streak.nextBadge - streak.current} to the {streak.nextBadge}-day badge
            </div>
          )}
        </div>
      </div>
      <div className="xs muted" style={{ marginTop: 8 }}>
        {streak.todayCounted
          ? "Today counts. Anything more is a bonus."
          : `${minimum} minutes today keeps it going.`}
        {streak.graceUsedThisWeek && " This week's free miss is used."}
      </div>
      <div className="badge-row" aria-label="Streak badges">
        {BADGES.map((b) => {
          const earned = streak.earnedBadges.includes(b);
          return (
            <span key={b} className={`streak-badge ${earned ? "earned" : ""}`} title={earned ? `Earned: ${b}-day streak` : `${b}-day streak`}>
              {earned && <Icon name="flame" size={11} />}
              {b}
              <span className="sr-only">{earned ? " days, earned" : " days, not yet"}</span>
            </span>
          );
        })}
      </div>
      <div className="week-dots" style={{ marginTop: 16 }} aria-label="This week">
        {week.map((d) => {
          const cls = d.isFuture ? "future" : d.metMinimum ? "met" : d.minutes > 0 ? "some" : "";
          const desc = d.isFuture ? "upcoming" : d.metMinimum ? `${d.minutes} min, minimum met` : `${d.minutes} min`;
          return (
            <div key={d.date} className={`week-dot ${cls} ${d.isToday ? "today" : ""}`} title={`${d.date}: ${desc}`}>
              <span aria-hidden>{weekdayShort(d.date)}</span>
              <span className="sr-only">
                {d.date} {desc}
              </span>
            </div>
          );
        })}
      </div>
      <div className="xs faint" style={{ marginTop: 8 }}>
        A day counts at {minimum} minutes. One missed day a week is forgiven.
      </div>
    </div>
  );
}

/** Today's version: the streak and this week's days, one line of text. Badges and records stay on Progress. */
function CompactStreak({ streak, week, minimum }: { streak: StreakInfo; week: DayStat[]; minimum: number }) {
  return (
    <div className="streak-compact" title={`A day counts at ${minimum} minutes. One missed day a week is forgiven; rest days never break it.`}>
      <div className="row streak-compact-head">
        <Icon name="flame" size={16} label="Streak" />
        <span className="small">
          <strong className="num">{plural(streak.current, "day")}</strong> in a row
        </span>
        <span className="xs muted grow" style={{ textAlign: "right" }}>
          {streak.todayCounted ? "Today counts." : `${minimum} min keeps it going.`}
        </span>
      </div>
      <div className="week-dots" aria-label="This week">
        {week.map((d) => {
          const cls = d.isFuture ? "future" : d.metMinimum ? "met" : d.minutes > 0 ? "some" : "";
          const desc = d.isFuture ? "upcoming" : d.metMinimum ? `${d.minutes} min, counted` : `${d.minutes} min`;
          return (
            <div key={d.date} className={`week-dot ${cls} ${d.isToday ? "today" : ""}`} title={`${d.date}: ${desc}`}>
              <span aria-hidden>{weekdayShort(d.date)}</span>
              <span className="sr-only">
                {d.date} {desc}
              </span>
            </div>
          );
        })}
      </div>
    </div>
  );
}
