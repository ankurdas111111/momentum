use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use serde_json::Value;

use crate::error::{invalid, AppError, AppResult};
use crate::fields;
use crate::models::*;
use crate::services::{achievements, learning, plan_steps, planner, sessions, setup};
use crate::store::{self, Fields};
use crate::util::{add_days, date_str, new_id, parse_date, ts};

pub const COLS: &str = "t.id, t.title, t.description, t.category, t.estimated_minutes, t.priority, t.milestone_id,
  t.learning_item_id, t.dsa_problem_id, t.plan_date, t.slot, t.ord, t.status, t.source, t.evidence,
  t.manual_minutes, t.completed_at,
  (SELECT COALESCE(SUM(s.accumulated_seconds), 0) FROM study_sessions s
    WHERE s.task_id = t.id AND s.deleted_at IS NULL AND s.state IN ('completed','stopped')),
  t.plan_step_id";

pub fn map_row(r: &Row) -> rusqlite::Result<Task> {
    let cat: String = r.get(3)?;
    let slot: String = r.get(10)?;
    let status: String = r.get(12)?;
    let source: String = r.get(13)?;
    let secs: i64 = r.get(17)?;
    Ok(Task {
        id: r.get(0)?,
        title: r.get(1)?,
        description: r.get(2)?,
        category: TaskCategory::parse(&cat).unwrap_or(TaskCategory::Other),
        estimated_minutes: r.get(4)?,
        priority: r.get(5)?,
        milestone_id: r.get(6)?,
        learning_item_id: r.get(7)?,
        dsa_problem_id: r.get(8)?,
        plan_step_id: r.get(18)?,
        plan_date: r.get(9)?,
        slot: Slot::parse(&slot).unwrap_or(Slot::Any),
        ord: r.get(11)?,
        status: TaskStatus::parse(&status).unwrap_or(TaskStatus::Todo),
        generated: source == "generated",
        evidence: r.get(14)?,
        manual_minutes: r.get(15)?,
        session_minutes: ((secs + 30) / 60) as i32,
        completed_at: r.get(16)?,
    })
}

fn query(conn: &Connection, filter: &str, args: &[&dyn rusqlite::ToSql]) -> AppResult<Vec<Task>> {
    let sql = format!(
        "SELECT {COLS} FROM tasks t WHERE t.deleted_at IS NULL AND {filter}
         ORDER BY t.plan_date, CASE t.slot WHEN 'workday' THEN 0 WHEN 'night' THEN 1 ELSE 2 END, t.ord, t.created_at"
    );
    let mut st = conn.prepare(&sql)?;
    let rows = st.query_map(args, map_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Task> {
    query(conn, "t.id = ?1", &[&id])?.pop().ok_or_else(|| AppError::NotFound("task".into()))
}

pub fn for_date(conn: &Connection, day: NaiveDate) -> AppResult<Vec<Task>> {
    query(conn, "t.plan_date = ?1", &[&date_str(day)])
}

/// Unfinished tasks from the last 7 days. Never moved automatically: no silent workload doubling.
pub fn carryover(conn: &Connection, today: NaiveDate) -> AppResult<Vec<Task>> {
    query(
        conn,
        "t.status = 'todo' AND t.plan_date >= ?1 AND t.plan_date < ?2",
        &[&date_str(add_days(today, -7)), &date_str(today)],
    )
}

pub fn backlog(conn: &Connection) -> AppResult<Vec<Task>> {
    query(conn, "t.plan_date IS NULL AND t.status = 'todo'", &[])
}

fn validate_minutes(m: i32) -> AppResult<()> {
    if !(5..=600).contains(&m) {
        return invalid("Estimated time is 5-600 minutes.");
    }
    Ok(())
}

pub fn create(tx: &Transaction, n: &NewTask) -> AppResult<Task> {
    let title = n.title.trim();
    if title.is_empty() {
        return invalid("Give the task a title.");
    }
    validate_minutes(n.estimated_minutes)?;
    let priority = n.priority.unwrap_or(2);
    if !(1..=3).contains(&priority) {
        return invalid("Priority is 1 (high) to 3 (low).");
    }
    if let Some(d) = &n.plan_date {
        parse_date(d).ok_or_else(|| AppError::Validation("Invalid date".into()))?;
    }
    let ord: i32 = tx.query_row(
        "SELECT COALESCE(MAX(ord), 0) + 1 FROM tasks WHERE plan_date IS ?1",
        [&n.plan_date],
        |r| r.get(0),
    )?;
    let id = new_id();
    store::insert(tx, "tasks", &id, fields! {
        "title" => title,
        "description" => n.description.clone().unwrap_or_default().trim(),
        "category" => n.category.as_str(),
        "estimated_minutes" => n.estimated_minutes,
        "priority" => priority,
        "milestone_id" => n.milestone_id,
        "learning_item_id" => n.learning_item_id,
        "dsa_problem_id" => n.dsa_problem_id,
        "plan_date" => n.plan_date,
        "slot" => n.slot.unwrap_or(Slot::Any).as_str(),
        "ord" => ord,
        "status" => "todo",
        "source" => "manual",
        "evidence" => "",
        "manual_minutes" => 0
    })?;
    get(tx, &id)
}

pub fn update(tx: &Transaction, id: &str, p: &TaskPatch) -> AppResult<Task> {
    let mut f = Fields::new();
    if let Some(t) = &p.title {
        if t.trim().is_empty() {
            return invalid("Title cannot be empty.");
        }
        f.insert("title".into(), t.trim().into());
    }
    if let Some(d) = &p.description {
        f.insert("description".into(), d.trim().into());
    }
    if let Some(c) = p.category {
        f.insert("category".into(), c.as_str().into());
    }
    if let Some(m) = p.estimated_minutes {
        validate_minutes(m)?;
        f.insert("estimated_minutes".into(), m.into());
    }
    if let Some(pr) = p.priority {
        if !(1..=3).contains(&pr) {
            return invalid("Priority is 1 (high) to 3 (low).");
        }
        f.insert("priority".into(), pr.into());
    }
    if let Some(s) = p.slot {
        f.insert("slot".into(), s.as_str().into());
    }
    if let Some(e) = &p.evidence {
        f.insert("evidence".into(), e.trim().into());
    }
    if let Some(m) = p.manual_minutes {
        if !(0..=600).contains(&m) {
            return invalid("Minutes are 0-600.");
        }
        f.insert("manual_minutes".into(), m.into());
    }
    store::update(tx, "tasks", id, f)?;
    get(tx, id)
}

/// Completes a task with evidence. If its focus session is running on this device, that session
/// is closed as completed in the same transaction.
pub fn complete(
    tx: &Transaction,
    device_id: &str,
    input: &CompleteTaskInput,
    today: NaiveDate,
    now: DateTime<Utc>,
) -> AppResult<Task> {
    let task = get(tx, &input.task_id)?;
    let evidence = input.evidence.trim();
    if evidence.len() < 3 {
        return invalid("Write a line of evidence: what you did, solved or can now explain.");
    }
    if !(0..=600).contains(&input.manual_minutes) {
        return invalid("Minutes are 0-600.");
    }
    if let Some(s) = sessions::active(tx, device_id)? {
        if s.task_id.as_deref() == Some(task.id.as_str()) {
            sessions::finish(tx, device_id, SessionState::Completed, now)?;
        }
    }
    let plan_date = task.plan_date.clone().unwrap_or_else(|| date_str(today));
    store::update(tx, "tasks", &task.id, fields! {
        "status" => "done", "evidence" => evidence, "manual_minutes" => input.manual_minutes,
        "completed_at" => ts(now), "plan_date" => plan_date
    })?;
    if let Some(d) = parse_date(&plan_date) {
        achievements::check_recovery(tx, d)?;
    }
    if let Some(pos) = &input.dsa_position {
        if task.category == TaskCategory::Dsa {
            setup::set_dsa_position(tx, pos)?;
        }
    }
    let start_next = input.start_next == Some(true);
    if let (Some(mut outcome), Some(step_id)) = (input.topic_outcome, &task.plan_step_id) {
        if start_next && outcome == TopicOutcome::MoveOnAddNext {
            outcome = TopicOutcome::MoveOn; // the next step is added below, sized to the time left
        }
        apply_step_outcome(tx, &task, step_id, outcome, today)?;
        if start_next && outcome != TopicOutcome::Continue {
            continue_with_next_step(tx, device_id, &task, today, now)?;
        }
    } else if let (Some(outcome), Some(item_id)) = (input.topic_outcome, &task.learning_item_id) {
        apply_topic_outcome(tx, &task, item_id, outcome, today)?;
    }
    get(tx, &task.id)
}

/// "Finish and start the next step": the finished card keeps the time actually used (rounded up to 5 min)
/// and the rest of its minutes become a card for the next step of the track, whose timer starts now. The
/// day's planned total does not change (owner request 2026-12-08). Past the planned time there is nothing
/// left to hand on: a later card of today for that step is started instead, or a 25-minute extra card.
fn continue_with_next_step(tx: &Transaction, device_id: &str, task: &Task, today: NaiveDate, now: DateTime<Utc>) -> AppResult<Option<String>> {
    if task.plan_date.as_deref() != Some(date_str(today).as_str()) {
        return Ok(None);
    }
    let Some(step) = task.plan_step_id.as_deref().map(|id| plan_steps::get(tx, id)).transpose()?.flatten() else { return Ok(None) };
    let Some((next, _, _)) = plan_steps::current(tx, &step.track)? else { return Ok(None) };
    let done = get(tx, &task.id)?;
    let used = ((done.session_minutes + done.manual_minutes + 4) / 5 * 5).max(5);
    let left = done.estimated_minutes - used;
    let id = if left >= 5 {
        store::update(tx, "tasks", &task.id, fields! {"estimated_minutes" => used})?;
        planner::add_step_card(tx, today, &step.track, task.slot, left, task.ord, task.generated)?
    } else {
        let later: Option<String> = tx
            .query_row(
                "SELECT t.id FROM tasks t WHERE t.plan_date = ?1 AND t.deleted_at IS NULL AND t.status = 'todo' AND t.plan_step_id = ?2
                   AND NOT EXISTS (SELECT 1 FROM study_sessions s WHERE s.task_id = t.id AND s.deleted_at IS NULL AND s.state != 'abandoned')
                 ORDER BY CASE t.slot WHEN 'workday' THEN 0 WHEN 'any' THEN 1 ELSE 2 END, t.ord LIMIT 1",
                params![date_str(today), next.id],
                |r| r.get(0),
            )
            .optional()?;
        match later {
            Some(id) => Some(id),
            None => planner::add_next_step(tx, today, &step.track, task.slot, next.minutes.unwrap_or(25).min(25))?,
        }
    };
    if let Some(id) = &id {
        // Another task's timer may be running (Complete from the list); never take it over.
        if sessions::active(tx, device_id)?.is_none() {
            sessions::start(tx, device_id, id, today, now)?;
        }
    }
    Ok(id)
}

/// Uploaded plan: "continue" keeps the step, "done" moves the track to its next step.
fn apply_step_outcome(tx: &Transaction, task: &Task, step_id: &str, outcome: TopicOutcome, today: NaiveDate) -> AppResult<()> {
    let Some(step) = plan_steps::get(tx, step_id)? else { return Ok(()) }; // replaced by a newer upload
    if outcome == TopicOutcome::Continue {
        if step.status == StepStatus::Todo {
            plan_steps::set_status(tx, step_id, StepStatus::Doing, today)?;
        }
        return Ok(());
    }
    plan_steps::set_status(tx, step_id, StepStatus::Done, today)?;
    planner::replan(tx, today)?;
    if outcome == TopicOutcome::MoveOnAddNext {
        let next = plan_steps::current(tx, &step.track)?.map(|(s, _, _)| s.id);
        let planned: i64 = tx.query_row(
            "SELECT COUNT(*) FROM tasks WHERE plan_date = ?1 AND deleted_at IS NULL AND status = 'todo' AND plan_step_id = ?2",
            params![date_str(today), next],
            |r| r.get(0),
        )?;
        if next.is_some() && planned == 0 {
            planner::add_next_step(tx, today, &step.track, task.slot, task.estimated_minutes)?;
        }
    }
    Ok(())
}

/// The user's pace decides what comes next: "continue" keeps the topic for the next session,
/// "move on" marks it understood so the next topic is planned (today, if a block is still free).
fn apply_topic_outcome(tx: &Transaction, task: &Task, item_id: &str, outcome: TopicOutcome, today: NaiveDate) -> AppResult<()> {
    let item = learning::get(tx, item_id, today)?;
    if !planner::paced(item.kind) {
        return Ok(());
    }
    let stage = match outcome {
        TopicOutcome::Continue => item.stage.max(1),
        TopicOutcome::MoveOn | TopicOutcome::MoveOnAddNext => item.stage.max(2),
    };
    if stage != item.stage {
        learning::update(tx, item_id, &ItemPatch { stage: Some(stage), ..Default::default() }, today)?;
    }
    if outcome == TopicOutcome::Continue {
        return Ok(());
    }
    planner::replan(tx, today)?;
    if outcome == TopicOutcome::MoveOnAddNext {
        // Only add a task when no untouched block of today already took the next topic.
        let planned: i64 = tx.query_row(
            "SELECT COUNT(*) FROM tasks t JOIN learning_items li ON li.id = t.learning_item_id
             WHERE t.plan_date = ?1 AND t.deleted_at IS NULL AND t.status = 'todo' AND li.kind = ?2",
            params![date_str(today), item.kind.as_str()],
            |r| r.get(0),
        )?;
        if planned == 0 {
            planner::add_next_topic(tx, today, item.kind, task.slot, task.estimated_minutes)?;
        }
    }
    Ok(())
}

pub fn reopen(tx: &Transaction, id: &str) -> AppResult<Task> {
    store::update(tx, "tasks", id, fields! {"status" => "todo", "completed_at" => Value::Null})?;
    get(tx, id)
}

pub fn skip(tx: &Transaction, id: &str) -> AppResult<Task> {
    store::update(tx, "tasks", id, fields! {"status" => "skipped"})?;
    get(tx, id)
}

/// Move to a date (or the backlog with None). Skipped tasks come back as to-do.
pub fn move_to(tx: &Transaction, id: &str, date: Option<String>, slot: Option<Slot>) -> AppResult<Task> {
    if let Some(d) = &date {
        parse_date(d).ok_or_else(|| AppError::Validation("Invalid date".into()))?;
    }
    let task = get(tx, id)?;
    if task.status == TaskStatus::Done {
        return invalid("Completed work stays on the day it was done.");
    }
    // A task the user moved is theirs now: the planner must not delete or resize it on the next
    // replan, as it does with its own block tasks (review 2026-12-08).
    let mut f = fields! {"plan_date" => date, "status" => "todo", "source" => "manual"};
    if let Some(s) = slot {
        f.insert("slot".into(), s.as_str().into());
    }
    store::update(tx, "tasks", id, f)?;
    get(tx, id)
}

pub fn delete(tx: &Transaction, id: &str) -> AppResult<()> {
    let task = get(tx, id)?;
    if task.status == TaskStatus::Done {
        return invalid("Completed tasks are part of your history. Reopen it first if it was logged by mistake.");
    }
    // A planner task the user deleted must not come back on the next replan.
    let generated: bool = tx.query_row("SELECT source = 'generated' FROM tasks WHERE id = ?1", [id], |r| r.get(0))?;
    if generated {
        crate::db::kv_set(tx, crate::db::KvTable::Meta, &format!("userDeleted:{id}"), "1")?;
    }
    store::soft_delete(tx, "tasks", id)
}

pub fn reorder(tx: &Transaction, ids: &[String]) -> AppResult<()> {
    for (i, id) in ids.iter().enumerate() {
        store::update(tx, "tasks", id, fields! {"ord" => i as i32})?;
    }
    Ok(())
}

/// Count of tasks for a day, used by reminders.
pub fn remaining_minutes(conn: &Connection, day: NaiveDate) -> AppResult<i32> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(estimated_minutes), 0) FROM tasks
         WHERE deleted_at IS NULL AND status = 'todo' AND plan_date = ?1",
        params![date_str(day)],
        |r| r.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    #[test]
    fn a_moved_planner_task_survives_the_next_replan() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-08").unwrap();
        let tomorrow = parse_date("2026-12-09").unwrap();
        db.tx(|tx| crate::services::planner::ensure_today(tx, today).map(|_| ())).unwrap();
        let t = for_date(&db.lock(), today).unwrap().into_iter().next().unwrap();
        db.tx(|tx| move_to(tx, &t.id, Some("2026-12-09".into()), None).map(|_| ())).unwrap();
        db.tx(|tx| crate::services::planner::ensure_today(tx, tomorrow).map(|_| ())).unwrap();
        db.tx(|tx| crate::services::planner::replan(tx, tomorrow)).unwrap();
        assert!(for_date(&db.lock(), tomorrow).unwrap().iter().any(|x| x.id == t.id), "the moved task is still there");
        // And a planner task the user deleted stays deleted after a replan.
        let gone = for_date(&db.lock(), tomorrow).unwrap().into_iter().find(|x| x.id != t.id).unwrap();
        db.tx(|tx| delete(tx, &gone.id)).unwrap();
        db.tx(|tx| crate::services::planner::replan(tx, tomorrow)).unwrap();
        assert!(!for_date(&db.lock(), tomorrow).unwrap().iter().any(|x| x.id == gone.id));
    }

    #[test]
    fn complete_requires_evidence_and_done_tasks_are_protected() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-05").unwrap();
        let t = db
            .tx(|tx| create(tx, &NewTask {
                title: "Parking lot classes".into(), description: None, category: TaskCategory::Lld,
                estimated_minutes: 40, priority: None, plan_date: Some("2026-12-05".into()), slot: None,
                milestone_id: None, learning_item_id: None, dsa_problem_id: None,
            }))
            .unwrap();
        let bad = CompleteTaskInput { task_id: t.id.clone(), evidence: " ".into(), manual_minutes: 30, topic_outcome: None, dsa_position: None, start_next: None };
        assert!(db.tx(|tx| complete(tx, "dev", &bad, today, Utc::now())).is_err());
        let ok = CompleteTaskInput { task_id: t.id.clone(), evidence: "Wrote Spot/Level/Ticket classes".into(), manual_minutes: 30, topic_outcome: None, dsa_position: None, start_next: None };
        let done = db.tx(|tx| complete(tx, "dev", &ok, today, Utc::now())).unwrap();
        assert_eq!(done.status, TaskStatus::Done);
        assert!(db.tx(|tx| delete(tx, &t.id)).is_err());
        assert!(db.tx(|tx| move_to(tx, &t.id, None, None)).is_err());
        let m = db.read(|c| sessions::minutes_by_date(c, today, today)).unwrap();
        assert_eq!(m.get("2026-12-05"), Some(&30));
    }
}
