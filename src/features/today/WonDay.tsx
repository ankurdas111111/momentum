import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Button } from "../../components/Button";
import { Icon } from "../../components/Icon";
import { Mascot } from "../../components/Mascot";
import { api } from "../../lib/api";
import { confetti } from "../../lib/confetti";
import { store } from "../../lib/evening";
import { minutes } from "../../lib/format";
import { useAction, useQuery } from "../../lib/store";
import type { TodayView } from "../../lib/types";
import { lastStepMomentAt } from "../progress/StepMoment";

export type WinTier = "low" | "normal" | "high";

/** Low and Minimum days are small wins, High days big ones (owner request 2026-12-08). */
export function winTier(view: TodayView): WinTier {
  if (view.highDay) return "high";
  return view.mode === "full" ? "normal" : "low";
}

const TIERS: Record<WinTier, { eyebrow: string; title: string; body: (done: string) => string; sub: string; cta: string; cheers: string[] }> = {
  low: {
    eyebrow: "Low day · won",
    title: "Low day. Still a win.",
    body: (d) => `${d} on a day with little time. Showing up when it's hard is the habit that gets you the offer.`,
    sub: "on a day with little time. Showing up when it's hard is the habit that gets you the offer.",
    cta: "Proud of it",
    cheers: ["Tough day. You still showed up!", "Small day, real win.", "Consistency beats intensity!"],
  },
  normal: {
    eyebrow: "Day won",
    title: "You've won today.",
    body: (d) => `Every block done: ${d} of focused work. One day closer to the switch.`,
    sub: "of focused work. Every block done, one day closer to the switch.",
    cta: "Keep it up",
    cheers: ["Plan done. That's a win!", "Another day in the bank!", "One day closer to the offer!"],
  },
  high: {
    eyebrow: "High day · won big",
    title: "Big day. You crushed it.",
    body: (d) => `${d} of deep work: the full plan and more. This is the pace that finishes the plan early.`,
    sub: "of deep work: the full plan and more. This is the pace that finishes the plan early.",
    cta: "Let's go!",
    cheers: ["Unstoppable today!", "Beyond the plan. Legend!", "Interview-ready energy!"],
  },
};

const CONFETTI: Record<WinTier, string[]> = {
  low: ["#22c55e", "#14b8a6", "#a3e635", "#facc15", "#38bdf8"],
  normal: ["#f59e0b", "#f97316", "#ec4899", "#facc15", "#8b5cf6", "#22d3ee"],
  high: ["#8b5cf6", "#ec4899", "#f59e0b", "#22d3ee", "#facc15", "#10b981", "#f43f5e"],
};

/** Same line all day, a different one tomorrow. */
export function cheerFor(tier: WinTier, date: string): string {
  const list = TIERS[tier].cheers;
  const n = [...date].reduce((a, c) => a + c.charCodeAt(0), 0);
  return list[n % list.length] ?? list[0]!;
}

const reducedMotion = () => {
  try {
    return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  } catch {
    return false;
  }
};

/** Counts up from 0 once, so the day's minutes land with a little weight. */
function useCountUp(target: number, delayMs: number): number {
  const [n, setN] = useState(0);
  useEffect(() => {
    let raf = 0;
    let start = 0;
    const tick = (t: number) => {
      start ||= t + delayMs;
      const p = Math.max(0, Math.min(1, (t - start) / 1100));
      setN(Math.round(target * (1 - Math.pow(1 - p, 3))));
      if (p < 1) raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [target, delayMs]);
  return n;
}

function Chips({ overtime, streak }: { overtime: number; streak: number }) {
  if (overtime <= 0 && streak < 2) return null;
  return (
    <div className="won-chips">
      {overtime > 0 && (
        <span className="won-chip is-bonus num">
          +{minutes(overtime)} beyond plan · +{overtime} bonus XP
        </span>
      )}
      {streak >= 2 && (
        <span className="won-chip num">
          <Icon name="flame" size={12} /> {streak}-day streak
        </span>
      )}
    </div>
  );
}

/** The day-won moment: the mascot celebrates in the middle of the app. Click outside, Escape or the button closes it. */
export function Victory({ view, tier, overtime, onClose }: { view: TodayView; tier: WinTier; overtime: number; onClose: () => void }) {
  const t = TIERS[tier];
  const shown = useCountUp(view.completedMinutes, 500);
  const card = useRef<HTMLDivElement>(null);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    card.current?.querySelector<HTMLButtonElement>(".victory-cta")?.focus();
    const colors = CONFETTI[tier];
    confetti(tier === "high" ? 2600 : tier === "normal" ? 1900 : 1400, colors);
    const again = tier !== "low" ? setTimeout(() => confetti(tier === "high" ? 2200 : 1500, colors), tier === "high" ? 900 : 1300) : undefined;
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        closeRef.current();
      } else if (e.key === "Tab") {
        e.preventDefault(); // one control: focus stays on it
        card.current?.querySelector<HTMLButtonElement>(".victory-cta")?.focus();
      }
    };
    document.addEventListener("keydown", esc, true);
    return () => {
      clearTimeout(again);
      document.removeEventListener("keydown", esc, true);
      opener?.focus?.();
    };
  }, [tier]);

  return createPortal(
    <div className={`victory-backdrop is-${tier}`} onClick={onClose}>
      <div
        ref={card}
        className={`victory-card is-${tier}`}
        role="dialog"
        aria-modal="true"
        aria-labelledby="victory-title"
        aria-describedby="victory-desc"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="victory-stage" aria-hidden>
          <span className="victory-rays" />
          {tier === "low" && Array.from({ length: 9 }, (_, i) => <span key={i} className="victory-leaf" style={{ ["--i" as string]: i }} />)}
          <span className="victory-bubble">{cheerFor(tier, view.date)}</span>
          <Mascot mood={tier} size={150} celebrate />
        </div>
        <span className="eyebrow won-eyebrow">{t.eyebrow}</span>
        <h2 id="victory-title" className="victory-title">
          {t.title}
        </h2>
        <div className="victory-minutes num">{minutes(shown)}</div>
        <p id="victory-desc" className="small muted victory-desc">
          {t.sub}
        </p>
        <Chips overtime={overtime} streak={view.streak.current} />
        <Button variant="primary" size="lg" className="victory-cta" onClick={onClose}>
          {t.cta}
        </Button>
      </div>
    </div>,
    document.body,
  );
}

/** Shown once every planned block is done. The first time per day and tier the Victory moment plays (after any
 *  step moment finishes); the card then keeps the mascot, idling. Respects reduced motion and Celebrations. */
export function WonDay({ view, next, overtime }: { view: TodayView; next?: string; overtime: number }) {
  const { run, busy } = useAction();
  const prefs = useQuery(() => api.getPreferences());
  const tier = winTier(view);
  const t = TIERS[tier];
  const seenKey = `wonSeen:${view.date}:${tier}`;
  const [victory, setVictory] = useState(false);
  const [settled, setSettled] = useState(false);
  const loaded = !!prefs.data;
  const calm = prefs.data?.celebrations === false || reducedMotion();
  const preview = typeof location !== "undefined" && new URLSearchParams(location.search).has("won");
  useEffect(() => {
    if (!loaded || (store.get(seenKey) !== null && !preview)) return;
    store.set(seenKey, "1");
    if (calm) return;
    const wait = Math.max(300, 2900 - (Date.now() - lastStepMomentAt));
    const id = setTimeout(() => setVictory(true), wait);
    return () => clearTimeout(id);
  }, [loaded, calm, seenKey, preview]);
  const close = () => {
    setVictory(false);
    setSettled(true);
  };

  return (
    <>
      <div className={`won-day is-${tier} ${settled ? "is-fresh" : ""}`} role="status">
        <span className="won-mascot">
          <Mascot mood={tier} size={tier === "high" ? 70 : 62} celebrate={settled} />
        </span>
        <div className="grow">
          <span className="eyebrow won-eyebrow">{t.eyebrow}</span>
          <div className="won-title">{t.title}</div>
          <div className="small muted">{t.body(minutes(view.completedMinutes))}</div>
          <Chips overtime={overtime} streak={view.streak.current} />
          {next && <div className="xs muted won-next">Next on your plan: {next}</div>}
        </div>
        <Button
          size="sm"
          variant={tier === "high" ? "default" : "ghost"}
          icon="plus"
          disabled={busy}
          onClick={() => run(() => api.addBonusSession(view.date), "Added 30 minutes. Enjoy the extra.")}
        >
          Add 30 min
        </Button>
      </div>
      {victory && <Victory view={view} tier={tier} overtime={overtime} onClose={close} />}
    </>
  );
}
