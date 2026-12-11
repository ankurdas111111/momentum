import type { StudyMode, TaskCategory } from "./types";

export function minutes(m: number): string {
  if (m < 60) return `${m} min`;
  const h = Math.floor(m / 60);
  const r = m % 60;
  return r === 0 ? `${h} h` : `${h} h ${r} min`;
}

export function clock(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  const h = Math.floor(s / 3600);
  const mm = String(Math.floor((s % 3600) / 60)).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return h > 0 ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
}

/** Parses YYYY-MM-DD as a local calendar date (never UTC-shifted). */
export function parseDay(d: string): Date {
  const [y, m, day] = d.split("-").map(Number);
  return new Date(y ?? 1970, (m ?? 1) - 1, day ?? 1);
}

export function dayString(d: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

/** Minutes after midnight when the study day ends (the "Day ends at" setting, default 05:00). */
let dayEndMinutes = 5 * 60;

export function setDayEnd(hhmm: string | null | undefined) {
  const m = /^(\d{1,2}):(\d{2})$/.exec(hhmm ?? "");
  if (m) dayEndMinutes = Math.min(6 * 60, Number(m[1]) * 60 + Number(m[2]));
}

/** Today's study day: before the day-end time, a late night still counts as the day before. Matches the app's own rule. */
export function studyToday(now: Date = new Date()): string {
  return dayString(new Date(now.getTime() - dayEndMinutes * 60_000));
}

export function addDays(d: string, n: number): string {
  const x = parseDay(d);
  x.setDate(x.getDate() + n);
  return dayString(x);
}

export function longDate(d: string): string {
  return parseDay(d).toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" });
}

export function shortDate(d: string): string {
  return parseDay(d).toLocaleDateString(undefined, { day: "numeric", month: "short" });
}

export function weekdayShort(d: string): string {
  return parseDay(d).toLocaleDateString(undefined, { weekday: "narrow" });
}

/** "today", "tomorrow", "in 3 days", "2 days ago" relative to `today`. */
export function relativeDay(d: string, today: string): string {
  const diff = Math.round((parseDay(d).getTime() - parseDay(today).getTime()) / 86_400_000);
  if (diff === 0) return "today";
  if (diff === 1) return "tomorrow";
  if (diff === -1) return "yesterday";
  return diff > 0 ? `in ${diff} days` : `${-diff} days ago`;
}

export const MODE_LABEL: Record<StudyMode, string> = { full: "Steady", reduced: "Light", minimum: "Minimum" };

export const CATEGORY_LABEL: Record<TaskCategory, string> = {
  java: "Java",
  dsa: "DSA",
  lld: "LLD",
  spring: "Spring Boot",
  backend: "Backend",
  capstone: "Capstone",
  interview: "Interview",
  review: "Review",
  other: "Other",
};

export const IS_MAC = typeof navigator !== "undefined" && /Mac/i.test(navigator.userAgent);
export const MOD_KEY = IS_MAC ? "⌘" : "Ctrl+";

export function plural(n: number, one: string, many = `${one}s`): string {
  return `${n} ${n === 1 ? one : many}`;
}
