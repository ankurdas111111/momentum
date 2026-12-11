import { useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { api } from "../../lib/api";
import { buildCoachPrompt, copyText } from "../../lib/coachPrompt";
import { toast, useQuery } from "../../lib/store";
import type { ReadinessView, Task, TaskCategory, TodayView } from "../../lib/types";

/** The readiness area a task belongs to (HLD topics live in the backend track). */
function areaOf(task: Task | undefined, readiness: ReadinessView | undefined) {
  if (!task || !readiness) return null;
  const byCategory: Partial<Record<TaskCategory, string>> = { dsa: "dsa", java: "java", lld: "lld", spring: "spring", backend: "backend" };
  const key = /\b(HLD|system design|CAP|back-of-envelope)\b/i.test(task.title) ? "hld" : byCategory[task.category];
  const a = readiness.areas.find((x) => x.key === key);
  return a && a.score != null ? { label: a.label, score: a.score } : null;
}

function energyOf(view: TodayView | undefined): "light" | "steady" | "bonus" {
  if (view?.highDay) return "bonus";
  return view?.mode === "full" ? "steady" : "light";
}

/** Returns a copy function: a time-boxed Claude prompt for a task, using the time left when it is the task in focus. */
function useCoachCopy() {
  const today = useQuery(() => api.getToday());
  const setup = useQuery(() => api.getStudySetup());
  const prefs = useQuery(() => api.getPreferences());
  const readiness = useQuery(() => api.getReadiness());
  const s = today.data?.activeSession;
  const fetched = useRef({ at: Date.now(), elapsed: 0 });
  useEffect(() => {
    fetched.current = { at: Date.now(), elapsed: s?.elapsedSeconds ?? 0 };
  }, [s?.elapsedSeconds, s?.state, s?.id]);

  return (task: Task | undefined, title: string) => {
    const now = new Date();
    let minutes = task?.estimatedMinutes ?? 30;
    let overPlanned: number | undefined;
    if (s && (task ? s.taskId === task.id : true)) {
      const elapsed = fetched.current.elapsed + (s.state === "running" ? (now.getTime() - fetched.current.at) / 1000 : 0);
      minutes = s.plannedMinutes - elapsed / 60;
      if (minutes < 5) {
        minutes = 10;
        overPlanned = s.plannedMinutes;
      }
    }
    const sp = task ? today.data?.stepProgress?.find((p) => p.taskId === task.id) : undefined;
    const text = buildCoachPrompt({
      title,
      description: task?.description ?? "",
      category: task?.category ?? null,
      minutes,
      overPlanned,
      now,
      setup: setup.data?.setup,
      planStep: !!task?.planStepId,
      profile: prefs.data?.profile,
      progress: sp ? { earlierSessions: sp.earlierSessions, loggedMinutes: sp.loggedMinutes, lastEvidence: sp.lastEvidence, lastOn: sp.lastOn } : null,
      readiness: areaOf(task, readiness.data),
      energy: energyOf(today.data),
    });
    return copyText(text).then(
      () => {
        toast("Prompt copied. Paste it into a new Claude chat.");
        return true;
      },
      () => {
        toast("Couldn't copy to the clipboard. Try again.", "error");
        return false;
      },
    );
  };
}

function useFlag(): [boolean, () => void] {
  const [on, setOn] = useState(false);
  useEffect(() => {
    if (!on) return;
    const t = setTimeout(() => setOn(false), 2000);
    return () => clearTimeout(t);
  }, [on]);
  return [on, () => setOn(true)];
}

/** Small copy button for one task (task rows and the Up next card). */
export function CopyPromptButton({ task, withLabel }: { task: Task; withLabel?: boolean }) {
  const copy = useCoachCopy();
  const [copied, flash] = useFlag();
  return (
    <button
      type="button"
      className={`btn btn-ghost btn-sm copy-prompt ${withLabel ? "" : "icon-btn"}`}
      aria-label={`Copy Claude prompt for ${task.title}`}
      title="Copy a time-boxed Claude prompt for this task"
      onClick={() => void copy(task, task.title).then((ok) => ok && flash())}
    >
      <Icon name={copied ? "check" : "copy"} size={14} />
      {withLabel && (copied ? "Copied" : "Copy Claude prompt")}
    </button>
  );
}

/** Always in the sidebar: copies the prompt for the task in focus, or the next task. */
export function CoachPromptButton() {
  const today = useQuery(() => api.getToday());
  const copy = useCoachCopy();
  const [copied, flash] = useFlag();
  const view = today.data;
  const s = view?.activeSession;
  const task = view?.tasks.find((t) => t.id === (s?.taskId ?? view.nextTaskId));
  const title = s ? s.taskTitle : task?.title;
  if (!view || !title) return null;

  return (
    <button className="nav-item coach-btn" onClick={() => void copy(task, title).then((ok) => ok && flash())} title={`Copies a time-boxed Claude prompt for: ${title}`}>
      <span className="nav-icon" aria-hidden>
        <Icon name={copied ? "check" : "copy"} size={17} />
      </span>
      <span className="coach-text">
        <span>{copied ? "Copied" : "Copy Claude prompt"}</span>
        <span className="coach-task xs faint truncate">
          {s ? "In focus" : "Up next"}: {title}
        </span>
      </span>
    </button>
  );
}
