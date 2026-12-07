import { useState } from "react";
import { useApp } from "../../app/nav";
import { Button } from "../../components/Button";
import { Badge, ErrorState, PageSkeleton, Progress } from "../../components/Display";
import { Icon } from "../../components/Icon";
import { api } from "../../lib/api";
import { CATEGORY_LABEL, longDate, minutes, plural } from "../../lib/format";
import { useAction, useQuery } from "../../lib/store";
import type { Slot, Task, TodayView } from "../../lib/types";
import { LEVEL_DONE } from "./DayLevelSwitch";
import { CopyPromptButton } from "../focus/CoachPromptButton";
import { PlanSetupDialog } from "../setup/PlanSetupDialog";
import { CountdownCard, QuestList } from "../progress/widgets";
import { quoteFor } from "../../lib/quotes";
import { CarryoverDialog } from "./CarryoverDialog";
import { StreakPanel } from "./StreakPanel";
import { TaskDialog } from "./TaskDialog";
import { StartButton, TaskRow } from "./TaskRow";
import { EveningCard, LiveHero } from "./LiveHero";
import { WonDay } from "./WonDay";
import { eveningPending } from "../../lib/evening";
import { useNow } from "../../hooks/useNow";
import { splitFinishBy } from "../../lib/planDates";
import { stepInfo } from "../../lib/steps";
import { TRACK_LABEL } from "../setup/PlanUpload";

const SLOT_LABEL: Record<Slot, string> = { workday: "Workday", night: "Night", any: "Any time" };


function NextUp({ view, task, slotLabel }: { view: TodayView; task: Task | undefined; slotLabel?: string }) {
  const { complete } = useApp();
  if (!task) {
    const done = view.tasks.some((t) => t.status === "done");
    return (
      <div className="panel next-hero">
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
      <h2>{task.title}</h2>
      {task.description && <p className="muted selectable">{task.description}</p>}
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

function TodayQuote({ date }: { date: string }) {
  const q = quoteFor(date);
  return (
    <p className="page-quote small">
      “{q.text}”{q.by && <span className="muted"> · {q.by}</span>}
    </p>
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
  // The setup nudge is for first use only: an uploaded plan already says where you are.
  const myPlan = useQuery(() => api.getMyPlan());
  if (error && !view) return <ErrorState error={error} onRetry={reload} />;
  if (!view) return <PageSkeleton />;

  const next = view.tasks.find((t) => t.id === view.nextTaskId);
  // "Any time" sits between Workday and Night (owner request 2026-12-08): extra work is done before the night blocks.
  const slots: Slot[] = ["workday", "any", "night"];
  // Won: every Workday and Night task is done or skipped, and at least one is done.
  const blocks = view.tasks.filter((t) => t.slot !== "any");
  const won = blocks.length > 0 && blocks.every((t) => t.status !== "todo") && blocks.some((t) => t.status === "done");
  const nextTrack = myPlan.data?.tracks.find((t) => t.current);
  const nextPlan = nextTrack ? `${nextTrack.current}` : undefined;
  const minPos = view.capacityMinutes > 0 ? Math.min(100, (view.minimumMinutes / view.capacityMinutes) * 100) : 0;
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
    view.currentSlot === "night" && nightTodo.length > 0 && night.every((t) => t.status === "todo" && t.sessionMinutes === 0) && eveningPending(view.date);
  const nowLabel = new Date(nowTick).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  // With an uploaded plan, the header says where the plan is, not the built-in roadmap (audit 2026-12-07).
  const hasPlan = (myPlan.data?.tracks.length ?? 0) > 0;
  // Only tracks that are moving: started ones and the ones on today's list (not every future track).
  const todayCats = new Set(view.tasks.map((t) => t.category as string));
  const planTracks = (myPlan.data?.tracks ?? []).filter((t) => t.current && (t.done > 0 || todayCats.has(t.track)));
  const planLine =
    planTracks.length > 0
      ? `Your plan: ${planTracks.map((t) => `${TRACK_LABEL[t.track] ?? t.track} step ${Math.min(t.done + 1, t.total)} of ${t.total}`).join(" · ")}`
      : null;
  // Extra time on a finished card was taken off the next open card of the same track (planner.rs
  // credit_extra_time): say so on that card, so a shorter card isn't a mystery.
  const creditOf = new Map<string, number>();
  const extraByCat = new Map<string, number>();
  for (const t of view.tasks) {
    const over = t.status === "done" ? t.sessionMinutes + t.manualMinutes - t.estimatedMinutes : 0;
    if (over > 0) extraByCat.set(t.category, (extraByCat.get(t.category) ?? 0) + over);
  }
  for (const slot of slots) {
    for (const t of view.tasks.filter((x) => x.slot === slot && x.status === "todo" && x.sessionMinutes === 0)) {
      const left = extraByCat.get(t.category) ?? 0;
      if (left > 0) {
        creditOf.set(t.id, left);
        extraByCat.set(t.category, 0);
      }
    }
  }
  // Time already on a card's plan step (earlier days too): the card says how much is left and what follows,
  // so the block's time can run on into the next step (owner request 2026-12-08).
  const stepNoteOf = new Map<string, string>();
  for (const t of view.tasks) {
    if (t.status !== "todo" || t.id === view.activeSession?.taskId) continue;
    const st = stepInfo(view, t.id);
    if (!st) continue;
    const then = st.nextTitle && t.estimatedMinutes >= Math.max(st.left, 0) + 10 ? `, then ${st.nextTitle}` : "";
    if (st.logged > 0 && st.left > 0) stepNoteOf.set(t.id, `${minutes(st.logged)} of ${minutes(st.stepMinutes)} done · ${minutes(st.left)} left${then}`);
    else if (st.logged > 0) stepNoteOf.set(t.id, `Step estimate reached${st.nextTitle ? `: finish it, then ${st.nextTitle}` : ""}`);
    else if (then) stepNoteOf.set(t.id, `${minutes(st.stepMinutes)} step${then}`);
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
      <header className="page-head">
        <div>
          <h1 className="page-title">{longDate(view.date)}</h1>
          <p className="page-sub">
            {planLine ??
              (view.milestone
                ? `${view.milestone.phaseTitle} · ${view.milestone.title} (${view.milestone.itemsMet} of ${view.milestone.itemsTotal} at target)`
                : "Every milestone is met. Keep revising and run mock interviews.")}
          </p>
          <TodayQuote date={view.date} />
        </div>
        <div className="row">
          <Button variant="ghost" icon="roadmap" onClick={() => setSettingUp(true)}>
            Plan setup
          </Button>

        </div>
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

      {view.returningAfterBreak && (
        <div className="banner" role="note">
          <Icon name="sun" />
          <div className="grow">
            <strong>Welcome back.</strong> Pick up where it's easiest. A Low day keeps things moving, and you can move up later.
          </div>
          {view.mode === "full" && (
            <Button size="sm" onClick={() => run(() => api.setDayLevel(view.date, "low"), LEVEL_DONE.low)}>
              Switch to Low
            </Button>
          )}
        </div>
      )}

      <div className="today-grid">
        <section aria-label="Today's plan">
          {view.activeSession ? (
            <LiveHero view={view} />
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
                  <span>{SLOT_LABEL[slot]}</span>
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
                    credit={creditOf.get(t.id)}
                    stepNote={stepNoteOf.get(t.id)}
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
          {progress.data && progress.data.quests.length > 0 && (
            <div className="aside-block">
              <QuestList quests={progress.data.quests} />
            </div>
          )}
          <div className="aside-block">
            <div className="xs faint" style={{ fontWeight: 600, textTransform: "uppercase", letterSpacing: "0.04em" }}>
              Studied today
            </div>
            <div className="row" style={{ alignItems: "baseline", margin: "6px 0 10px" }}>
              <span className="big-number num">{view.completedMinutes}</span>
              <span className="muted num">of {view.capacityMinutes} min</span>
            </div>
            <div className="min-marker" style={{ ["--min-pos" as string]: `${minPos}%` }}>
              <Progress value={view.completedMinutes} max={view.capacityMinutes} label="Minutes studied today" />
            </div>
            <div className="xs muted" style={{ marginTop: 8 }}>
              {view.completedMinutes >= view.minimumMinutes
                ? `Minimum of ${view.minimumMinutes} min met.`
                : `Minimum is ${view.minimumMinutes} min (the mark on the bar).`}{" "}
              {plural(remaining.length, "task")} left · {minutes(remaining.reduce((s, t) => s + t.estimatedMinutes, 0))} planned.
            </div>
            {(view.completedMinutes > view.capacityMinutes || (progress.data?.overtimeToday ?? 0) > 0) && (
              // Extra effort is visible, not just counted (owner request 2026-12-08).
              <div className="beyond-plan small">
                <Icon name="award" size={14} />
                <span>
                  {view.completedMinutes > view.capacityMinutes && <>+{minutes(view.completedMinutes - view.capacityMinutes)} beyond today's plan. </>}
                  {(progress.data?.overtimeToday ?? 0) > 0 && <>+{progress.data!.overtimeToday} bonus XP for extra time.</>}
                </span>
              </div>
            )}
          </div>

          <div className="aside-block">
            <StreakPanel streak={view.streak} week={view.week} minimum={view.minimumMinutes} />
          </div>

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
