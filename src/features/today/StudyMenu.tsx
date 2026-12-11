import { Badge } from "../../components/Display";
import { Button } from "../../components/Button";
import { CategoryIcon } from "../../components/CategoryIcon";
import { api } from "../../lib/api";
import { firstSentence } from "../../lib/calm";
import { minutes } from "../../lib/format";
import { useAction } from "../../lib/store";
import type { MenuCard, TodayView } from "../../lib/types";

// Decision 0001 (2026-12-12): nothing is pre-assigned. Pick any card when you sit down; one is suggested for
// tired evenings. Owner: "when I sit I can easily study for 2-4 hours".
function lastText(c: MenuCard): string {
  const when = c.daysSince == null ? "Not started yet" : c.daysSince === 0 ? "Studied today" : c.daysSince === 1 ? "Last studied yesterday" : `Last studied ${c.daysSince} days ago`;
  return c.minutes7d > 0 ? `${when} · ${minutes(c.minutes7d)} this week` : when;
}

export function StudyMenu({ view }: { view: TodayView }) {
  const { run, busy } = useAction();
  const left = Math.max(0, view.capacityMinutes - view.completedMinutes);
  const start = (c: MenuCard) =>
    run(async () => {
      if (view.activeSession) await api.stopFocus();
      await api.startTrack(c.track);
    });

  if (view.menu.length === 0) {
    return (
      <div className="panel next-hero">
        <div className="eyebrow">Nothing to pick</div>
        <h2>Your plan has no open steps.</h2>
        <p className="muted">Upload your next plan in Plan setup, or add a task for revision.</p>
      </div>
    );
  }
  return (
    <section className="study-menu" aria-labelledby="menu-title">
      <div className="study-menu-head">
        <span className="eyebrow">Pick what to study</span>
        <h2 id="menu-title">What do you feel like studying?</h2>
        <p className="small muted">
          Any card is a good choice.{" "}
          {left > 0 ? `${minutes(left)} to today's goal; stay as long as it flows.` : "Today's goal is met. Anything more is a bonus."}
        </p>
      </div>
      <div className="menu-grid">
        {view.menu.map((c) => {
          const first = firstSentence(c.notes);
          return (
            <article key={c.track} className={`menu-card cat-${c.category} ${c.suggested ? "is-suggested" : ""}`}>
              <div className="menu-card-top">
                <CategoryIcon category={c.category} />
                <span className="cat-chip">{c.label}</span>
                {c.suggested && <Badge tone="accent">Suggested</Badge>}
              </div>
              <h3 className="menu-card-title">{c.stepTitle}</h3>
              {first && (
                <p className="small menu-card-move">
                  <span className="first-move">Start with:</span> {first}
                </p>
              )}
              <div className="menu-card-foot">
                <span className="xs muted">{lastText(c)}</span>
                <Button size="sm" variant={c.suggested ? "primary" : "default"} icon="play" disabled={busy} onClick={() => void start(c)} aria-label={`Start ${c.label}: ${c.stepTitle}`}>
                  {c.openTaskId ? "Continue" : "Start"}
                </Button>
              </div>
            </article>
          );
        })}
      </div>
    </section>
  );
}
