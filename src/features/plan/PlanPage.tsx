import { useState } from "react";
import { Badge, EmptyState, ErrorState, PageSkeleton, Progress } from "../../components/Display";
import { Button } from "../../components/Button";
import { Confirm } from "../../components/Dialog";
import { api } from "../../lib/api";
import { minutes, shortDate, studyToday } from "../../lib/format";
import { Icon } from "../../components/Icon";
import { Ring } from "../../components/Ring";
import { finishByDate, splitFinishBy } from "../../lib/planDates";
import { useAction, useQuery } from "../../lib/store";
import type { MyPlanView, PlanStep, PlanTrackSummary } from "../../lib/types";
import { PlanUpload, TRACK_LABEL } from "../setup/PlanUpload";
import "../setup/setup.css";
import "./plan.css";

/** The step Today is working on: the one in progress, else the first not done (same rule as the planner). */
function currentId(steps: PlanStep[]): string | undefined {
  return (steps.find((s) => s.status === "doing") ?? steps.find((s) => s.status === "todo"))?.id;
}

type StepState = "done" | "now" | "todo";

/** One stop on the track's path (research 2026-12-07, R4). The node is the checkbox: filled = done, the
 *  bright ringed node = the step on Today (ring = time logged against its estimate), hollow = still ahead. */
function StepRow({
  step,
  n,
  state,
  spent,
  today,
  busy,
  onToggle,
}: {
  step: PlanStep;
  n: number;
  state: StepState;
  spent: number;
  today: string;
  busy: boolean;
  onToggle: (done: boolean) => void;
}) {
  const done = state === "done";
  const { finishBy, rest } = splitFinishBy(step.notes);
  const due = finishBy ? finishByDate(finishBy, today) : null;
  const late = !done && !!due && due < today;
  const dueToday = !done && due === today;
  return (
    <li className={`path-step is-${state} cat-${step.track}`}>
      <button
        type="button"
        role="checkbox"
        aria-checked={done}
        aria-label={`${done ? "Untick" : "Tick"} step ${n}: ${step.title}`}
        className="path-node"
        disabled={busy}
        onClick={() => onToggle(!done)}
      >
        {state === "now" && <Ring value={spent} max={step.minutes ?? 0} size={34} stroke={3} className="path-ring" />}
        <span className="path-dot">{done ? <Icon name="check" size={12} /> : <span className="num">{n}</span>}</span>
      </button>
      <div className="path-body">
        <div className="path-title-row">
          <span className="plan-step-title">{step.title}</span>
          {state === "now" && <Badge tone="accent">On Today</Badge>}
          {finishBy && !done && (
            <span className={`due-chip xs ${late ? "is-late" : ""} ${dueToday ? "is-today" : ""}`}>
              {late ? `Was due ${finishBy}` : dueToday ? "Due today" : `by ${finishBy}`}
            </span>
          )}
          {done && step.doneOn && <span className="xs faint num">Done {shortDate(step.doneOn)}</span>}
        </div>
        {(step.minutes || rest) && (
          <span className="plan-step-meta xs muted">
            {step.minutes ? (
              <span className="num">
                {state === "now" && spent > 0 ? `${minutes(spent)} of ${minutes(step.minutes)}` : minutes(step.minutes)}
              </span>
            ) : null}
            {step.minutes && rest ? " · " : null}
            {rest}
          </span>
        )}
      </div>
      {/* A clear way to tick any step, not only the circle (owner request 2026-12-10). */}
      <div className="path-actions">
        {done ? (
          <Button size="sm" variant="ghost" disabled={busy} onClick={() => onToggle(false)} aria-label={`Undo: mark step ${n} not done`}>
            Undo
          </Button>
        ) : (
          <Button size="sm" variant={state === "now" ? "default" : "ghost"} icon="check" disabled={busy} onClick={() => onToggle(true)} aria-label={`Mark step ${n} done: ${step.title}`}>
            Mark done
          </Button>
        )}
      </div>
    </li>
  );
}

/** One track as a path of steps; used on My plan and on the track's own page (DSA). */
export function TrackSection({ track, plan, hideHeading }: { track: PlanTrackSummary; plan: MyPlanView; hideHeading?: boolean }) {
  const { run, busy } = useAction();
  const insights = useQuery(() => api.getAnalytics(28));
  const steps = plan.steps.filter((s) => s.track === track.track);
  const now = currentId(steps);
  const name = TRACK_LABEL[track.track] ?? track.track;
  const today = studyToday();
  const t = insights.data?.tracks.find((x) => x.track === track.track);
  const last = steps.length > 0 ? splitFinishBy(steps[steps.length - 1]!.notes).finishBy : null;
  return (
    <section className={`plan-section cat-${track.track}`} aria-label={`${name} plan`}>
      <div className="plan-section-head">
        {!hideHeading && <h2>{name}</h2>}
        <span className="xs muted num">
          {track.done} of {track.total} done · {track.total > 0 ? Math.round((track.done / track.total) * 100) : 0}%
          {last && track.done < track.total ? ` · track done by ${last}` : ""}
        </span>
        <div className="plan-section-meter">
          <Progress value={track.done} max={track.total} label={`${name}: ${track.done} of ${track.total} steps done`} />
        </div>
      </div>
      <ol className="panel path">
        {steps.map((s, i) => (
          <StepRow
            key={s.id}
            step={s}
            n={i + 1}
            state={s.status === "done" ? "done" : s.id === now ? "now" : "todo"}
            spent={s.id === now && t?.currentStep === s.title ? t.currentSpent : 0}
            today={today}
            busy={busy}
            onToggle={(d) => void run(() => api.setPlanStepStatus(s.id, d ? "done" : "todo"), d ? `Marked done: ${s.title}` : `Back on your plan: ${s.title}`)}
          />
        ))}
      </ol>
    </section>
  );
}

export default function PlanPage() {
  const { data, error, reload } = useQuery(() => api.getMyPlan());
  const { run, busy } = useAction();
  const [resetting, setResetting] = useState(false);
  const [uploading, setUploading] = useState(false);

  if (error && !data) return <ErrorState error={error} onRetry={reload} />;
  if (!data) return <PageSkeleton />;

  const anyProgress = data.steps.some((s) => s.status !== "todo");

  return (
    <>
      <header className="page-head">
        <div>
          <h1 className="page-title">My plan</h1>
          <p className="page-sub" style={{ maxWidth: 640 }}>
            Tick a step when it's finished. Today always shows the first unticked step of each track, so unticking a step puts it back on Today.
          </p>
        </div>
        {data.steps.length > 0 && (
          <div className="row">
            <Button disabled={busy || !anyProgress} onClick={() => setResetting(true)}>
              Start from today
            </Button>
            <Button variant={uploading ? "default" : "ghost"} icon="arrowRight" onClick={() => setUploading((u) => !u)}>
              {uploading ? "Hide upload" : "Upload plan…"}
            </Button>
          </div>
        )}
      </header>

      {data.steps.length === 0 ? (
        <>
          <div className="panel">
            <EmptyState title="No plan uploaded yet">Upload your plan CSV below. Each track then runs on Today one step after another.</EmptyState>
          </div>
          <div className="panel plan-upload-panel">
            <PlanUpload />
          </div>
        </>
      ) : (
        <>
          {uploading && (
            <div className="panel plan-upload-panel">
              <PlanUpload />
            </div>
          )}
          {data.tracks.map((t) => (
            <TrackSection key={t.track} track={t} plan={data} />
          ))}
        </>
      )}

      {resetting && (
        <Confirm
          title="Start the plan from today?"
          body="Every tick is cleared, so each track starts again at step 1 and Today shows step 1. Tasks you already finished stay in your history."
          confirmLabel="Start from today"
          onConfirm={() => run(() => api.resetPlanProgress(), "Plan restarted. Today shows step 1 of each track.")}
          onClose={() => setResetting(false)}
        />
      )}
    </>
  );
}
