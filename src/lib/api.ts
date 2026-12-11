import { dataVersion } from "./store";
// Typed wrappers over the Rust commands. Every command rejects with { kind, message } (AppError).
import { invoke } from "@tauri-apps/api/core";
import type * as T from "./types";

export class AppError extends Error {
  constructor(
    public kind: string,
    message: string,
  ) {
    super(message);
  }
}

async function call<R>(cmd: string, args?: Record<string, unknown>): Promise<R> {
  try {
    return await invoke<R>(cmd, args);
  } catch (e) {
    if (e && typeof e === "object" && "message" in e) {
      const err = e as { kind?: string; message: string };
      throw new AppError(err.kind ?? "unknown", err.message);
    }
    throw new AppError("unknown", String(e));
  }
}

/** Concurrent identical reads share one IPC call (several components read Today at once). */
const inflight = new Map<string, Promise<unknown>>();
function shared<R>(name: string, fn: () => Promise<R>): Promise<R> {
  // Keyed by data version (review 2026-12-08): a read started after a change gets its own fresh call
  // instead of the pre-change result of a read that was still in flight.
  const key = `${name}@${dataVersion()}`;
  const existing = inflight.get(key) as Promise<R> | undefined;
  if (existing) return existing;
  const p = fn().finally(() => inflight.delete(key));
  inflight.set(key, p);
  return p;
}

export const api = {
  // today & tasks
  getToday: () => shared("get_today", () => call<T.TodayView>("get_today")),
  setDayMode: (date: string, mode: T.StudyMode) => call<void>("set_day_mode", { date, mode }),
  createTask: (input: T.NewTask) => call<T.Task>("create_task", { input }),
  updateTask: (id: string, patch: T.TaskPatch) => call<T.Task>("update_task", { id, patch }),
  completeTask: (input: T.CompleteTaskInput) => call<T.Task>("complete_task", { input }),
  reopenTask: (id: string) => call<T.Task>("reopen_task", { id }),
  skipTask: (id: string) => call<T.Task>("skip_task", { id }),
  moveTask: (id: string, date: string | null, slot?: T.Slot) => call<T.Task>("move_task", { id, date, slot: slot ?? null }),
  deleteTask: (id: string) => call<void>("delete_task", { id }),
  reorderTasks: (ids: string[]) => call<void>("reorder_tasks", { ids }),
  listCarryover: () => call<T.Task[]>("list_carryover"),
  listBacklog: () => call<T.Task[]>("list_backlog"),
  listDayTasks: (date: string) => call<T.Task[]>("list_day_tasks", { date }),

  getStudySetup: () => shared("get_study_setup", () => call<T.StudySetupView>("get_study_setup")),
  saveStudySetup: (input: T.StudySetupInput) => call<T.StudySetupView>("save_study_setup", { input }),
  requestAttention: () => call<void>("request_attention"),
  getMyPlan: () => shared("get_my_plan", () => call<T.MyPlanView>("get_my_plan")),
  getProgress: () => shared("get_progress", () => call<T.ProgressView>("get_progress")),
  setTargetDate: (date: string) => call<void>("set_target_date", { date }),
  setDayLevel: (date: string, level: T.DayLevel) => call<void>("set_day_level", { date, level }),
  addBonusSession: (date: string) => call<void>("add_bonus_session", { date }),
  previewPlanCsv: (text: string) => call<T.PlanImport>("preview_plan_csv", { text }),
  importPlanCsv: (text: string) => call<T.PlanImport>("import_plan_csv", { text }),
  clearPlanTrack: (track: string) => call<void>("clear_plan_track", { track }),
  setPlanStepStatus: (id: string, status: T.StepStatus) => call<void>("set_plan_step_status", { id, status }),
  resetPlanProgress: () => call<void>("reset_plan_progress"),
  savePlanSample: (path: string) => call<void>("save_plan_sample", { path }),

  // focus
  startFocus: (taskId: string) => call<void>("start_focus", { taskId }),
  pauseFocus: () => call<void>("pause_focus"),
  resumeFocus: () => call<void>("resume_focus"),
  stopFocus: () => call<void>("stop_focus"),
  abandonFocus: () => call<void>("abandon_focus"),

  // roadmap & learning items
  getRoadmap: () => call<T.PhaseView[]>("get_roadmap"),
  listItems: (kinds: T.ItemKind[]) => call<T.LearningItem[]>("list_items", { kinds }),
  getItem: (id: string) => call<T.LearningItem>("get_item", { id }),
  getLadders: () => call<T.LadderInfo[]>("get_ladders"),
  updateItem: (id: string, patch: T.ItemPatch) => call<T.LearningItem>("update_item", { id, patch }),
  reviewItem: (id: string, confidence: number) => call<T.LearningItem>("review_item", { id, confidence }),
  createItem: (input: T.NewItem) => call<T.LearningItem>("create_item", { input }),
  deleteItem: (id: string) => call<void>("delete_item", { id }),

  // DSA
  getDsa: (filter: T.DsaFilter) => call<T.DsaOverview>("get_dsa", { filter }),
  createProblem: (input: T.NewProblem) => call<T.DsaProblem>("create_problem", { input }),
  updateProblem: (id: string, patch: T.ProblemPatch) => call<T.DsaProblem>("update_problem", { id, patch }),
  deleteProblem: (id: string) => call<void>("delete_problem", { id }),
  listAttempts: (problemId: string) => call<T.DsaAttempt[]>("list_attempts", { problemId }),
  logAttempt: (input: T.NewAttempt) => call<T.DsaProblem>("log_attempt", { input }),

  // insights
  getAnalytics: (rangeDays: number) => call<T.Analytics>("get_analytics", { rangeDays }),
  getWeekReview: (date?: string) => call<T.WeekReview>("get_week_review", { date: date ?? null }),
  saveWeekNotes: (notes: T.WeekNotes) => call<void>("save_week_notes", { notes }),
  getReadiness: () => call<T.ReadinessView>("get_readiness"),
  startTrack: (track: string) => call<void>("start_track", { track }),
  rateReadiness: (key: string, score: number) => call<void>("rate_readiness", { key, score }),
  listAchievements: () => call<T.Achievement[]>("list_achievements"),

  // settings
  getPreferences: () => call<T.Preferences>("get_preferences"),
  savePreferences: (preferences: T.Preferences) => call<T.Preferences>("save_preferences", { preferences }),
  listBlocks: () => call<T.ScheduleBlock[]>("list_blocks"),
  saveBlock: (input: T.ScheduleBlockInput) => call<T.ScheduleBlock[]>("save_block", { input }),
  deleteBlock: (id: string) => call<T.ScheduleBlock[]>("delete_block", { id }),
  reorderBlocks: (ids: string[]) => call<T.ScheduleBlock[]>("reorder_blocks", { ids }),
  getAppInfo: () => call<T.AppInfo>("get_app_info"),
  setLaunchAtLogin: (enabled: boolean) => call<boolean>("set_launch_at_login", { enabled }),
  sendTestNotification: () => call<string>("send_test_notification"),
  snoozeReminders: (minutes: number) => call<void>("snooze_reminders", { minutes }),
  exportBackup: (path: string) => call<T.ExportResult>("export_backup", { path }),
  snapshotDatabase: (path: string) => call<T.ExportResult>("snapshot_database", { path }),
  importBackup: (path: string) => call<number>("import_backup", { path }),

  // sync
  syncStatus: () => call<T.SyncStatus>("sync_status"),
  syncSignIn: (credentials: T.Credentials, createAccount: boolean) =>
    call<T.SyncStatus>("sync_sign_in", { credentials, createAccount }),
  syncSignOut: () => call<T.SyncStatus>("sync_sign_out"),
  syncNow: () => call<T.SyncStatus>("sync_now"),
  listConflicts: () => call<T.SyncConflict[]>("list_conflicts"),
  resolveConflict: (id: string, keepLocal: boolean) => call<void>("resolve_conflict", { id, keepLocal }),
};

export type Api = typeof api;
