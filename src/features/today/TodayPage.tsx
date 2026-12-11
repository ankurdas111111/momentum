import { useState } from "react";
import { useApp } from "../../app/nav";
import { Button } from "../../components/Button";
import { Badge, ErrorState, PageSkeleton, Progress } from "../../components/Display";
import { Icon } from "../../components/Icon";
import { api } from "../../lib/api";
import { CATEGORY_LABEL, longDate, minutes, plural } from "../../lib/format";
import { calmTitle, firstMove, stepNotes } from "../../lib/calm";
import { useAction, useQuery } from "../../lib/store";
import type { Slot, Task, TodayView } from "../../lib/types";
import { LEVEL_DONE } from "./DayLevelSwitch";
import { CopyPromptButton } from "../focus/CoachPromptButton";
import { PlanSetupDialog } from "../setup/PlanSetupDialog";
import { CountdownCard, QuestList } from "../progress/widgets";
import { quoteFor } from "../../lib/quotes";
import { CarryoverDialog } from "./CarryoverDialog";
import { StreakPanel } from "./StreakPanel";
import { StudyMenu } from "./StudyMenu";
import { TaskDialog } from "./TaskDialog";
import { StartButton, TaskRow, type StepBar } from "./TaskRow";
import { EveningCard, LiveHero } from "./LiveHero";
import { WonDay } from "./WonDay";
import { eveningPending } from "../../lib/evening";
import { useNow } from "../../hooks/useNow";
import { splitFinishBy } from "../../lib/planDates";
import { stepInfo } from "../../lib/steps";

const SLOT_LABEL: Record<Slot, string> = { workday: "Workday", night: "Night", any: "Any time" };


/** Rest day (sick or worn out): nothing is asked; 25 easy minutes are offered, never expected. */
function RestCard({ view }: { view: TodayView }) {
  const { run, busy } = useAction();
  return (
    <div className="panel rest-card" role="status">
      <span className="eyebrow">{view.dayOff ? "Day off" : "Rest day"}</span>
      <h2 className="rest-title">{view.dayOff ? "Your day off. Enjoy it." : "Get well first. The plan waits."}</h2>
      <p className="small muted">
        {view.dayOff
          ? "Rest is part of the plan: nothing is due and your streak holds. A real break now makes the week ahead easier to start."
          : "Sleep, water, an early night. Your streak is safe and nothing is due today. Recovering properly costs less than a week of half-sick studying."}
      </p>
      <div className="rest-alt">
        <div className="grow small">
          <strong>{view.dayOff ? "Feel like a little anyway?" : "Feeling a bit better?"}</strong>{" "}
          <span className="muted">25 easy minutes (re-solve one problem you know, or read a topic you've done) keeps the thread. Only if it feels good.</span>
        </div>
        <Button size="sm" disabled={busy} onClick={() => run(() => api.setDayLevel(view.date, "minimum"), LEVEL_DONE.minimum)}>
          25 easy minutes
        </Button>
      </div>
    </div>
  );
}

function NextUp({ view, task, slotLabel }: { view: TodayView; task: Task | undefined; slotLabel?: string }) {
  const { complete } = useApp();
  if (!task) {
    const done = view.tasks.some((t) => t.status === "done");
    return (
      <div className={`panel next-hero ${done ? "is-done" : ""}`}>
        <div className="eyebrow">{done ? "Plan complete" : "Nothing planned"}</div>
        <h2>{done ? "Today's plan is done." : "Add something small to start."}</h2>
        <p className="muted">
          {done ? "Everything here is recorded. Rest is part of the plan too." : "Even 25 minutes counts toward your week."}
        </p>
      </div>
    );
  }
  const timing = view.activeSession?.taskId === task.id;
  return (
    <div className={`panel next-hero ${slotLabel ? "slot-next" : ""}`}>
      <div className="row">
        <span className="eyebrow">{timing ? "In focus now" : slotLabel ? `Up next · ${slotLabel}` : "Up next"}</span>
        <Badge>{CATEGORY_LABEL[task.category]}</Badge>
        <span className="xs faint num">{minutes(task.estimatedMinutes)}</span>
      </div>
      <h2 title={task.title !== calmTitle(task.title) ? task.title : undefined}>{calmTitle(task.title)}</h2>
      {firstMove(task) ? (
        <>
          <p className="next-first-move">
            <span className="first-move">Start with:</span> {firstMove(task)}
          </p>
          {stepNotes(task.description) !== firstMove(task) && (
            <details className="step-notes">
              <summary className="xs muted">The whole step</summary>
              <p className="small muted selectable">{stepNotes(task.description)}</p>
            </details>
          )}
        </>
      ) : (
        task.description && !task.planStepId && <p className="muted selectable">{task.description}</p>
      )}
      <div className="row" style={{ marginTop: 14 }}>
        {!timing && <StartButton taskId={task.id} timerActive={!!view.activeSession} title={task.title} label="Start focus" variant="primary" size="lg" />}
        <Button icon="check" onClick={() => complete(task)}>
          Mark done
        </Button>
        <CopyPromptButton task={task} withLabel />
      </div>
    </div>
  );
}

const SLOT_ICON: Record<Slot, "sun" | "moon" | "plus"> = { workday: "sun", night: "moon", any: "plus" };

/** The day's line, featured (owner request 2026-12-09: "the quote is good, highlight it more"). */
function TodayQuote({ date }: { date: string }) {
  const q = quoteFor(date);
  return (
    <figure className="today-quote">
      <blockquote className="today-quote-text">
        <span className="today-quote-mark" aria-hidden>
          “
        </span>
        {q.text}
      </blockquote>
      {q.by && <figcaption className="today-quote-by">{q.by}</figcaption>}
    </figure>
  );
}

export function TodayPage() {
  const { data: view, error, reload } = useQuery(() => api.getToday());
  const { go } = useApp();
  const { run } = useAction();
  const [adding, setAdding] = useState(false);
  const [carry, setCarry] = useState(false);
  const [settingUp, setSettingUp] = useState(false);
  const [, setEveningTick] = useState(0);
  const nowTick = useNow(true, 30_000);
  const setup = useQuery(() => api.getStudySetup());
  const progress = useQuery(() => api.getProgress());
  const readiness = useQuery(() => api.getReadiness());
  // The setup nudge is for first use only: an uploaded plan already says where you are.
  const myPlan = useQuery(() => api.getMyPlan());
  if (error && !view) return <ErrorState error={error} onRetry={reload} />;
  if (!view) return <PageSkeleton />;

  const next = view.tasks.find((t) => t.id === view.nextTaskId);
  // "Any time" sits between Workday and Night (owner request 2026-12-08): extra work is done before the night blocks.
  const slots: Slot[] = ["workday", "any", "night"];
  // Won: every Workday and Night task is done or skipped, and at least one is done.
  const blocks = view.tasks.filter((t) => t.slot !== "any");
  const menu = view.planStyle === "menu";
  const goal = menu ? view.capacityMinutes : view.plannedMinutes;
  // Menu days (decision 0001) are won on time: the day's goal, not a list of blocks.
  const won = menu
    ? !view.restDay && !view.activeSession && view.capacityMinutes > 0 && view.completedMinutes >= view.capacityMinutes
    : blocks.length > 0 && blocks.every((t) => t.status !== "todo") && blocks.some((t) => t.status === "done");
  const nextTrack = myPlan.data?.tracks.find((t) => t.current);
  const nextPlan = nextTrack ? `${nextTrack.current}` : undefined;
  const remaining = view.tasks.filter((t) => t.status === "todo");
  // One focal card on Today (research 2026-12-07): the live session, else the evening ritual, else Up next.
  const finishBy = new Map<string, string>();
  for (const st of myPlan.data?.steps ?? []) {
    const f = splitFinishBy(st.notes).finishBy;
    if (f) finishBy.set(st.id, f);
  }
  const night = view.tasks.filter((t) => t.slot === "night" && t.status !== "skipped");
  const nightTodo = night.filter((t) => t.status === "todo");
  const showEvening =
    !menu &&
    view.currentSlot === "night" && nightTodo.length > 0 && night.every((t) => t.status === "todo" && t.sessionMinutes === 0) && eveningPending(view.date);
  const nowLabel = new Date(nowTick).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  // With an uploaded plan, the header says where the plan is, not the built-in roadmap (audit 2026-12-07).
  const hasPlan = (myPlan.data?.tracks.length ?? 0) > 0;
  const dayLabel = view.dayOff ? "Off" : view.restDay ? "Rest" : view.highDay ? "Bonus" : view.mode === "full" ? "Steady" : view.mode === "reduced" ? "Light" : "Minimum";
  // One slim progress line per card with a plan step (owner feedback 2026-12-09: two loud pills said the same
  // thing). Shown once the step has time on it, or when this card is long enough to reach the next step.
  const stepOf = new Map<string, StepBar>();
  for (const t of view.tasks) {
    if (t.status !== "todo" || t.id === view.activeSession?.taskId) continue;
    const st = stepInfo(view, t.id);
    if (!st) continue;
    const carried = view.stepProgress?.find((p) => p.taskId === t.id)?.creditMinutes ?? 0;
    const then = st.nextTitle && t.estimatedMinutes >= Math.max(st.left, 0) + 10 ? st.nextTitle : null;
    if (st.logged > 0 || then) stepOf.set(t.id, { done: st.logged, total: st.stepMinutes, carried, then });
  }
  // The same plan step can fill a Workday and a Night block: label them as sessions so they don't read as duplicates.
  const sessionOf = new Map<string, string>();
  const byStep = new Map<string, string[]>();
  for (const slot of slots) {
    for (const t of view.tasks.filter((x) => x.slot === slot && x.planStepId && x.status !== "skipped")) {
      byStep.set(t.planStepId!, [...(byStep.get(t.planStepId!) ?? []), t.id]);
    }
  }
  for (const ids of byStep.values()) {
    if (ids.length > 1) ids.forEach((id, i) => sessionOf.set(id, `Session ${i + 1} of ${ids.length}`));
  }

  return (
    <>
      <header className="today-head">
        <h1 className="page-title today-title">{longDate(view.date)}</h1>
        <Button variant="ghost" icon="roadmap" onClick={() => setSettingUp(true)}>
          Plan setup
        </Button>
        <p className="today-status num">
          <span className="today-level">{dayLabel} day</span>
          <span className="today-stat">
            <Icon name="clock" size={14} />
            {menu ? `${minutes(view.capacityMinutes)} goal` : `${minutes(view.plannedMinutes)} planned`}
          </span>
          {view.completedMinutes > 0 && (
            <span className="today-stat">
              <Icon name="check" size={14} />
              {minutes(view.completedMinutes)} done
            </span>
          )}
        </p>
        {/* Track positions are on each task card already (owner feedback 2026-12-09); without a plan, show the milestone. */}
        {!hasPlan && (
          <p className="page-sub today-milestone">
            {view.milestone
              ? `${view.milestone.phaseTitle} · ${view.milestone.title} (${view.milestone.itemsMet} of ${view.milestone.itemsTotal} at target)`
              : "Every milestone is met. Keep revising and run mock interviews."}
          </p>
        )}
        <TodayQuote date={view.date} />
      </header>

      {setup.data && !setup.data.setup.completed && myPlan.data && myPlan.data.tracks.length === 0 && (
        <div className="banner" role="note">
          <Icon name="roadmap" />
          <div className="grow">
            <strong>Tell Momentum where you are.</strong> Your DSA sheet position, the Java topics you already know and your capstone project. Today's plan
            updates from your answers.
          </div>
          <Button size="sm" variant="primary" onClick={() => setSettingUp(true)}>
            Set up plan
          </Button>
        </div>
      )}

      {readiness.data?.checkinDue && !view.restDay && (
        // The day before the weekly day off (owner 2026-12-11): rate readiness and plan the week, 10 minutes.
        <div className="banner" role="note">
          <Icon name="target" />
          <div className="grow">
            <strong>Weekly check-in, about 10 minutes.</strong> Rate your interview readiness and pick next week's Light days.
          </div>
          <Button size="sm" onClick={() => go("analytics", { tab: "review" })}>
            Start check-in
          </Button>
        </div>
      )}

      {view.returningAfterBreak && (
        <div className="banner" role="note">
          <Icon name="sun" />
          <div className="grow">
            <strong>Welcome back.</strong> Pick up where it's easiest. A Light day keeps things moving, and you can move up later.
          </div>
          {view.mode === "full" && (
            <Button size="sm" onClick={() => run(() => api.setDayLevel(view.date, "low"), LEVEL_DONE.low)}>
              Switch to Light
            </Button>
          )}
        </div>
      )}

      <div className="today-grid">
        <section aria-label="Today's plan">
          {view.activeSession ? (
            <LiveHero view={view} />
          ) : view.restDay ? (
            <RestCard view={view} />
          ) : menu ? (
            <StudyMenu view={view} />
          ) : showEvening ? (
            <EveningCard view={view} tasks={nightTodo} finishBy={finishBy} onDone={() => setEveningTick((n) => n + 1)} />
          ) : (
            <NextUp view={view} task={next} />
          )}
          {slots.map((slot) => {
            const list = view.tasks.filter((t) => t.slot === slot);
            if (list.length === 0) return null;
            // Workday and Night each show their own next task after their list (owner request 2026-12-07).
            const own = slot !== "any";
            const slotOpen = list.some((t) => t.status === "todo");
            const planned = list.filter((t) => t.status !== "skipped").reduce((s, t) => s + t.estimatedMinutes, 0);
            const open = list.filter((t) => t.status !== "skipped");
            const doneCount = open.filter((t) => t.status === "done").length;
            return (
              <div key={slot} className={`slot slot-${slot}`}>
                {view.currentSlot === slot && (
                  <div className="now-line" aria-hidden>
                    <span className="num">Now · {nowLabel}</span>
                  </div>
                )}
                <div className="slot-head">
                  <span className="slot-icon" aria-hidden>
                    <Icon name={SLOT_ICON[slot]} size={14} />
                  </span>
                  <span>{menu && slot === "any" ? "Today's sessions" : SLOT_LABEL[slot]}</span>
                  <span className="xs faint num">{minutes(planned)}</span>
                  {view.currentSlot === slot && <Badge tone="accent">Now</Badge>}
                  {open.length > 0 && (
                    <span className="slot-count xs num" aria-label={`${doneCount} of ${open.length} done`}>
                      <span className="slot-bar" aria-hidden>
                        <span style={{ transform: `scaleX(${doneCount / open.length})` }} />
                      </span>
                      {doneCount}/{open.length}
                    </span>
                  )}
                </div>
                {list.map((t, i) => (
                  <TaskRow
                    key={t.id}
                    index={i}
                    task={t}
                    today={view.date}
                    focusedTaskId={view.activeSession?.taskId ?? null}
                    timerActive={!!view.activeSession}
                    session={sessionOf.get(t.id)}
                    step={stepOf.get(t.id)}
                  />
                ))}
                {own && !slotOpen && (
                  <p className="slot-done xs muted">
                    <Icon name="check" size={12} /> {SLOT_LABEL[slot]} done for today.
                  </p>
                )}
              </div>
            );
          })}
          {won && <WonDay view={view} next={nextPlan} overtime={progress.data?.overtimeToday ?? 0} />}
          <div className="row" style={{ marginTop: 12 }}>
            <Button variant="ghost" icon="plus" onClick={() => setAdding(true)}>
              Add task
            </Button>
          </div>
        </section>

        <aside aria-label="Progress">
          <div className="aside-block">
            <CountdownCard />
          </div>

          {/* Today's numbers in one block (owner feedback 2026-12-11: fewer meters after office work). */}
          <div className="aside-block">
            <div className="xs faint" style={{ fontWeight: 600, textTransform: "uppercase", letterSpacing: "0.04em" }}>
              Today
            </div>
            <div className="row" style={{ alignItems: "baseline", margin: "6px 0 10px" }}>
              <span className="big-number num">{minutes(view.completedMinutes)}</span>
              {goal > 0 && <span className="muted num">of {minutes(goal)}</span>}
            </div>
            {goal > 0 && <Progress value={view.completedMinutes} max={goal} label="Time studied today" />}
            <div className="xs muted" style={{ marginTop: 8 }}>
              {view.restDay
                ? "Rest day: nothing is due and your streak holds."
                : menu
                  ? view.completedMinutes >= goal
                    ? "Goal met. Anything more is a bonus."
                    : `${minutes(goal - view.completedMinutes)} to go. Pick any card.`
                  : remaining.length > 0
                  ? `${plural(remaining.length, "task")} left.`
                  : view.completedMinutes > 0
                    ? "All done for today."
                    : ""}
              {view.completedMinutes > view.capacityMinutes && view.capacityMinutes > 0 && <> +{minutes(view.completedMinutes - view.capacityMinutes)} beyond the plan.</>}
            </div>
            <div style={{ marginTop: 14 }}>
              <StreakPanel compact streak={view.streak} week={view.week} minimum={view.minimumMinutes} />
            </div>
          </div>

          {!view.restDay && progress.data && progress.data.quests.length > 0 && (
            <details className="aside-block quest-fold">
              <summary className="xs muted">
                Quests · {progress.data.quests.filter((q) => q.done).length} of {progress.data.quests.length} done
              </summary>
              <QuestList quests={progress.data.quests} />
            </details>
          )}

          {(view.dsaDue > 0 || (view.itemsDue > 0 && !hasPlan) || view.carryoverCount > 0) && (
            <div className="aside-block stack-sm">
              {view.dsaDue > 0 && (
                <button className="link-btn row" onClick={() => go("dsa", { dsaFilter: { dueOnly: true } })}>
                  <Icon name="refresh" /> {plural(view.dsaDue, "DSA problem")} due for revision
                </button>
              )}
              {view.itemsDue > 0 && !hasPlan && (
                <button className="link-btn row" onClick={() => go("roadmap")}>
                  <Icon name="refresh" /> {plural(view.itemsDue, "topic")} due for revision
                </button>
              )}
              {view.carryoverCount > 0 && (
                <button className="link-btn row" onClick={() => setCarry(true)}>
                  <Icon name="clock" /> {plural(view.carryoverCount, "unfinished task")} from earlier
                </button>
              )}
            </div>
          )}

        </aside>
      </div>

      {adding && <TaskDialog date={view.date} onClose={() => setAdding(false)} />}
      {settingUp && <PlanSetupDialog onClose={() => setSettingUp(false)} />}
      {carry && <CarryoverDialog today={view.date} onClose={() => setCarry(false)} />}
    </>
  );
}
