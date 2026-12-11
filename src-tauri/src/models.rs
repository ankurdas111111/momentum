//! IPC contract. Every type here is exported to TypeScript by ts-rs (`cargo test` writes
//! src/lib/bindings/*.ts), so the frontend and the commands cannot drift apart.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

macro_rules! str_enum {
    ($name:ident { $($variant:ident => $s:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
        #[serde(rename_all = "snake_case")]
        #[ts(export)]
        pub enum $name { $($variant),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];
            pub fn as_str(self) -> &'static str {
                match self { $($name::$variant => $s),+ }
            }
            pub fn parse(s: &str) -> crate::error::AppResult<Self> {
                match s {
                    $($s => Ok($name::$variant),)+
                    other => Err(crate::error::AppError::Validation(
                        format!("unknown {} '{}'", stringify!($name), other))),
                }
            }
        }
    };
}

str_enum!(TaskCategory { Java => "java", Dsa => "dsa", Lld => "lld", Spring => "spring", Backend => "backend",
    Capstone => "capstone", Interview => "interview", Review => "review", Other => "other" });
str_enum!(Slot { Workday => "workday", Night => "night", Any => "any" });
str_enum!(TaskStatus { Todo => "todo", Done => "done", Skipped => "skipped" });
str_enum!(StudyMode { Full => "full", Reduced => "reduced", Minimum => "minimum" });
str_enum!(Difficulty { Easy => "easy", Medium => "medium", Hard => "hard" });
str_enum!(ItemKind { Java => "java", Lld => "lld", Spring => "spring", Backend => "backend",
    Capstone => "capstone", Interview => "interview" });
str_enum!(SessionState { Running => "running", Paused => "paused", Completed => "completed",
    Stopped => "stopped", Abandoned => "abandoned" });
str_enum!(MilestoneStatus { Locked => "locked", Available => "available", InProgress => "in_progress", Met => "met" });
str_enum!(Theme { System => "system", Light => "light", Dark => "dark" });

// ---------- tasks & today ----------

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: TaskCategory,
    pub estimated_minutes: i32,
    pub priority: i32,
    pub milestone_id: Option<String>,
    pub learning_item_id: Option<String>,
    pub dsa_problem_id: Option<String>,
    /// Step of the user's own plan this task works on (local to this device).
    pub plan_step_id: Option<String>,
    pub plan_date: Option<String>,
    pub slot: Slot,
    pub ord: i32,
    pub status: TaskStatus,
    pub generated: bool,
    pub evidence: String,
    pub manual_minutes: i32,
    /// Minutes from completed/stopped focus sessions (derived, never stored).
    pub session_minutes: i32,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct NewTask {
    pub title: String,
    pub description: Option<String>,
    pub category: TaskCategory,
    pub estimated_minutes: i32,
    pub priority: Option<i32>,
    pub plan_date: Option<String>,
    pub slot: Option<Slot>,
    pub milestone_id: Option<String>,
    pub learning_item_id: Option<String>,
    pub dsa_problem_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct TaskPatch {
    pub title: Option<String>,
    pub description: Option<String>,
    pub category: Option<TaskCategory>,
    pub estimated_minutes: Option<i32>,
    pub priority: Option<i32>,
    pub slot: Option<Slot>,
    pub evidence: Option<String>,
    pub manual_minutes: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompleteTaskInput {
    pub task_id: String,
    pub evidence: String,
    /// Extra minutes studied without the timer.
    pub manual_minutes: i32,
    /// Self-paced topics (Java, backend, interview): stay on the topic or move on.
    #[serde(default)]
    #[ts(optional)]
    pub topic_outcome: Option<TopicOutcome>,
    /// DSA tasks: where the user stopped on their problem sheet.
    #[serde(default)]
    #[ts(optional)]
    pub dsa_position: Option<String>,
    /// Plan steps marked done: carry on with the track's next step now. The finished card keeps only the
    /// time used; the rest of its minutes go to the next step and its timer starts (owner request 2026-12-08).
    #[serde(default)]
    #[ts(optional)]
    pub start_next: Option<bool>,
}

str_enum!(StepStatus { Todo => "todo", Doing => "doing", Done => "done" });

/// One step of the user's own plan (imported from CSV).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlanStep {
    pub id: String,
    pub track: String,
    pub ord: i32,
    pub title: String,
    pub minutes: Option<i32>,
    pub notes: String,
    pub status: StepStatus,
    pub done_on: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlanTrackSummary {
    pub track: String,
    pub total: i32,
    pub done: i32,
    /// Title of the step being worked on, or the next one; None when the track is finished.
    pub current: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MyPlanView {
    pub tracks: Vec<PlanTrackSummary>,
    pub steps: Vec<PlanStep>,
}

/// Result of reading a plan CSV: what the import would set (preview) or did set (import).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlanImport {
    pub rows: i32,
    pub tracks: Vec<PlanTrackSummary>,
    /// Tracks already in the app that this file does not mention (left unchanged).
    pub untouched_tracks: Vec<String>,
}

str_enum!(TopicOutcome { Continue => "continue", MoveOn => "move_on", MoveOnAddNext => "move_on_add_next" });
str_enum!(TopicProgress { Todo => "todo", Learning => "learning", Known => "known" });
str_enum!(CapstoneStatus { Undecided => "undecided", Suggested => "suggested", Custom => "custom" });

/// What the user told Momentum about where they are. Drives the content of generated tasks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct StudySetup {
    pub dsa_source: String,
    pub dsa_position: String,
    pub capstone_status: CapstoneStatus,
    pub capstone_name: String,
    pub capstone_summary: String,
    pub capstone_stack: String,
    /// True once the user has saved the setup form.
    pub completed: bool,
}

impl Default for StudySetup {
    fn default() -> Self {
        StudySetup {
            dsa_source: "Striver's A2Z sheet".into(),
            dsa_position: String::new(),
            capstone_status: CapstoneStatus::Undecided,
            capstone_name: String::new(),
            capstone_summary: String::new(),
            capstone_stack: String::new(),
            completed: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TopicState {
    pub id: String,
    pub title: String,
    pub group: String,
    pub state: TopicProgress,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TopicChange {
    pub id: String,
    pub state: TopicProgress,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StudySetupView {
    pub setup: StudySetup,
    pub java_topics: Vec<TopicState>,
    pub capstone_features: Vec<String>,
    pub suggested_capstone_features: Vec<String>,
    pub capstone_night_minutes: i32,
    /// The night block that capstone time is taken from (minutes before any change).
    pub night_focus_minutes: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StudySetupInput {
    pub setup: StudySetup,
    pub java_topics: Vec<TopicChange>,
    /// Feature titles in order; used when the capstone is the user's own project.
    pub capstone_features: Vec<String>,
    pub capstone_night_minutes: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ActiveSession {
    pub id: String,
    pub task_id: Option<String>,
    pub task_title: String,
    pub state: SessionState,
    pub planned_minutes: i32,
    pub elapsed_seconds: i32,
    pub started_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DayStat {
    pub date: String,
    pub minutes: i32,
    pub capacity_minutes: Option<i32>,
    pub mode: Option<StudyMode>,
    pub met_minimum: bool,
    pub is_today: bool,
    pub is_future: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Achievement {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub earned_on: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StreakInfo {
    /// Consecutive days meeting the minimum target (one missed day per week forgiven).
    pub current: i32,
    pub best: i32,
    pub today_counted: bool,
    pub grace_used_this_week: bool,
    pub earned_badges: Vec<i32>,
    pub next_badge: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TodayView {
    pub streak: StreakInfo,
    pub date: String,
    pub mode: StudyMode,
    pub capacity_minutes: i32,
    pub minimum_minutes: i32,
    pub planned_minutes: i32,
    pub completed_minutes: i32,
    pub tasks: Vec<Task>,
    pub next_task_id: Option<String>,
    pub active_session: Option<ActiveSession>,
    pub phase_title: Option<String>,
    pub milestone: Option<MilestoneProgress>,
    pub week: Vec<DayStat>,
    pub recent_achievement: Option<Achievement>,
    pub carryover_count: i32,
    pub revisions_due: i32,
    /// DSA problems due (DSA tracker) vs. roadmap items due (Java, LLD, Spring...).
    pub dsa_due: i32,
    pub items_due: i32,
    pub current_slot: Slot,
    pub returning_after_break: bool,
    /// A Normal day with one extra plan task added (the "High" choice).
    pub high_day: bool,
    /// A rest day (sick or worn out, or the weekly day off): no tasks, the streak holds.
    pub rest_day: bool,
    /// The rest day is the weekly day off (not chosen today).
    pub day_off: bool,
    /// "menu" or "schedule" (see Preferences::plan_style).
    pub plan_style: String,
    /// Menu mode: one card per study lane with its current plan step, to pick from when sitting down.
    pub menu: Vec<MenuCard>,
    /// Open plan-step tasks: how much of the step is already done (earlier days included).
    pub step_progress: Vec<StepProgress>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StepProgress {
    pub task_id: String,
    /// The step's estimate from the plan, if it has one.
    pub step_minutes: Option<i32>,
    /// Finished focus time plus minutes entered on completed tasks; a running session is not included.
    /// Includes `credit_minutes`.
    pub logged_minutes: i32,
    /// Extra minutes from the card that finished the previous step, counted toward this one.
    pub credit_minutes: i32,
    pub next_title: Option<String>,
    /// Earlier finished sessions (tasks) on this step, and the evidence written on the latest one, so the
    /// Claude prompt can carry on where the last session stopped (owner feedback 2026-12-11).
    pub earlier_sessions: i32,
    pub last_evidence: Option<String>,
    pub last_on: Option<String>,
}

/// One card on Today's study menu: a lane's current plan step.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MenuCard {
    /// The plan track the current step belongs to (java, lld, spring, dsa, backend, interview).
    pub track: String,
    pub label: String,
    pub category: TaskCategory,
    pub step_id: String,
    pub step_title: String,
    pub notes: String,
    /// Minutes studied on this lane in the last 7 days.
    pub minutes_7d: i32,
    /// Days since this lane was last studied; None when never.
    pub days_since: Option<i32>,
    /// The least-studied lane this week: a one-tap default for tired evenings.
    pub suggested: bool,
    /// Today's unfinished card for this step, if one was started earlier (Continue instead of Start).
    pub open_task_id: Option<String>,
}

// ---------- roadmap & learning items ----------

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MilestoneProgress {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub phase_title: String,
    pub target_level: i32,
    pub items_total: i32,
    pub items_met: i32,
    pub status: MilestoneStatus,
    pub depends_on: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChecklistEntry {
    pub key: String,
    pub label: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ItemLink {
    pub label: String,
    pub url: String,
    /// note | code | github | test | feature | other
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LearningItem {
    pub id: String,
    pub kind: ItemKind,
    pub milestone_id: Option<String>,
    pub title: String,
    pub summary: String,
    pub practical_task: String,
    pub stage: i32,
    pub stage_label: String,
    pub level: i32,
    pub understanding: Option<i32>,
    pub confidence: Option<i32>,
    pub checklist: Vec<ChecklistEntry>,
    pub evidence: String,
    pub notes: String,
    pub mistakes: String,
    pub example: String,
    pub links: Vec<ItemLink>,
    pub related_item_id: Option<String>,
    pub next_review_on: Option<String>,
    pub last_reviewed_on: Option<String>,
    pub review_due: bool,
    pub custom: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct ItemPatch {
    pub title: Option<String>,
    pub summary: Option<String>,
    pub practical_task: Option<String>,
    pub stage: Option<i32>,
    pub understanding: Option<i32>,
    pub confidence: Option<i32>,
    pub checklist: Option<Vec<ChecklistEntry>>,
    pub evidence: Option<String>,
    pub notes: Option<String>,
    pub mistakes: Option<String>,
    pub example: Option<String>,
    pub links: Option<Vec<ItemLink>>,
    /// Empty string clears the link.
    pub related_item_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct NewItem {
    pub kind: ItemKind,
    pub milestone_id: Option<String>,
    pub title: String,
    pub summary: Option<String>,
    pub practical_task: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StageInfo {
    pub index: i32,
    pub label: String,
    pub level: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChecklistDef {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LadderInfo {
    pub kind: ItemKind,
    pub stages: Vec<StageInfo>,
    pub checklist: Vec<ChecklistDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MilestoneView {
    pub progress: MilestoneProgress,
    pub items: Vec<LearningItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PhaseView {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub ord: i32,
    pub is_current: bool,
    pub milestones: Vec<MilestoneView>,
}

// ---------- DSA ----------

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DsaProblem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub platform: String,
    pub pattern: String,
    pub difficulty: Difficulty,
    pub key_insight: String,
    pub notes: String,
    pub mastery: i32,
    pub mastery_label: String,
    pub confidence: Option<i32>,
    pub next_review_on: Option<String>,
    pub last_attempted_on: Option<String>,
    pub attempts: i32,
    pub total_minutes: i32,
    pub review_due: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DsaAttempt {
    pub id: String,
    pub problem_id: String,
    pub attempted_on: String,
    pub minutes: i32,
    pub solved: bool,
    pub hints_used: i32,
    pub solution_viewed: bool,
    pub explained: bool,
    pub confidence: i32,
    pub mistakes: String,
    pub insight: String,
    pub outcome_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct NewProblem {
    pub title: String,
    pub url: Option<String>,
    pub platform: Option<String>,
    pub pattern: String,
    pub difficulty: Difficulty,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct ProblemPatch {
    pub title: Option<String>,
    pub url: Option<String>,
    pub platform: Option<String>,
    pub pattern: Option<String>,
    pub difficulty: Option<Difficulty>,
    pub key_insight: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct NewAttempt {
    pub problem_id: String,
    pub attempted_on: Option<String>,
    pub minutes: i32,
    pub solved: bool,
    pub hints_used: i32,
    pub solution_viewed: bool,
    pub explained: bool,
    pub confidence: i32,
    pub mistakes: Option<String>,
    pub insight: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct DsaFilter {
    pub pattern: Option<String>,
    pub difficulty: Option<Difficulty>,
    pub mastery: Option<i32>,
    pub due_only: Option<bool>,
    pub unsolved_only: Option<bool>,
    pub weak_only: Option<bool>,
    pub search: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PatternStat {
    pub pattern: String,
    pub problems: i32,
    pub attempted: i32,
    pub resolved: i32,
    pub avg_mastery: f64,
    pub due: i32,
    pub weak: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DsaOverview {
    pub problems: Vec<DsaProblem>,
    pub patterns: Vec<PatternStat>,
    pub mastery_labels: Vec<String>,
    pub due_count: i32,
}

// ---------- schedule & preferences ----------

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScheduleBlock {
    pub id: String,
    pub slot: Slot,
    pub category: String,
    pub title: String,
    pub minutes: i32,
    pub ord: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScheduleBlockInput {
    /// None creates a new block.
    pub id: Option<String>,
    pub slot: Slot,
    pub category: String,
    pub title: String,
    pub minutes: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Profile {
    pub name: String,
    pub current_role: String,
    pub experience_years: f64,
    pub target: String,
    pub backend_stack: String,
    pub dsa_language: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Capacity {
    /// A Low day.
    pub reduced: i32,
    /// The least that still counts as a day (streaks, the "Show up" quest).
    pub minimum: i32,
    /// A Normal day; the schedule blocks are scaled to it. High is Normal plus one extra task.
    #[serde(default = "default_normal")]
    pub normal: i32,
}

fn default_normal() -> i32 {
    150
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReminderPrefs {
    pub enabled: bool,
    /// ISO weekday numbers, Monday = 1.
    pub workdays: Vec<u32>,
    pub workday_start: String,
    pub workday_end: String,
    pub workday_interval_minutes: i32,
    pub night_start: String,
    pub night_end: String,
    pub quiet_start: String,
    pub quiet_end: String,
    pub near_end_alert: bool,
    pub minimum_alert: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SyncConfig {
    pub url: String,
    pub publishable_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Preferences {
    pub profile: Profile,
    pub capacity: Capacity,
    pub default_mode: StudyMode,
    pub reminders: ReminderPrefs,
    pub theme: Theme,
    pub close_to_tray: bool,
    /// Confetti when a badge, milestone or independent step is earned.
    pub celebrations: bool,
    /// Pixels added to every text size: -1, 0, 2 or 4.
    pub text_bump: i32,
    /// "system", "rounded" or "serif".
    pub font: String,
    /// When the study day ends, "HH:MM" between 00:00 and 06:00 (default 05:00).
    #[serde(default = "default_day_end")]
    pub day_end: String,
    /// Weekly day off: "mon" … "sun", or "" for none (owner request 2026-12-11: default Sunday). It opens as a
    /// rest day: no tasks, and the streak holds.
    #[serde(default = "default_off_day")]
    pub off_day: String,
    /// How Today hands out study work: "menu" (pick a track card when you sit down; the day has a time goal) or
    /// "schedule" (fixed cards per block). Decision 0001, 2026-12-12: menu by default.
    #[serde(default = "default_plan_style")]
    pub plan_style: String,
    pub sync: SyncConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppInfo {
    pub version: String,
    pub platform: String,
    pub data_dir: String,
    pub schema_version: i32,
    pub launch_at_login: bool,
    pub notification_permission: String,
    pub snoozed_until: Option<String>,
    pub tray_available: bool,
}

// ---------- analytics & review ----------

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AreaEvidence {
    pub area: String,
    pub label: String,
    /// Count of items at each evidence level 0..=5.
    pub levels: Vec<i32>,
    pub total: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Readiness {
    pub area: String,
    /// "early" | "building" | "ready"
    pub status: String,
    pub headline: String,
    pub rule: String,
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Analytics {
    pub days: Vec<DayStat>,
    pub planned_minutes: i32,
    pub completed_minutes: i32,
    pub active_days: i32,
    pub missed_days: i32,
    pub recoveries: i32,
    pub sessions_completed: i32,
    pub sessions_abandoned: i32,
    pub independent_attempts: i32,
    pub evidence: Vec<AreaEvidence>,
    pub dsa_mastery: Vec<i32>,
    pub dsa_patterns: Vec<PatternStat>,
    pub revision_backlog: i32,
    pub readiness: Vec<Readiness>,
    pub weak_areas: Vec<String>,
    /// Per-track insights from the user's own plan (empty without a plan).
    pub tracks: Vec<TrackInsight>,
    /// Studied minutes per day and track inside the range (only non-zero rows).
    pub track_days: Vec<TrackDayMinutes>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TrackDayMinutes {
    pub date: String,
    pub track: String,
    pub minutes: i32,
}

/// One plan track judged on recorded evidence: progress, time, pace against the estimates and follow-through.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TrackInsight {
    pub track: String,
    pub label: String,
    pub steps_total: i32,
    pub steps_done: i32,
    pub steps_done_in_range: i32,
    /// Sum of the plan's estimates, and of the finished steps' estimates.
    pub plan_minutes: i32,
    pub done_plan_minutes: i32,
    pub studied_minutes: i32,
    pub studied_in_range: i32,
    /// Minutes of tasks planned for this track in the range (today's open tasks not counted).
    pub planned_in_range: i32,
    pub tasks_planned: i32,
    pub tasks_done: i32,
    pub tasks_skipped: i32,
    /// Time spent on finished steps divided by their estimates; None until a measured step exists.
    pub estimate_ratio: Option<f64>,
    pub measured_steps: i32,
    /// Estimates and recorded minutes of those measured steps.
    pub measured_estimate: i32,
    pub measured_spent: i32,
    pub current_step: Option<String>,
    pub current_spent: i32,
    pub current_estimate: Option<i32>,
    pub last_studied: Option<String>,
    pub days_since: Option<i32>,
    /// "strong", "steady", "weak", "early" (too little data), "not_started" or "finished".
    pub verdict: String,
    pub strengths: Vec<String>,
    pub concerns: Vec<String>,
    pub next: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TopicMinutes {
    pub category: String,
    pub minutes: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WeekReview {
    pub week_start: String,
    pub week_end: String,
    pub planned_minutes: i32,
    pub actual_minutes: i32,
    pub sessions_completed: i32,
    pub tasks_done: i32,
    pub tasks_missed: i32,
    pub active_days: i32,
    pub topics: Vec<TopicMinutes>,
    pub weakest: Vec<String>,
    pub revisions_done: i32,
    pub revisions_due: i32,
    pub progress_steps: i32,
    pub independent_steps: i32,
    pub upcoming_milestones: Vec<MilestoneProgress>,
    pub suggestions: Vec<String>,
    pub went_well: String,
    pub was_hard: String,
    pub next_focus: String,
    pub next_week: Vec<DayStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WeekNotes {
    pub week_start: String,
    pub went_well: String,
    pub was_hard: String,
    pub next_focus: String,
}

/// One interview area with its latest self-rating (1 not yet … 5 interview-ready).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadinessArea {
    pub key: String,
    pub label: String,
    /// What "ready" means for this area in an interview.
    pub prompt: String,
    pub score: Option<i32>,
    /// The rating before the latest one, for the trend.
    pub previous: Option<i32>,
    pub rated_on: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadinessView {
    pub areas: Vec<ReadinessArea>,
    /// Key of the lowest-rated area below 5, if any area is rated.
    pub weakest: Option<String>,
    /// The day before the weekly day off, with no rating in the last 6 days: Today offers the weekly check-in.
    pub checkin_due: bool,
}

// ---------- sync ----------

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SyncStatus {
    pub configured: bool,
    pub signed_in: bool,
    pub email: Option<String>,
    /// disabled | signed_out | idle | syncing | offline | error
    pub state: String,
    pub last_sync_at: Option<String>,
    pub pending_ops: i32,
    pub failed_ops: i32,
    pub open_conflicts: i32,
    pub last_error: Option<String>,
    pub device_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SyncConflict {
    pub id: String,
    pub entity: String,
    pub entity_id: String,
    pub record_title: String,
    pub field: String,
    pub local_value: String,
    pub server_value: String,
    pub detected_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Credentials {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExportResult {
    pub path: String,
    pub rows: i32,
}

/// One track of the uploaded plan on the Progress view.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TrackProgress {
    pub track: String,
    pub label: String,
    pub steps_total: i32,
    pub steps_done: i32,
    pub total_minutes: i32,
    pub remaining_minutes: i32,
}

/// A small goal for today. `done` is derived from real activity, never ticked by hand.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Quest {
    pub key: String,
    pub title: String,
    pub detail: String,
    pub xp: i32,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LevelInfo {
    pub xp: i32,
    pub level: i32,
    pub title: String,
    /// XP earned inside the current level, and the XP the level needs in total.
    pub into_level: i32,
    pub level_size: i32,
}

/// Remaining plan hours against the days left to the target date (owner request 2026-12-07).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProgressView {
    pub today: String,
    pub target_date: String,
    /// Days from today to the target date, both included; 0 once it has passed.
    pub days_left: i32,
    pub plan_minutes: i32,
    pub remaining_minutes: i32,
    /// Steps without a time estimate are not in the hours.
    pub unestimated_steps: i32,
    pub required_per_day: i32,
    /// Average over the last 7 finished days.
    pub avg_last7: i32,
    pub today_minutes: i32,
    pub minimum_minutes: i32,
    /// Finish date at the 7-day pace; None without recent study or when nothing is left.
    pub projected_finish: Option<String>,
    /// no_plan | finished | not_started | ahead | on_track | behind
    pub status: String,
    pub studied_minutes_total: i32,
    pub tracks: Vec<TrackProgress>,
    pub level: LevelInfo,
    pub quests: Vec<Quest>,
    /// Minutes studied today past the sessions' planned length (they earn double XP).
    pub overtime_today: i32,
}

fn default_day_end() -> String {
    "05:00".to_string()
}

fn default_off_day() -> String {
    "sun".to_string()
}

fn default_plan_style() -> String {
    "menu".to_string()
}
