import { useState } from "react";
import { Button } from "../../components/Button";
import { Dialog } from "../../components/Dialog";
import { Check, ChoiceCards, Field, TextArea, TextInput } from "../../components/Form";
import { api } from "../../lib/api";
import { CATEGORY_LABEL, minutes } from "../../lib/format";
import { useAction, useQuery } from "../../lib/store";
import type { Task, TopicOutcome } from "../../lib/types";
import { STEP_DONE_EVENT, type StepDone } from "../progress/StepMoment";

const PROMPTS: Partial<Record<Task["category"], string>> = {
  dsa: "Which questions you solved and whether you needed hints. Logging a problem in DSA is optional.",
  java: "What you wrote or can now explain, e.g. 'Wrote a generic Repository<T> with bounded types'.",
  lld: "Which step you finished and where the code or diagram lives.",
  spring: "What you built and how you tested it.",
  capstone: "The feature slice you finished, with a link to the commit or PR.",
  review: "What moved today, and one mistake to avoid tomorrow.",
};

/** Topics where the user sets the pace (the planner moves on only when told to). */
const PACED = new Set<Task["category"]>(["java", "backend", "interview"]);

/** Completing always records evidence; the session (if running) ends as completed. */
export function CompleteDialog({ task, startNext: startNextAsked = false, onClose }: { task: Task; startNext?: boolean; onClose: () => void }) {
  const today = useQuery(() => api.getToday());
  const { run, busy } = useAction();
  const active = today.data?.activeSession?.taskId === task.id ? today.data.activeSession : null;
  // Minutes past the task's planned time: they earn a bonus XP each (owner request 2026-12-08).
  const timedNow = () => task.sessionMinutes + (active ? Math.floor(active.elapsedSeconds / 60) : 0);
  const timed = task.sessionMinutes + (active ? Math.floor(active.elapsedSeconds / 60) : 0);
  const [evidence, setEvidence] = useState(task.evidence);
  const isStep = !!task.planStepId;
  const paced = isStep || (!!task.learningItemId && PACED.has(task.category) && !task.title.startsWith("Revise"));
  const topic = task.title.replace(/^[^:]+:\s*(continue\s+)?/, "");
  // Plan steps default to "continue" until the time logged on the step nears its estimate (audit 2026-12-07:
  // a preselected "done" after a partial session moved the plan ahead silently).
  const plan = useQuery(() => (isStep ? api.getMyPlan() : Promise.resolve(null)));
  const insight = useQuery(() => (isStep ? api.getAnalytics(28) : Promise.resolve(null)));
  const step = plan.data?.steps.find((s) => s.id === task.planStepId);
  const trackSteps = step ? plan.data!.steps.filter((s) => s.track === step.track) : [];
  const nextStep = step ? trackSteps[trackSteps.findIndex((s) => s.id === step.id) + 1] : undefined;
  const track = step ? insight.data?.tracks.find((t) => t.track === step.track) : undefined;
  const loggedOnStep = (track?.currentStep === step?.title ? (track?.currentSpent ?? 0) : 0) + (active ? Math.floor(active.elapsedSeconds / 60) : 0);
  const nearlyDone = !!step?.minutes && loggedOnStep >= step.minutes * 0.9;
  // "Finish and start the next step" opens this dialog already set to Done (owner request 2026-12-08).
  const [outcomeEdit, setOutcome] = useState<"continue" | "move_on" | null>(startNextAsked ? "move_on" : null);
  const outcome = outcomeEdit ?? (isStep && !nearlyDone ? "continue" : "move_on");
  const [addNext, setAddNext] = useState(false);
  const [startNext, setStartNext] = useState(startNextAsked);
  const isDsa = task.category === "dsa";
  const setup = useQuery(() => (isDsa ? api.getStudySetup() : Promise.resolve(null)));
  const [position, setPosition] = useState<string | null>(null);
  const dsaPosition = position ?? setup.data?.setup.dsaPosition ?? "";
  // Untouched (null) = follow the timer once Today has loaded: timed work needs no manual minutes,
  // untimed work defaults to the estimate. Never double-counts timer minutes.
  const [manualEdit, setManualEdit] = useState<string | null>(null);
  const suggested = !today.data ? "" : String(timed > 0 ? task.manualMinutes : task.estimatedMinutes);
  const manual = manualEdit ?? suggested;
  const setManual = setManualEdit;
  const manualNum = Number(manual);
  const valid = !!today.data && evidence.trim().length >= 3 && manual !== "" && Number.isInteger(manualNum) && manualNum >= 0 && manualNum <= 600;
  // The next step gets what this card has left (tasks.rs continue_with_next_step rounds the used time up to 5 min).
  const used = Math.max(5, Math.ceil((timed + (Number.isInteger(manualNum) ? manualNum : 0)) / 5) * 5);
  const handOn = task.estimatedMinutes - used;
  const carryOn = isStep && outcome === "move_on" && !!nextStep && startNext;

  const submit = async () => {
    const extra = Math.max(0, timedNow() - task.estimatedMinutes);
    if (busy || !valid) return; // Enter / Cmd+Enter twice must not complete twice (review 2026-12-08)
    const topicOutcome: TopicOutcome | undefined = paced ? (outcome === "continue" ? "continue" : addNext ? "move_on_add_next" : "move_on") : undefined;
    // Plan steps and built-in topics read differently; the old copy named "Java" for every track.
    const unit = isStep ? "step" : "topic";
    const done =
      topicOutcome === "continue"
        ? `Saved. This ${unit} stays on your plan for the next session.`
        : topicOutcome === "move_on_add_next"
          ? `Completed. The next ${unit} is on today's list.`
          : topicOutcome === "move_on"
            ? `Completed. The next ${unit} comes up in your next ${CATEGORY_LABEL[task.category]} block.`
            : "Completed with evidence.";
    const r = await run(
      () =>
        api.completeTask({
          taskId: task.id,
          evidence,
          manualMinutes: manualNum,
          topicOutcome,
          dsaPosition: isDsa && position !== null ? position : undefined,
          startNext: carryOn || undefined,
        }),
      carryOn
        ? `Step done. Timer started on the next step: ${nextStep!.title}.`
        : extra > 0
          ? `${done} You went ${minutes(extra)} beyond the plan: +${extra} bonus XP.`
          : done,
    );
    if (r && step && topicOutcome && topicOutcome !== "continue") {
      // Finishing a plan step is one of the three moments that get a celebration (research 2026-12-07, R5).
      const t = plan.data?.tracks.find((x) => x.track === step.track);
      const detail: StepDone = {
        track: step.track,
        title: step.title,
        done: Math.min((t?.done ?? 0) + 1, t?.total ?? trackSteps.length),
        total: t?.total ?? trackSteps.length,
        next: nextStep?.title ?? null,
      };
      window.dispatchEvent(new CustomEvent<StepDone>(STEP_DONE_EVENT, { detail }));
    }
    if (r) onClose();
  };

  return (
    <Dialog
      title="Complete with evidence"
      description={task.title}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" icon="check" disabled={!valid || busy} onClick={submit}>
            {carryOn ? "Complete and start next" : "Complete task"}
          </Button>
        </>
      }
    >
      <form
        className="stack"
        onSubmit={(e) => {
          e.preventDefault();
          if (valid) void submit();
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && valid) void submit();
        }}
      >
        <Field label="What did you produce or learn?" hint={PROMPTS[task.category] ?? "One honest line is enough."}>
          {(id) => <TextArea id={id} data-autofocus value={evidence} onChange={(e) => setEvidence(e.target.value)} rows={3} />}
        </Field>
        {paced && (
          <>
            <ChoiceCards
              name="topic-outcome"
              legend={isStep ? `Is this step done? ${topic}` : `Where are you with ${topic}?`}
              value={outcome}
              onChange={setOutcome}
              options={[
                isStep
                  ? {
                      value: "continue",
                      label: "Not finished: continue next session",
                      hint: step?.minutes
                        ? `About ${minutes(loggedOnStep)} logged of ${minutes(step.minutes)} estimated. The step stays on your plan until you say it's done.`
                        : "The same step stays on your plan until you say it's done.",
                    }
                  : { value: "continue", label: "Not finished: continue next session", hint: "The same topic stays on your plan until you say it's done." },
                isStep
                  ? {
                      value: "move_on",
                      label: "Done: show the next step",
                      hint: nextStep ? `Next up: ${nextStep.title}. You can untick a step in My plan.` : "This was the last step of the track.",
                    }
                  : { value: "move_on", label: "Understood: move to the next topic", hint: "It comes back later as a short revision." },
              ]}
            />
            {outcome === "move_on" && isStep && nextStep && (
              <Check
                label="Start the next step now"
                hint={
                  handOn >= 5
                    ? `${nextStep.title} gets the ${minutes(handOn)} left on this card and its timer starts. Today's total time stays the same.`
                    : `${nextStep.title} starts now. This card's time is used up, so these are extra minutes (double XP).`
                }
                checked={startNext}
                onChange={setStartNext}
              />
            )}
            {outcome === "move_on" && !carryOn && (!isStep || nextStep) && (
              <Check label={`I still have time: add the next ${isStep ? "step" : "topic"} to today`} checked={addNext} onChange={setAddNext} />
            )}
          </>
        )}
        {isDsa && (
          <Field label="Where did you stop on the sheet?" hint="Optional. Shown on your next DSA task, e.g. 'Step 3.2, arrays medium, question 4'.">
            {(id) => <TextInput id={id} value={dsaPosition} maxLength={200} onChange={(e) => setPosition(e.target.value)} />}
          </Field>
        )}
        <Field
          label="Minutes studied without the timer"
          hint={timed > 0 ? `${minutes(timed)} already recorded by the focus timer.` : "Nothing was timed for this task."}
        >
          {(id) => <TextInput id={id} type="number" min={0} max={600} value={manual} onChange={(e) => setManual(e.target.value)} style={{ width: 120 }} />}
        </Field>
      </form>
    </Dialog>
  );
}
