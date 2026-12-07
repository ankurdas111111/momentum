//! Daily planning. The schedule template is scaled to the day's mode, and each block becomes a
//! concrete task chosen from the roadmap position, due revisions and weak DSA patterns.
//! Generated task ids are derived from (date, block), so two devices planning the same day
//! produce the same rows and sync merges them.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::db::{kv_get, kv_set, KvTable};
use crate::error::AppResult;
use crate::fields;
use crate::models::*;
use crate::services::{ladder, plan_steps, prefs, roadmap, setup};
use crate::store;
use crate::util::{date_str, stable_id};

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedBlock {
    pub block_id: String,
    pub slot: Slot,
    pub category: String,
    pub title: String,
    pub minutes: i32,
}

fn round5(x: f64) -> i32 {
    ((x / 5.0).round() * 5.0) as i32
}

/// Every block, scaled proportionally so the total is exactly `target` (rounded to 5 minutes).
fn scale_all(blocks: &[ScheduleBlock], target: i32) -> Vec<PlannedBlock> {
    let as_planned = |b: &ScheduleBlock, minutes: i32| PlannedBlock {
        block_id: b.id.clone(),
        slot: b.slot,
        category: b.category.clone(),
        title: b.title.clone(),
        minutes,
    };
    let total: i32 = blocks.iter().map(|b| b.minutes).sum();
    if blocks.is_empty() || total == 0 {
        return Vec::new();
    }
    if target == total {
        return blocks.iter().map(|b| as_planned(b, b.minutes)).collect();
    }
    let f = target as f64 / total as f64;
    let mut out: Vec<PlannedBlock> = blocks
        .iter()
        .map(|b| {
            let min = if b.category == "review" { 5 } else { 10 };
            as_planned(b, round5(b.minutes as f64 * f).max(min))
        })
        .collect();
    let diff = target - out.iter().map(|b| b.minutes).sum::<i32>();
    if let Some(largest) = out.iter_mut().max_by_key(|b| b.minutes) {
        largest.minutes = (largest.minutes + diff).max(5);
    }
    out
}

/// Scales the template to a mode. Normal (full) keeps every block; Low (reduced) drops the workday
/// blocks and gives the whole Low time to the night (owner request 2026-12-08: a 10-minute workday slice
/// is too short to do anything); minimum keeps one focused block plus a short review. Totals match the
/// capacity exactly.
pub fn scale_blocks(blocks: &[ScheduleBlock], mode: StudyMode, cap: &Capacity) -> Vec<PlannedBlock> {
    if mode == StudyMode::Reduced && blocks.iter().any(|b| b.slot == Slot::Night) {
        let night: Vec<ScheduleBlock> = blocks.iter().filter(|b| b.slot == Slot::Night).cloned().collect();
        return scale_all(&night, cap.reduced.min(cap.normal));
    }
    let as_planned = |b: &ScheduleBlock, minutes: i32| PlannedBlock {
        block_id: b.id.clone(),
        slot: b.slot,
        category: b.category.clone(),
        title: b.title.clone(),
        minutes,
    };
    let total: i32 = blocks.iter().map(|b| b.minutes).sum();
    if blocks.is_empty() || total == 0 {
        return Vec::new();
    }
    match mode {
        StudyMode::Full => scale_all(blocks, cap.normal),
        // Only reached when the schedule has no night block: keep everything, scaled down.
        StudyMode::Reduced => scale_all(blocks, cap.reduced.min(cap.normal)),
        StudyMode::Minimum => {
            let target = cap.minimum.min(total);
            let review = blocks.iter().find(|b| b.category == "review");
            let focus = blocks
                .iter()
                .filter(|b| b.category != "review")
                .max_by_key(|b| b.minutes)
                .unwrap_or(&blocks[0]);
            match review {
                Some(r) if target >= 15 => vec![as_planned(focus, target - 5), as_planned(r, 5)],
                _ => vec![as_planned(focus, target)],
            }
        }
    }
}

pub fn plan_id(day: NaiveDate) -> String {
    stable_id(&format!("plan:{}", date_str(day)))
}

pub fn task_id(day: NaiveDate, block_id: &str) -> String {
    stable_id(&format!("task:{}:{block_id}", date_str(day)))
}

pub struct PlanRow {
    pub id: String,
    pub mode: StudyMode,
    pub capacity_minutes: i32,
    pub generated: bool,
}

pub fn get_plan(conn: &Connection, day: NaiveDate) -> AppResult<Option<PlanRow>> {
    let row = conn
        .query_row(
            "SELECT id, mode, capacity_minutes, generated FROM daily_plans WHERE plan_date = ?1 AND deleted_at IS NULL",
            [date_str(day)],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    row.map(|(id, mode, capacity_minutes, generated)| {
        Ok(PlanRow { id, mode: StudyMode::parse(&mode)?, capacity_minutes, generated })
    })
    .transpose()
}

pub fn ensure_plan(tx: &Transaction, day: NaiveDate, mode: Option<StudyMode>) -> AppResult<PlanRow> {
    if let Some(p) = get_plan(tx, day)? {
        return Ok(p);
    }
    let mode = match mode {
        Some(m) => m,
        None => prefs::default_mode(tx)?,
    };
    let capacity = prefs::capacity_for(tx, mode)?;
    let id = plan_id(day);
    if store::exists(tx, "daily_plans", &id)? {
        store::restore(tx, "daily_plans", &id, fields! {"mode" => mode.as_str(), "capacity_minutes" => capacity})?;
    } else {
        store::insert(tx, "daily_plans", &id, fields! {
            "plan_date" => date_str(day), "mode" => mode.as_str(), "capacity_minutes" => capacity, "note" => ""
        })?;
    }
    Ok(PlanRow { id, mode, capacity_minutes: capacity, generated: false })
}

/// Bumped when the way task content is chosen changes; today's untouched tasks are then re-chosen once.
const PLANNER_REV: &str = "10";

/// Creates the plan (if needed) and its tasks (once per device per day).
pub fn ensure_today(tx: &Transaction, day: NaiveDate) -> AppResult<PlanRow> {
    let mut plan = ensure_plan(tx, day, None)?;
    let rev_current = kv_get(tx, KvTable::Meta, "planner_rev")?.as_deref() == Some(PLANNER_REV);
    if !rev_current {
        // Rev 5: an untouched default schedule moves to one workday task. Rev 6: and drops the night review.
        // Rev 7: one task per block (no "(more time)" slices). Rev 8: started tasks left pointing at an
        // uploaded-away plan step follow the new plan. Rev 9: dropped blocks lose tasks with only an
        // accidental Start. Rev 10: started tasks also shrink with the day. Each bump re-fits today once.
        prefs::upgrade_default_blocks(tx)?;
    }
    if !plan.generated {
        generate(tx, day, plan.mode, false)?;
        tx.execute("UPDATE daily_plans SET generated = 1 WHERE id = ?1", [&plan.id])?;
    } else if !rev_current {
        // Day lengths may have changed with the planner (rev 3-4: fixed Low / Normal minutes).
        let high = crate::services::day_level::is_high(tx, day)?;
        let capacity = prefs::capacity_for(tx, plan.mode)? + if high { crate::services::day_level::HIGH_EXTRA_MINUTES } else { 0 };
        if capacity != plan.capacity_minutes {
            store::update(tx, "daily_plans", &plan.id, fields! {"capacity_minutes" => capacity})?;
            plan.capacity_minutes = capacity;
        }
        generate(tx, day, plan.mode, true)?;
    }
    if !rev_current {
        kv_set(tx, KvTable::Meta, "planner_rev", PLANNER_REV)?;
    }
    Ok(PlanRow { generated: true, ..plan })
}

/// Re-chooses the content of today's generated tasks that were not started (after the user's
/// setup or a topic outcome changed what comes next). Started, done and hand-made tasks stay.
pub fn replan(tx: &Transaction, day: NaiveDate) -> AppResult<()> {
    let plan = ensure_today(tx, day)?;
    generate(tx, day, plan.mode, true)
}

/// Adds one extra task for the next self-paced topic of `kind` (the "I have time for more" path).
/// Returns None when nothing is left to learn.
pub fn add_next_topic(tx: &Transaction, day: NaiveDate, kind: ItemKind, slot: Slot, minutes: i32) -> AppResult<Option<String>> {
    let mut chooser = Chooser::new(tx, day, &HashSet::new())?;
    let Some(c) = chooser.next_item(kind, false)? else { return Ok(None) };
    let ord: i32 = tx.query_row("SELECT COALESCE(MAX(ord), 0) + 1 FROM tasks WHERE plan_date = ?1", [date_str(day)], |r| r.get(0))?;
    let id = crate::util::new_id();
    store::insert(tx, "tasks", &id, fields! {
        "title" => c.title, "description" => c.description, "category" => c.category.as_str(),
        "estimated_minutes" => minutes.clamp(5, 600), "priority" => 2, "milestone_id" => c.milestone_id,
        "learning_item_id" => c.learning_item_id, "dsa_problem_id" => c.dsa_problem_id, "plan_date" => date_str(day),
        "slot" => slot.as_str(), "ord" => ord, "status" => "todo", "source" => "manual",
        "evidence" => "", "manual_minutes" => 0
    })?;
    Ok(Some(id))
}

/// Switches the day's mode. Generated tasks that were not started are resized, hidden or
/// restored; anything done, started or added by hand is kept as it is.
pub fn set_mode(tx: &Transaction, day: NaiveDate, mode: StudyMode, today: NaiveDate) -> AppResult<()> {
    let plan = ensure_plan(tx, day, Some(mode))?;
    let capacity = prefs::capacity_for(tx, mode)?;
    store::update(tx, "daily_plans", &plan.id, fields! {"mode" => mode.as_str(), "capacity_minutes" => capacity})?;
    if day == today && plan.generated {
        generate(tx, day, mode, false)?;
    }
    Ok(())
}

/// Not finished, no session running, and under a minute logged: a Start pressed by accident.
fn barely_started(tx: &Transaction, task_id: &str) -> AppResult<bool> {
    Ok(tx.query_row(
        "SELECT t.status = 'todo' AND t.manual_minutes = 0
                AND NOT EXISTS (SELECT 1 FROM study_sessions s WHERE s.task_id = t.id AND s.deleted_at IS NULL AND s.state IN ('running','paused'))
                AND COALESCE((SELECT SUM(s.accumulated_seconds) FROM study_sessions s WHERE s.task_id = t.id AND s.deleted_at IS NULL AND s.state != 'abandoned'), 0) < 60
         FROM tasks t WHERE t.id = ?1",
        [task_id],
        |r| r.get(0),
    )?)
}

/// Not finished, and its plan step no longer exists (a new plan was uploaded).
fn orphaned(tx: &Transaction, task_id: &str) -> AppResult<bool> {
    Ok(tx.query_row(
        "SELECT t.status = 'todo' AND t.plan_step_id IS NOT NULL
                AND NOT EXISTS (SELECT 1 FROM plan_steps ps WHERE ps.id = t.plan_step_id)
         FROM tasks t WHERE t.id = ?1",
        [task_id],
        |r| r.get(0),
    )?)
}

fn untouched(tx: &Transaction, task_id: &str) -> AppResult<bool> {
    let (status, sessions): (String, i64) = tx.query_row(
        "SELECT t.status, (SELECT COUNT(*) FROM study_sessions s WHERE s.task_id = t.id AND s.deleted_at IS NULL AND s.state != 'abandoned')
         FROM tasks t WHERE t.id = ?1",
        [task_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(status == "todo" && sessions == 0)
}

fn content_fields(c: Choice) -> store::Fields {
    fields! {
        "title" => c.title, "description" => c.description, "category" => c.category.as_str(),
        "milestone_id" => c.milestone_id, "learning_item_id" => c.learning_item_id, "dsa_problem_id" => c.dsa_problem_id
    }
}

/// `refresh`: also re-choose the content of generated tasks that were never started.
fn generate(tx: &Transaction, day: NaiveDate, mode: StudyMode, refresh: bool) -> AppResult<()> {
    restore_auto_skipped(tx, day)?;
    let blocks = prefs::blocks(tx)?;
    let planned = scale_blocks(&blocks, mode, &prefs::capacity(tx)?);
    let keep: HashSet<String> = planned.iter().map(|b| task_id(day, &b.block_id)).collect();
    // Untouched tasks being re-chosen must not hold on to their current items.
    let mut replaceable = HashSet::new();
    if refresh {
        let mut st = tx.prepare("SELECT id FROM tasks WHERE plan_date = ?1 AND source = 'generated' AND deleted_at IS NULL")?;
        let ids: Vec<String> = st.query_map([date_str(day)], |r| r.get(0))?.collect::<Result<_, _>>()?;
        drop(st);
        for id in ids {
            if untouched(tx, &id)? || orphaned(tx, &id)? {
                replaceable.insert(id);
            }
        }
    }
    let mut chosen = Chooser::new(tx, day, &replaceable)?;
    for (i, b) in planned.iter().enumerate() {
        let id = task_id(day, &b.block_id);
        let row: Option<Option<String>> = tx
            .query_row("SELECT deleted_at FROM tasks WHERE id = ?1", [&id], |r| r.get(0))
            .optional()?;
        // The plan step link is a local column, written next to the synced content.
        let mut link: Option<Option<String>> = None;
        let content = |chosen: &mut Chooser, link: &mut Option<Option<String>>| -> AppResult<store::Fields> {
            let c = chosen.pick(b)?;
            *link = Some(c.plan_step_id.clone());
            Ok(content_fields(c))
        };
        match row {
            None => {
                let mut f = content(&mut chosen, &mut link)?;
                f.extend(fields! {
                    "estimated_minutes" => b.minutes, "priority" => if b.slot == Slot::Night { 1 } else { 2 },
                    "plan_date" => date_str(day), "slot" => b.slot.as_str(), "ord" => i as i32, "status" => "todo",
                    "source" => "generated", "evidence" => "", "manual_minutes" => 0
                });
                store::insert(tx, "tasks", &id, f)?;
            }
            Some(Some(_)) => {
                // Deleted by the user: stays deleted. Otherwise it was set aside by a day-size change and
                // comes back with fresh content, since its old item or step may have moved on (review 2026-12-08).
                if kv_get(tx, KvTable::Meta, &format!("userDeleted:{id}"))?.is_some() {
                    continue;
                }
                let mut f = fields! {"estimated_minutes" => b.minutes, "status" => "todo"};
                f.extend(content(&mut chosen, &mut link)?);
                store::restore(tx, "tasks", &id, f)?;
            }
            Some(None) => {
                // A started task whose plan step was replaced by an upload follows the new plan too
                // (owner report 2026-12-08: Today kept showing the old sample steps after an upload).
                if untouched(tx, &id)? || (refresh && orphaned(tx, &id)?) {
                    let mut f = fields! {"estimated_minutes" => b.minutes};
                    if refresh {
                        f.extend(content(&mut chosen, &mut link)?);
                    }
                    store::update(tx, "tasks", &id, f)?;
                }
            }
        }
        if let Some(step) = link {
            tx.execute("UPDATE tasks SET plan_step_id = ?1 WHERE id = ?2", params![step, id])?;
        }
    }
    // Generated tasks of this day that the new mode drops (e.g. the workday block on a Low day): hide them
    // unless real work is on them. A Start pressed by accident (under a minute) or a step an upload
    // replaced doesn't count (owner report 2026-12-08: Low kept a workday task with 4 seconds on it).
    // Logged time stays in the history either way.
    let mut st = tx.prepare(
        "SELECT id FROM tasks WHERE plan_date = ?1 AND source = 'generated' AND deleted_at IS NULL",
    )?;
    let existing: Vec<String> = st.query_map([date_str(day)], |r| r.get(0))?.collect::<Result<_, _>>()?;
    drop(st);
    for id in existing.into_iter().filter(|id| !keep.contains(id)) {
        if untouched(tx, &id)? || barely_started(tx, &id)? || orphaned(tx, &id)? {
            store::soft_delete(tx, "tasks", &id)?;
        }
    }
    fit_to_day(tx, day, &planned)
}

/// Moves each finished task's extra minutes onto the next not-started cards of its track (Workday, Any time,
/// Night order). Returns the minutes taken off those cards.
fn credit_extra_time(tx: &Transaction, day: NaiveDate) -> AppResult<i32> {
    let mut st = tx.prepare(
        "SELECT t.category,
                COALESCE((SELECT SUM(s.accumulated_seconds) FROM study_sessions s
                          WHERE s.task_id = t.id AND s.deleted_at IS NULL AND s.state IN ('completed','stopped')), 0) / 60
                  + t.manual_minutes - t.estimated_minutes
         FROM tasks t WHERE t.plan_date = ?1 AND t.deleted_at IS NULL AND t.status = 'done'",
    )?;
    let mut extra: HashMap<String, i32> = HashMap::new();
    for row in st.query_map([date_str(day)], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i32>(1)?)))? {
        let (cat, over) = row?;
        if over > 0 {
            *extra.entry(cat).or_default() += over;
        }
    }
    drop(st);
    if extra.is_empty() {
        return Ok(0);
    }
    let mut st = tx.prepare(
        "SELECT t.id, t.category, t.estimated_minutes FROM tasks t
         WHERE t.plan_date = ?1 AND t.deleted_at IS NULL AND t.status = 'todo' AND t.source = 'generated'
           AND NOT EXISTS (SELECT 1 FROM study_sessions s WHERE s.task_id = t.id AND s.deleted_at IS NULL AND s.state != 'abandoned')
         ORDER BY CASE t.slot WHEN 'workday' THEN 0 WHEN 'any' THEN 1 ELSE 2 END, t.ord",
    )?;
    let cards: Vec<(String, String, i32)> =
        st.query_map([date_str(day)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    drop(st);
    let mut total = 0;
    for (id, cat, est) in cards {
        let Some(left) = extra.get_mut(&cat).filter(|l| **l > 0) else { continue };
        let take = (*left).min(est - 5).max(0);
        if take > 0 {
            store::update(tx, "tasks", &id, fields! {"estimated_minutes" => est - take})?;
            *left -= take;
            total += take;
        }
    }
    Ok(total)
}

fn topup_id(day: NaiveDate, block_id: &str) -> String {
    stable_id(&format!("topup:{}:{block_id}", date_str(day)))
}

fn auto_skip_key(day: NaiveDate) -> String {
    format!("autoSkipped:{}", date_str(day))
}

/// Puts back tasks that a smaller day set aside, so a bigger day can use them again.
fn restore_auto_skipped(tx: &Transaction, day: NaiveDate) -> AppResult<()> {
    let ids: Vec<String> = kv_get(tx, KvTable::Meta, &auto_skip_key(day))?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    for id in ids {
        let skipped_untouched: bool = tx
            .query_row(
                "SELECT t.status = 'skipped' AND NOT EXISTS (SELECT 1 FROM study_sessions s WHERE s.task_id = t.id AND s.deleted_at IS NULL AND s.state != 'abandoned')
                 FROM tasks t WHERE t.id = ?1 AND t.deleted_at IS NULL",
                [&id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(false);
        if skipped_untouched {
            store::update(tx, "tasks", &id, fields! {"status" => "todo"})?;
        }
    }
    kv_set(tx, KvTable::Meta, &auto_skip_key(day), "[]")
}

/// Switching between Low, Normal and High in the middle of a day keeps finished and started work
/// counted (owner request 2026-12-07):
/// * a started (unfinished) task follows its block's new length up or down, never below the time logged on
///   it; the minutes a finished block no longer needs go to the tasks not started yet, so each block keeps
///   one task (owner requests 2026-12-08);
/// * moving down, tasks not started yet shrink to what is left of the new day; when finished work
///   already covers it they are set aside (and come back if the day grows again).
fn fit_to_day(tx: &Transaction, day: NaiveDate, planned: &[PlannedBlock]) -> AppResult<()> {
    struct Row {
        id: String,
        estimated: i32,
        locked: bool,
        done: bool,
    }
    let load = |id: &str| -> AppResult<Option<Row>> {
        Ok(tx
            .query_row(
                "SELECT t.estimated_minutes, t.status = 'done' OR EXISTS (SELECT 1 FROM study_sessions s WHERE s.task_id = t.id AND s.deleted_at IS NULL AND s.state != 'abandoned'),
                        t.status = 'done'
                 FROM tasks t WHERE t.id = ?1 AND t.deleted_at IS NULL AND t.status != 'skipped'",
                [id],
                |r| Ok(Row { id: id.to_string(), estimated: r.get(0)?, locked: r.get(1)?, done: r.get(2)? }),
            )
            .optional()?)
    };

    // One task per block, always (owner request 2026-12-08: workday 1, night 2, any time 1; no
    // "(more time)" slices). A started task grows to the block's new length; a finished block's extra
    // minutes go to the tasks not started yet (below). Old untouched slices are removed.
    for b in planned {
        let main = load(&task_id(day, &b.block_id))?;
        if let Some(m) = main.as_ref().filter(|m| m.locked && !m.done) {
            // Follows the day size both ways, but never below the time already logged on it
            // (owner report 2026-12-08: High then Low left the day at 2 h 30 min).
            let logged: i32 = tx.query_row(
                "SELECT (COALESCE(SUM(accumulated_seconds), 0) + 59) / 60 FROM study_sessions WHERE task_id = ?1 AND deleted_at IS NULL AND state != 'abandoned'",
                [&m.id],
                |r| r.get(0),
            )?;
            let size = b.minutes.max((logged + 4) / 5 * 5);
            if size != m.estimated {
                store::update(tx, "tasks", &m.id, fields! {"estimated_minutes" => size})?;
            }
        }
        let top = topup_id(day, &b.block_id);
        if load(&top)?.is_some_and(|t| !t.locked) {
            store::soft_delete(tx, "tasks", &top)?;
        }
    }

    // Extra time on a finished task fills the next card of the same track today (owner request 2026-12-08):
    // 50 minutes on a 30-minute DSA card makes the night DSA card 20 minutes shorter. Recomputed on every
    // fit, so replans keep it; each card keeps at least 5 minutes.
    let credited = credit_extra_time(tx, day)?;

    // Fit what is not started yet into what is left of the day.
    let target: i32 = planned.iter().map(|b| b.minutes).sum();
    let mut st = tx.prepare(
        "SELECT id FROM tasks WHERE plan_date = ?1 AND source = 'generated' AND deleted_at IS NULL AND status != 'skipped'",
    )?;
    let ids: Vec<String> = st.query_map([date_str(day)], |r| r.get(0))?.collect::<Result<_, _>>()?;
    drop(st);
    let mut rows = Vec::new();
    for id in ids {
        if let Some(r) = load(&id)? {
            rows.push(r);
        }
    }
    // Tasks the user skipped stay out of the day; their minutes are not handed to other tasks.
    let skipped: i32 = tx.query_row(
        "SELECT COALESCE(SUM(estimated_minutes), 0) FROM tasks WHERE plan_date = ?1 AND source = 'generated' AND deleted_at IS NULL AND status = 'skipped'",
        [date_str(day)],
        |r| r.get(0),
    )?;
    let fixed: i32 = rows.iter().filter(|r| r.locked).map(|r| r.estimated).sum::<i32>() + skipped + credited;
    let flex: Vec<&Row> = rows.iter().filter(|r| !r.locked).collect();
    let natural: i32 = flex.iter().map(|r| r.estimated).sum();
    let left = target - fixed;
    if flex.is_empty() || natural == left {
        return Ok(());
    }
    if natural < left {
        // Rounding left a few minutes over: give them to the biggest task not started yet.
        if let Some(big) = flex.iter().max_by_key(|r| r.estimated) {
            store::update(tx, "tasks", &big.id, fields! {"estimated_minutes" => big.estimated + left - natural})?;
        }
        return Ok(());
    }
    if left < 10 {
        let ids: Vec<String> = flex.iter().map(|r| r.id.clone()).collect();
        for id in &ids {
            store::update(tx, "tasks", id, fields! {"status" => "skipped"})?;
        }
        return kv_set(tx, KvTable::Meta, &auto_skip_key(day), &serde_json::to_string(&ids)?);
    }
    let f = left as f64 / natural as f64;
    let mut sizes: Vec<i32> = flex.iter().map(|r| round5(r.estimated as f64 * f).max(5)).collect();
    let diff = left - sizes.iter().sum::<i32>();
    if let Some((i, _)) = sizes.iter().enumerate().max_by_key(|(_, m)| **m) {
        sizes[i] = (sizes[i] + diff).max(5);
    }
    for (r, m) in flex.iter().zip(sizes) {
        store::update(tx, "tasks", &r.id, fields! {"estimated_minutes" => m})?;
    }
    Ok(())
}

pub struct Choice {
    pub title: String,
    pub description: String,
    pub category: TaskCategory,
    pub milestone_id: Option<String>,
    pub learning_item_id: Option<String>,
    pub dsa_problem_id: Option<String>,
    pub plan_step_id: Option<String>,
}

/// Picks concrete content for blocks, never assigning the same item twice in one day.
struct Chooser<'a> {
    tx: &'a Transaction<'a>,
    day: NaiveDate,
    used: HashSet<String>,
    unlocked: HashSet<String>,
    current_kind: ItemKind,
}

impl<'a> Chooser<'a> {
    /// `replaceable`: today's task ids whose current items may be handed out again.
    fn new(tx: &'a Transaction<'a>, day: NaiveDate, replaceable: &HashSet<String>) -> AppResult<Self> {
        let (all, _, _) = roadmap::progress_all(tx, day)?;
        let unlocked = all
            .iter()
            .filter(|m| m.status != MilestoneStatus::Locked && m.status != MilestoneStatus::Met)
            .map(|m| m.id.clone())
            .collect();
        let current_kind = match roadmap::current(tx, day)? {
            Some(m) => tx.query_row(
                "SELECT kind FROM learning_items WHERE milestone_id = ?1 AND deleted_at IS NULL LIMIT 1",
                [&m.id],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .map(|k| ItemKind::parse(&k))
            .transpose()?
            .unwrap_or(ItemKind::Java),
            None => ItemKind::Interview,
        };
        // Items already linked to today's tasks (e.g. pulled from another device) count as used.
        let mut used = HashSet::new();
        let mut st = tx.prepare(
            "SELECT id, COALESCE(learning_item_id, dsa_problem_id) FROM tasks
             WHERE plan_date = ?1 AND deleted_at IS NULL AND COALESCE(learning_item_id, dsa_problem_id) IS NOT NULL",
        )?;
        for row in st.query_map([date_str(day)], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (task, item) = row?;
            if !replaceable.contains(&task) {
                used.insert(item);
            }
        }
        drop(st);
        Ok(Chooser { tx, day, used, unlocked, current_kind })
    }

    fn pick(&mut self, b: &PlannedBlock) -> AppResult<Choice> {
        // The user's uploaded plan wins for its tracks: one step after another.
        let track = match b.category.as_str() {
            "review" => None,
            // With every other track finished, the night focus block goes to DSA.
            "focus" => match plan_steps::focus_track(self.tx)? {
                Some(t) => Some(t),
                None if plan_steps::current(self.tx, "dsa")?.is_some() => Some("dsa".to_string()),
                None => None,
            },
            c => Some(c.to_string()),
        };
        if let Some(t) = track {
            if plan_steps::has_track(self.tx, &t)? {
                return plan_step_choice(self.tx, &t);
            }
        }
        let kinds: Vec<ItemKind> = match b.category.as_str() {
            "dsa" => return self.pick_dsa(),
            "review" => return self.review(),
            "java" => vec![ItemKind::Java],
            "lld" => vec![ItemKind::Lld, ItemKind::Java],
            "spring" => vec![ItemKind::Spring],
            "backend" => vec![ItemKind::Backend],
            "capstone" => {
                if setup::load(self.tx)?.capstone_status == CapstoneStatus::Undecided {
                    return Ok(Choice {
                        title: "Capstone: decide your project".into(),
                        description: "Open Capstone and choose the suggested Wallet and Payment Ledger or describe your own project with its features. After that this block shows the next feature to build.".into(),
                        category: TaskCategory::Capstone,
                        milestone_id: None,
                        learning_item_id: None,
                        dsa_problem_id: None,
                        plan_step_id: None,
                    });
                }
                vec![ItemKind::Capstone]
            }
            "interview" => vec![ItemKind::Interview],
            _ => vec![self.current_kind, ItemKind::Lld, ItemKind::Spring, ItemKind::Capstone, ItemKind::Backend],
        };
        let lld_block = b.category == "lld";
        for kind in &kinds {
            if let Some(c) = self.next_item(*kind, lld_block)? {
                return Ok(c);
            }
        }
        Ok(Choice {
            title: b.title.clone(),
            description: "Pick the next item on your roadmap, work on it and record what you produced.".into(),
            category: category_for(kinds.first().copied().unwrap_or(ItemKind::Java)),
            milestone_id: None,
            learning_item_id: None,
            dsa_problem_id: None,
            plan_step_id: None,
        })
    }

    /// Next item of a kind: one already in progress first, then the first unstarted one in an
    /// unlocked milestone, then any item whose revision is due. LLD blocks also accept design
    /// principles (Java kind, "Design principles" milestone) during phase 1.
    fn next_item(&mut self, kind: ItemKind, lld_block: bool) -> AppResult<Option<Choice>> {
        let mut st = self.tx.prepare(
            "SELECT li.id, li.title, li.practical_task, li.stage, li.milestone_id, li.checklist, COALESCE(m.target_level, 4),
                    li.next_review_on, COALESCE(m.slug, '')
             FROM learning_items li LEFT JOIN milestones m ON m.id = li.milestone_id
             WHERE li.deleted_at IS NULL AND li.kind = ?1 ORDER BY li.ord",
        )?;
        type R = (String, String, String, i32, Option<String>, String, i32, Option<String>, String);
        let rows: Vec<R> = st
            .query_map([kind.as_str()], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?))
            })?
            .collect::<Result<_, _>>()?;
        drop(st);
        let today = date_str(self.day);
        let open = |r: &R| !self.used.contains(&r.0) && ladder::level(kind, r.3) < r.6;
        let in_unlocked = |r: &R| r.4.as_ref().is_none_or(|m| self.unlocked.contains(m));
        let lld_ok = |r: &R| !lld_block || kind != ItemKind::Java || r.8 == "m1-design";
        let due = |r: &R| !self.used.contains(&r.0) && lld_ok(r) && r.7.as_deref().is_some_and(|d| d <= today.as_str());
        let pick = if paced(kind) {
            // Self-paced topics: the user decides when a topic is done ("move on" = Understood).
            // Continue the open topic, else the next new one in roadmap order (locks are only
            // recommendations, so a fast learner is never held back), with due revisions between.
            let free = |r: &R| !self.used.contains(&r.0) && lld_ok(r);
            rows.iter()
                .find(|r| free(r) && ladder::level(kind, r.3) == 1)
                .or_else(|| rows.iter().find(|r| free(r) && r.3 == 0 && in_unlocked(r)))
                .map(|r| (r, false))
                .or_else(|| rows.iter().find(|r| due(r)).map(|r| (r, true)))
                .or_else(|| rows.iter().find(|r| free(r) && r.3 == 0).map(|r| (r, false)))
        } else {
            // The capstone was chosen explicitly, so its features are offered even before the roadmap reaches it.
            let reachable = |r: &R| kind == ItemKind::Capstone || in_unlocked(r);
            rows.iter()
                .find(|r| open(r) && lld_ok(r) && r.3 > 0)
                .or_else(|| rows.iter().find(|r| open(r) && lld_ok(r) && reachable(r)))
                .map(|r| (r, false))
                .or_else(|| rows.iter().find(|r| due(r)).map(|r| (r, true)))
                // A reading/recall LLD block may preview an exercise from a milestone not reached yet.
                .or_else(|| if lld_block && kind == ItemKind::Lld { rows.iter().find(|r| open(r)).map(|r| (r, false)) } else { None })
        };
        let Some((r, is_review)) = pick else { return Ok(None) };
        self.used.insert(r.0.clone());
        let prefix = match kind {
            ItemKind::Java => "Java",
            ItemKind::Lld => "LLD",
            ItemKind::Spring => "Spring",
            ItemKind::Backend => "Backend",
            ItemKind::Capstone => "Capstone",
            ItemKind::Interview => "Interview prep",
        };
        let next_step = next_checklist_step(kind, &r.5);
        let continuing = paced(kind) && !is_review && r.3 > 0;
        let title = match (is_review, next_step) {
            (true, _) => format!("Revise {prefix}: {}", r.1),
            _ if continuing => format!("{prefix}: continue {}", r.1),
            (false, Some(step)) if r.3 > 0 => format!("{prefix}: {} · {step}", r.1),
            _ => format!("{prefix}: {}", r.1),
        };
        let stage_note = format!("Current stage: {}.", ladder::stage_label(kind, r.3));
        let pace_note = if paced(kind) {
            " Go at your own pace: when you complete this, say whether to continue the topic next time or move on."
        } else {
            ""
        };
        Ok(Some(Choice {
            title,
            description: if is_review {
                format!("Revision is due. Recall it without notes first, then check. {stage_note}")
            } else {
                format!("{} {stage_note}{pace_note}", r.2)
            },
            category: category_for(kind),
            milestone_id: r.4.clone(),
            learning_item_id: Some(r.0.clone()),
            dsa_problem_id: None,
            plan_step_id: None,
        }))
    }

    /// The user picks questions from their own sheet; the plan only reserves the time and
    /// remembers where they stopped. It never names a question or a pattern.
    fn pick_dsa(&mut self) -> AppResult<Choice> {
        let s = setup::load(self.tx)?;
        let due: i32 = self.tx.query_row(
            "SELECT COUNT(*) FROM dsa_problems WHERE deleted_at IS NULL AND next_review_on <= ?1",
            [date_str(self.day)],
            |r| r.get(0),
        )?;
        let from = if s.dsa_position.is_empty() {
            "from where you stopped".to_string()
        } else {
            format!("from: {}", s.dsa_position)
        };
        let revision = match due {
            0 => String::new(),
            1 => " One problem you logged earlier is due for a re-solve, if you want to fit it in.".into(),
            n => format!(" {n} problems you logged earlier are due for a re-solve, if you want to fit one in."),
        };
        Ok(Choice {
            title: format!("DSA: {}", s.dsa_source),
            description: format!(
                "Continue {} {from}. Solve in C++ and give each question about 25 minutes before looking at hints. When you complete this, note where you stopped.{revision}",
                s.dsa_source
            ),
            category: TaskCategory::Dsa,
            milestone_id: None,
            learning_item_id: None,
            dsa_problem_id: None,
            plan_step_id: None,
        })
    }

    fn review(&self) -> AppResult<Choice> {
        let due: i32 = self.tx.query_row(
            "SELECT (SELECT COUNT(*) FROM dsa_problems WHERE deleted_at IS NULL AND next_review_on <= ?1)
                  + (SELECT COUNT(*) FROM learning_items WHERE deleted_at IS NULL AND next_review_on <= ?1)",
            params![date_str(self.day)],
            |r| r.get(0),
        )?;
        let due_note = match due {
            0 => "No revisions are due.".to_string(),
            1 => "1 revision is due.".to_string(),
            n => format!("{n} revisions are due."),
        };
        Ok(Choice {
            title: "Review and record progress".into(),
            description: format!(
                "Write down what you produced today, move stages only where you have evidence, and note one mistake to avoid. {due_note}"
            ),
            category: TaskCategory::Review,
            milestone_id: None,
            learning_item_id: None,
            dsa_problem_id: None,
            plan_step_id: None,
        })
    }
}

/// The track's current step; a finished track moves on to the next track with steps, else a "plan finished" placeholder.
fn plan_step_choice(conn: &Connection, track: &str) -> AppResult<Choice> {
    let label = plan_steps::label(track);
    let category = plan_steps::category(track);
    let Some((step, n, total)) = plan_steps::current(conn, track)? else {
        // Finished track: spend the block on the next track that still has steps, so no time is wasted.
        if let Some(next) = plan_steps::focus_track(conn)?.filter(|t| t != track) {
            let mut c = plan_step_choice(conn, &next)?;
            c.description = format!("Your {label} plan is done, so this block moves on. {}", c.description);
            return Ok(c);
        }
        return Ok(Choice {
            title: format!("{label}: plan finished"),
            description: format!(
                "Every step in your {label} plan is done. Upload your next plan in Plan setup, or use this time to revise."
            ),
            category,
            milestone_id: None,
            learning_item_id: None,
            dsa_problem_id: None,
            plan_step_id: None,
        });
    };
    let mut parts = Vec::new();
    if !step.notes.is_empty() {
        parts.push(step.notes.clone());
    }
    if let Some(m) = step.minutes {
        parts.push(format!("Estimated {} in total; it can take several sessions.", crate::util::human_minutes(m)));
    }
    parts.push(if step.status == StepStatus::Doing {
        "You started this step earlier. When you complete the task, say whether the step is done or continues.".into()
    } else {
        "When you complete the task, say whether the step is done or continues.".into()
    });
    Ok(Choice {
        title: format!("{label} · step {n} of {total}: {}", step.title),
        description: parts.join(" "),
        category,
        milestone_id: None,
        learning_item_id: None,
        dsa_problem_id: None,
        plan_step_id: Some(step.id),
    })
}

/// Adds one extra task for a track's next plan step (the "I have time for more" path).
pub fn add_next_step(tx: &Transaction, day: NaiveDate, track: &str, slot: Slot, minutes: i32) -> AppResult<Option<String>> {
    let ord: i32 = tx.query_row("SELECT COALESCE(MAX(ord), 0) + 1 FROM tasks WHERE plan_date = ?1", [date_str(day)], |r| r.get(0))?;
    add_step_card(tx, day, track, slot, minutes, ord, false)
}

/// A card for a track's current plan step. `generated` cards count toward the day's planned time, so a
/// planner block split in two keeps the day's total (owner request 2026-12-08).
pub fn add_step_card(tx: &Transaction, day: NaiveDate, track: &str, slot: Slot, minutes: i32, ord: i32, generated: bool) -> AppResult<Option<String>> {
    if plan_steps::current(tx, track)?.is_none() {
        return Ok(None);
    }
    let c = plan_step_choice(tx, track)?;
    let step = c.plan_step_id.clone();
    let id = crate::util::new_id();
    let mut f = content_fields(c);
    f.extend(fields! {
        "estimated_minutes" => minutes.clamp(5, 600), "priority" => 2, "plan_date" => date_str(day),
        "slot" => slot.as_str(), "ord" => ord, "status" => "todo", "source" => if generated { "generated" } else { "manual" },
        "evidence" => "", "manual_minutes" => 0
    });
    store::insert(tx, "tasks", &id, f)?;
    tx.execute("UPDATE tasks SET plan_step_id = ?1 WHERE id = ?2", params![step, id])?;
    Ok(Some(id))
}

/// Topics on the generic evidence ladder advance when the user says so, not on a fixed level.
pub fn paced(kind: ItemKind) -> bool {
    matches!(kind, ItemKind::Java | ItemKind::Backend | ItemKind::Interview)
}

fn category_for(kind: ItemKind) -> TaskCategory {
    match kind {
        ItemKind::Java => TaskCategory::Java,
        ItemKind::Lld => TaskCategory::Lld,
        ItemKind::Spring => TaskCategory::Spring,
        ItemKind::Backend => TaskCategory::Backend,
        ItemKind::Capstone => TaskCategory::Capstone,
        ItemKind::Interview => TaskCategory::Interview,
    }
}

fn next_checklist_step(kind: ItemKind, checklist_json: &str) -> Option<&'static str> {
    let done: std::collections::BTreeMap<String, bool> = serde_json::from_str(checklist_json).unwrap_or_default();
    ladder::checklist(kind)
        .iter()
        .find(|(k, _)| !done.get(*k).copied().unwrap_or(false))
        .map(|(_, label)| *label)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::services::tasks;
    use crate::util::parse_date;

    fn blocks() -> Vec<ScheduleBlock> {
        crate::db::seed::DEFAULT_BLOCKS
            .iter()
            .enumerate()
            .map(|(i, (slot, cat, title, m))| ScheduleBlock {
                id: format!("b{i}"),
                slot: Slot::parse(slot).unwrap(),
                category: cat.to_string(),
                title: title.to_string(),
                minutes: *m,
                ord: i as i32,
            })
            .collect()
    }

    #[test]
    fn modes_scale_to_capacity() {
        let cap = Capacity { reduced: 90, minimum: 25, normal: 150 };
        let sum = |v: Vec<PlannedBlock>| v.iter().map(|b| b.minutes).sum::<i32>();
        let normal = scale_blocks(&blocks(), StudyMode::Full, &cap);
        assert_eq!(normal.len(), 3, "Normal keeps every block");
        assert_eq!(sum(normal.clone()), 150);
        assert_eq!(normal.iter().map(|b| b.minutes).collect::<Vec<_>>(), blocks().iter().map(|b| b.minutes).collect::<Vec<_>>(), "the default schedule is already 150");
        let bigger = Capacity { normal: 180, ..cap.clone() };
        assert_eq!(sum(scale_blocks(&blocks(), StudyMode::Full, &bigger)), 180);
        let reduced = scale_blocks(&blocks(), StudyMode::Reduced, &cap);
        assert_eq!(reduced.len(), 2, "a Low day drops the workday block");
        assert!(reduced.iter().all(|b| b.slot == Slot::Night));
        assert_eq!(sum(reduced.clone()), 90);
        let low60 = scale_blocks(&blocks(), StudyMode::Reduced, &Capacity { reduced: 60, ..cap.clone() });
        assert_eq!(low60.iter().map(|b| (b.category.as_str(), b.minutes)).collect::<Vec<_>>(), vec![("focus", 35), ("dsa", 25)]);
        assert!(reduced.iter().all(|b| b.minutes >= 5));
        let min = scale_blocks(&blocks(), StudyMode::Minimum, &cap);
        assert_eq!(min.len(), 1, "no review block in the default");
        assert_eq!(min[0].category, "focus");
        assert_eq!(sum(min), 25);
    }

    #[test]
    fn today_is_generated_once_with_concrete_content() {
        let db = Db::open_in_memory().unwrap();
        let day = parse_date("2026-12-07").unwrap();
        db.tx(|tx| ensure_today(tx, day).map(|_| ())).unwrap();
        db.tx(|tx| ensure_today(tx, day).map(|_| ())).unwrap();
        let list = db.read(|c| tasks::for_date(c, day)).unwrap();
        assert_eq!(list.len(), 3, "one workday task, two at night");
        assert!(list.iter().all(|t| t.category != TaskCategory::Review), "no review task by default");
        assert_eq!(list.iter().filter(|t| t.slot == Slot::Workday).count(), 1);
        assert_eq!(list.iter().map(|t| t.estimated_minutes).sum::<i32>(), 150, "a Normal day");
        assert!(list.iter().any(|t| t.title.starts_with("Java: ")), "{:?}", list.iter().map(|t| &t.title).collect::<Vec<_>>());
        let linked: HashSet<_> = list.iter().filter_map(|t| t.learning_item_id.clone()).collect();
        assert_eq!(linked.len(), list.iter().filter(|t| t.learning_item_id.is_some()).count(), "no item assigned twice");
    }

    #[test]
    fn dsa_blocks_never_name_a_question() {
        let db = Db::open_in_memory().unwrap();
        let day = parse_date("2026-12-07").unwrap();
        db.tx(|tx| ensure_today(tx, day).map(|_| ())).unwrap();
        let dsa: Vec<_> = db.read(|c| tasks::for_date(c, day)).unwrap().into_iter().filter(|t| t.category == TaskCategory::Dsa).collect();
        assert_eq!(dsa.len(), 2);
        assert!(dsa.iter().all(|t| t.title == "DSA: Striver's A2Z sheet" && t.dsa_problem_id.is_none()));
    }

    #[test]
    fn java_follows_the_users_pace() {
        let db = Db::open_in_memory().unwrap();
        let day = parse_date("2026-12-07").unwrap();
        db.tx(|tx| ensure_today(tx, day).map(|_| ())).unwrap();
        let java = |db: &Db, d: NaiveDate| -> Vec<Task> {
            db.read(|c| tasks::for_date(c, d)).unwrap().into_iter().filter(|t| t.category == TaskCategory::Java).collect()
        };
        let first = java(&db, day)[0].clone();
        let complete = |db: &Db, id: &str, o: TopicOutcome, d: NaiveDate| {
            let input = CompleteTaskInput { task_id: id.into(), evidence: "Read and wrote examples".into(), manual_minutes: 20, topic_outcome: Some(o), dsa_position: None, start_next: None };
            db.tx(|tx| tasks::complete(tx, "dev", &input, d, chrono::Utc::now())).unwrap();
        };
        // Slow: the same topic continues tomorrow.
        complete(&db, &first.id, TopicOutcome::Continue, day);
        let tomorrow = parse_date("2026-12-08").unwrap();
        db.tx(|tx| ensure_today(tx, tomorrow).map(|_| ())).unwrap();
        let next_day = db.read(|c| tasks::for_date(c, tomorrow)).unwrap();
        let topic = first.title.trim_start_matches("Java: ");
        assert!(next_day.iter().any(|t| t.title == format!("Java: continue {topic}")), "{:?}", next_day.iter().map(|t| &t.title).collect::<Vec<_>>());

        // Fast: moving on, with "add next", adds the next topic for the same day.
        let night = java(&db, tomorrow).into_iter().find(|t| t.status == TaskStatus::Todo).unwrap();
        complete(&db, &night.id, TopicOutcome::MoveOnAddNext, tomorrow);
        let after = java(&db, tomorrow);
        let added = after.iter().find(|t| t.status == TaskStatus::Todo).expect("next topic added for today");
        assert_ne!(added.learning_item_id, night.learning_item_id);
        assert!(!added.title.contains("continue"));
    }

    #[test]
    fn an_untouched_old_schedule_moves_to_one_workday_task() {
        let db = Db::open_in_memory().unwrap();
        let day = parse_date("2026-12-07").unwrap();
        let old = |db: &Db, minutes_of_first: i32| {
            db.tx(|tx| {
                tx.execute("DELETE FROM schedule_blocks", [])?;
                for (i, (slot, cat, title, m)) in crate::db::seed::OLD_DEFAULT_BLOCKS.iter().enumerate() {
                    let m = if i == 0 { minutes_of_first } else { *m };
                    tx.execute(
                        "INSERT INTO schedule_blocks (id, slot, category, title, minutes, ord, created_at, updated_at) VALUES (?1,?2,?3,?4,?5,?6,'x','x')",
                        params![format!("old{i}"), slot, cat, title, m, i as i32],
                    )?;
                }
                kv_set(tx, KvTable::Meta, "planner_rev", "4")
            })
            .unwrap();
        };
        old(&db, 20);
        db.tx(|tx| ensure_today(tx, day).map(|_| ())).unwrap();
        let blocks = db.read(prefs::blocks).unwrap();
        assert_eq!(blocks.iter().map(|b| (b.slot.as_str(), b.category.as_str(), b.minutes)).collect::<Vec<_>>(),
            vec![("workday", "dsa", 30), ("night", "focus", 75), ("night", "dsa", 45)]);
        let list = db.read(|c| tasks::for_date(c, day)).unwrap();
        assert_eq!(list.iter().filter(|t| t.slot == Slot::Workday).count(), 1);
        assert_eq!(list.iter().map(|t| t.estimated_minutes).sum::<i32>(), 150);

        // A schedule the user changed is left as it is.
        let db = Db::open_in_memory().unwrap();
        old(&db, 25);
        db.tx(|tx| ensure_today(tx, day).map(|_| ())).unwrap();
        assert_eq!(db.read(prefs::blocks).unwrap().len(), 6);

        // The rev-5 default (with the night review) loses the review; today's untouched review task goes too.
        let db = Db::open_in_memory().unwrap();
        db.tx(|tx| {
            tx.execute("DELETE FROM schedule_blocks", [])?;
            for (i, (slot, cat, title, m)) in crate::db::seed::REV5_DEFAULT_BLOCKS.iter().enumerate() {
                tx.execute(
                    "INSERT INTO schedule_blocks (id, slot, category, title, minutes, ord, created_at, updated_at) VALUES (?1,?2,?3,?4,?5,?6,'x','x')",
                    params![format!("r{i}"), slot, cat, title, m, i as i32],
                )?;
            }
            kv_set(tx, KvTable::Meta, "planner_rev", PLANNER_REV)?;
            ensure_today(tx, day).map(|_| ())
        })
        .unwrap();
        assert_eq!(db.read(|c| tasks::for_date(c, day)).unwrap().iter().filter(|t| t.category == TaskCategory::Review).count(), 1);
        db.tx(|tx| kv_set(tx, KvTable::Meta, "planner_rev", "5").and_then(|_| ensure_today(tx, day).map(|_| ()))).unwrap();
        assert_eq!(db.read(prefs::blocks).unwrap().iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), vec!["r0", "r1", "r2"]);
        let list = db.read(|c| tasks::for_date(c, day)).unwrap();
        assert!(list.iter().all(|t| t.category != TaskCategory::Review), "{:?}", list.iter().map(|t| &t.title).collect::<Vec<_>>());
        assert_eq!(list.iter().map(|t| t.estimated_minutes).sum::<i32>(), 150);
    }

    #[test]
    fn low_drops_a_workday_task_with_only_an_accidental_start() {
        let db = Db::open_in_memory().unwrap();
        let day = parse_date("2026-12-08").unwrap();
        db.tx(|tx| ensure_today(tx, day).map(|_| ())).unwrap();
        let work = db.read(|c| tasks::for_date(c, day)).unwrap().into_iter().find(|t| t.slot == Slot::Workday).unwrap();
        let t0 = chrono::Utc::now();
        db.tx(|tx| crate::services::sessions::start(tx, "dev", &work.id, day, t0).map(|_| ())).unwrap();
        db.tx(|tx| crate::services::sessions::finish(tx, "dev", SessionState::Stopped, t0 + chrono::Duration::seconds(4)).map(|_| ())).unwrap();
        db.tx(|tx| set_mode(tx, day, StudyMode::Reduced, day)).unwrap();
        let list = db.read(|c| tasks::for_date(c, day)).unwrap();
        assert!(list.iter().all(|t| t.slot == Slot::Night), "{:?}", list.iter().map(|t| (&t.slot, &t.title)).collect::<Vec<_>>());
        assert_eq!(list.iter().map(|t| t.estimated_minutes).sum::<i32>(), 60);
    }

    #[test]
    fn started_tasks_follow_the_day_down_after_high() {
        let db = Db::open_in_memory().unwrap();
        let day = parse_date("2026-12-08").unwrap();
        db.tx(|tx| ensure_today(tx, day).map(|_| ())).unwrap();
        db.tx(|tx| set_mode(tx, day, StudyMode::Reduced, day)).unwrap();
        // A few minutes on each night task, then High, then back to Low.
        let t0 = chrono::Utc::now();
        for t in db.read(|c| tasks::for_date(c, day)).unwrap() {
            db.tx(|tx| crate::services::sessions::start(tx, "dev", &t.id, day, t0).map(|_| ())).unwrap();
            db.tx(|tx| crate::services::sessions::finish(tx, "dev", SessionState::Stopped, t0 + chrono::Duration::minutes(3)).map(|_| ())).unwrap();
        }
        db.tx(|tx| crate::services::day_level::set(tx, day, "high", day)).unwrap();
        db.tx(|tx| crate::services::day_level::set(tx, day, "low", day)).unwrap();
        let list = db.read(|c| tasks::for_date(c, day)).unwrap();
        let open: Vec<_> = list.iter().filter(|t| t.status != TaskStatus::Skipped).collect();
        assert_eq!(open.iter().map(|t| t.estimated_minutes).sum::<i32>(), 60, "{:?}", open.iter().map(|t| (&t.slot, t.estimated_minutes, &t.title)).collect::<Vec<_>>());
        assert!(open.iter().all(|t| t.slot == Slot::Night));
    }

    #[test]
    fn extra_time_on_a_finished_card_shortens_the_next_card_of_that_track() {
        let db = Db::open_in_memory().unwrap();
        let day = parse_date("2026-12-08").unwrap();
        db.tx(|tx| ensure_today(tx, day).map(|_| ())).unwrap();
        let list = db.read(|c| tasks::for_date(c, day)).unwrap();
        let work = list.iter().find(|t| t.slot == Slot::Workday).unwrap().clone();
        let night_dsa = list.iter().find(|t| t.slot == Slot::Night && t.category == work.category).unwrap().clone();
        // 50 minutes on the 30-minute workday card.
        let input = CompleteTaskInput { task_id: work.id.clone(), evidence: "Solved three".into(), manual_minutes: work.estimated_minutes + 20, topic_outcome: None, dsa_position: None, start_next: None };
        db.tx(|tx| tasks::complete(tx, "dev", &input, day, chrono::Utc::now()).map(|_| ())).unwrap();
        db.tx(|tx| replan(tx, day)).unwrap();
        let after = db.read(|c| tasks::for_date(c, day)).unwrap();
        let n = after.iter().find(|t| t.id == night_dsa.id).unwrap();
        assert_eq!(n.estimated_minutes, night_dsa.estimated_minutes - 20, "the 20 extra minutes came off the night DSA card");
        let other = after.iter().find(|t| t.slot == Slot::Night && t.category != work.category).unwrap();
        let before_other = list.iter().find(|t| t.id == other.id).unwrap();
        assert_eq!(other.estimated_minutes, before_other.estimated_minutes, "other tracks keep their time");
    }

    #[test]
    fn switching_modes_keeps_started_work() {
        let db = Db::open_in_memory().unwrap();
        let day = parse_date("2026-12-07").unwrap();
        db.tx(|tx| ensure_today(tx, day).map(|_| ())).unwrap();
        let first = db.read(|c| tasks::for_date(c, day)).unwrap()[0].clone();
        db.tx(|tx| crate::services::sessions::start(tx, "dev", &first.id, day, chrono::Utc::now()).map(|_| ())).unwrap();
        db.tx(|tx| set_mode(tx, day, StudyMode::Minimum, day)).unwrap();
        let list = db.read(|c| tasks::for_date(c, day)).unwrap();
        assert_eq!(list.len(), 2, "the minimum focus block + the started workday task");
        assert!(list.iter().any(|t| t.id == first.id));
        db.tx(|tx| set_mode(tx, day, StudyMode::Full, day)).unwrap();
        assert_eq!(db.read(|c| tasks::for_date(c, day)).unwrap().len(), 3);
        let plan = db.read(|c| get_plan(c, day)).unwrap().unwrap();
        assert_eq!(plan.mode, StudyMode::Full);
    }
}
