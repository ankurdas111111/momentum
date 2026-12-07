import type { TodayView } from "./types";

export type StepInfo = {
  stepMinutes: number;
  /** Time on the step so far, including `runningMinutes`. */
  logged: number;
  /** Minutes still estimated for the step (negative when past the estimate). */
  left: number;
  /** Minutes the step still had when the current session started. */
  leftAtStart: number;
  nextTitle: string | null;
};

/** How far an open plan-step task's step has got, from Today's stepProgress (earlier days included). */
export function stepInfo(view: TodayView | undefined, taskId: string | undefined, runningMinutes = 0): StepInfo | null {
  const p = view?.stepProgress?.find((x) => x.taskId === taskId);
  if (!p || !p.stepMinutes) return null;
  const logged = p.loggedMinutes + runningMinutes;
  return { stepMinutes: p.stepMinutes, logged, left: p.stepMinutes - logged, leftAtStart: p.stepMinutes - p.loggedMinutes, nextTitle: p.nextTitle };
}
