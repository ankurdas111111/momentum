//! Low / Normal / High days (owner request 2026-12-07). Low, Normal and Minimum are the stored day
//! modes (reduced, full, minimum). High is a Normal day plus one extra task for the next plan step,
//! remembered locally so it can be taken back if it is still untouched.

use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, Transaction};

use crate::db::{kv_get, kv_set, KvTable};
use crate::error::{invalid, AppResult};
use crate::models::*;
use crate::fields;
use crate::services::{plan_steps, planner, prefs, review, tasks};
use crate::store;
use crate::util::date_str;

pub const HIGH_EXTRA_MINUTES: i32 = 30;

fn key(day: NaiveDate) -> String {
    format!("highDay:{}", date_str(day))
}

/// The extra task of a High day, if it still exists.
fn extra_task(conn: &Connection, day: NaiveDate) -> AppResult<Option<Task>> {
    let Some(raw) = kv_get(conn, KvTable::Meta, &key(day))?.filter(|s| !s.is_empty()) else { return Ok(None) };
    let id = raw.trim_start_matches('+');
    Ok(tasks::get(conn, id).ok().filter(|t| t.status != TaskStatus::Skipped))
}

pub fn is_high(conn: &Connection, day: NaiveDate) -> AppResult<bool> {
    Ok(extra_task(conn, day)?.is_some())
}

/// Removes the High-day extra task unless work was already done on it.
fn drop_extra(tx: &Transaction, day: NaiveDate) -> AppResult<()> {
    let extended = kv_get(tx, KvTable::Meta, &key(day))?.is_some_and(|v| v.starts_with('+'));
    if let Some(t) = extra_task(tx, day)? {
        if extended {
            // High only lengthened an existing Any time task: take back just its 30 minutes.
            if t.status == TaskStatus::Todo {
                store::update(tx, "tasks", &t.id, fields! {"estimated_minutes" => (t.estimated_minutes - HIGH_EXTRA_MINUTES).max(5)})?;
            }
        } else {
            // Any work on it (a running or paused timer, stopped time, typed minutes) keeps it (review 2026-12-08).
            let worked: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM study_sessions WHERE task_id = ?1 AND deleted_at IS NULL AND state != 'abandoned')
                        OR (SELECT manual_minutes FROM tasks WHERE id = ?1) > 0",
                [&t.id],
                |r| r.get(0),
            )?;
            if t.status == TaskStatus::Todo && !worked {
                store::soft_delete(tx, "tasks", &t.id)?;
            }
        }
    }
    kv_set(tx, KvTable::Meta, &key(day), "")
}

pub fn set(tx: &Transaction, day: NaiveDate, level: &str, today: NaiveDate) -> AppResult<()> {
    let mode = match level {
        "minimum" => StudyMode::Minimum,
        "low" => StudyMode::Reduced,
        "normal" | "high" => StudyMode::Full,
        _ => return invalid("Choose Minimum, Low, Normal or High."),
    };
    review::plan_day(tx, day, mode, today)?;
    if level != "high" {
        return drop_extra(tx, day);
    }
    // A High day is Normal plus the extra task, and its total says so.
    let high = prefs::capacity(tx)?.normal + HIGH_EXTRA_MINUTES;
    store::update(tx, "daily_plans", &planner::plan_id(day), fields! {"capacity_minutes" => high})?;
    if extra_task(tx, day)?.is_some() {
        return Ok(());
    }
    let (id, extended) = add_extra_detail(tx, day, HIGH_EXTRA_MINUTES)?;
    kv_set(tx, KvTable::Meta, &key(day), &if extended { format!("+{id}") } else { id })
}


/// One extra task for a day: the next plan step (a non-DSA track first, then DSA), or a revision
/// task when no plan steps are left. Used by High days and by "Add 30 min" after a won day.
pub fn add_extra(tx: &Transaction, day: NaiveDate, minutes: i32) -> AppResult<String> {
    Ok(add_extra_detail(tx, day, minutes)?.0)
}

/// As `add_extra`, also saying whether an existing open Any time task was lengthened (true) or a new one added.
fn add_extra_detail(tx: &Transaction, day: NaiveDate, minutes: i32) -> AppResult<(String, bool)> {
    // Any time holds one open task (owner request 2026-12-08): more time extends it instead of adding another.
    let open: Option<(String, i32)> = tx
        .query_row(
            "SELECT id, estimated_minutes FROM tasks
             WHERE plan_date = ?1 AND slot = 'any' AND status = 'todo' AND deleted_at IS NULL
               AND (plan_step_id IS NOT NULL OR title LIKE 'Extra time:%')
             ORDER BY ord LIMIT 1",
            [date_str(day)],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((id, m)) = open {
        store::update(tx, "tasks", &id, fields! {"estimated_minutes" => (m + minutes).min(600)})?;
        return Ok((id, true));
    }
    let track = match plan_steps::focus_track(tx)? {
        Some(t) => Some(t),
        None if plan_steps::current(tx, "dsa")?.is_some() => Some("dsa".to_string()),
        None => None,
    };
    let added = match track {
        Some(t) => planner::add_next_step(tx, day, &t, Slot::Any, minutes)?,
        None => None,
    };
    // Without plan steps left, the extra time goes to revision of what was studied.
    let id = match added {
        Some(id) => id,
        None => {
            let id = crate::util::new_id();
            let ord: i32 = tx.query_row("SELECT COALESCE(MAX(ord), 0) + 1 FROM tasks WHERE plan_date = ?1", [date_str(day)], |r| r.get(0))?;
            store::insert(tx, "tasks", &id, fields! {
                "title" => "Extra time: revise today's hardest topic",
                "description" => "Go back over what felt hardest today: re-solve, re-explain or re-build it from memory.",
                "category" => "review", "estimated_minutes" => minutes, "priority" => 2,
                "plan_date" => date_str(day), "slot" => Slot::Any.as_str(), "ord" => ord, "status" => "todo",
                "source" => "manual", "evidence" => "", "manual_minutes" => 0
            })?;
            id
        }
    };
    Ok((id, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::util::parse_date;

    #[test]
    fn leaving_high_keeps_an_extra_with_a_running_timer() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-08").unwrap();
        db.tx(|tx| planner::ensure_today(tx, today).map(|_| ())).unwrap();
        db.tx(|tx| set(tx, today, "high", today)).unwrap();
        let extra = db.read(|c| extra_task(c, today)).unwrap().unwrap();
        db.tx(|tx| crate::services::sessions::start(tx, "dev", &extra.id, today, chrono::Utc::now()).map(|_| ())).unwrap();
        db.tx(|tx| set(tx, today, "normal", today)).unwrap();
        assert!(db.read(|c| tasks::for_date(c, today)).unwrap().iter().any(|t| t.id == extra.id), "a timed task is never deleted");
    }

    #[test]
    fn high_adds_one_extra_plan_task_and_other_levels_take_it_back() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-07").unwrap();
        db.tx(|tx| plan_steps::import(tx, "track,step,title,total_minutes\njava,1,Generics,60\njava,2,Streams,90\n", today).map(|_| ())).unwrap();
        let count = |db: &Db| db.read(|c| tasks::for_date(c, today)).unwrap().len();
        let before = count(&db);

        db.tx(|tx| set(tx, today, "high", today)).unwrap();
        assert!(db.read(|c| is_high(c, today)).unwrap());
        assert_eq!(count(&db), before + 1);
        db.tx(|tx| set(tx, today, "high", today)).unwrap();
        assert_eq!(count(&db), before + 1, "choosing High twice adds one task, not two");

        db.tx(|tx| set(tx, today, "normal", today)).unwrap();
        assert!(!db.read(|c| is_high(c, today)).unwrap());
        assert_eq!(count(&db), before);
        assert!(db.tx(|tx| set(tx, today, "huge", today)).is_err());
    }

    /// Minutes still to do and minutes already done or started, over today's open and finished tasks.
    fn day_minutes(db: &Db, day: NaiveDate) -> (i32, i32) {
        let list = db.read(|c| tasks::for_date(c, day)).unwrap();
        let todo = list.iter().filter(|t| t.status == TaskStatus::Todo).map(|t| t.estimated_minutes).sum();
        let done = list.iter().filter(|t| t.status == TaskStatus::Done).map(|t| t.estimated_minutes).sum();
        (todo, done)
    }

    #[test]
    fn switching_levels_mid_day_keeps_finished_work_and_fits_the_rest() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-07").unwrap();
        db.tx(|tx| planner::ensure_today(tx, today).map(|_| ())).unwrap();
        let cap = |db: &Db| db.read(|c| Ok(planner::get_plan(c, today)?.unwrap().capacity_minutes)).unwrap();

        // Start Low (60) and finish the biggest task.
        db.tx(|tx| set(tx, today, "low", today)).unwrap();
        assert_eq!(day_minutes(&db, today), (60, 0));
        let first = db.read(|c| tasks::for_date(c, today)).unwrap().into_iter().max_by_key(|t| t.estimated_minutes).unwrap();
        let done_low = first.estimated_minutes;
        let input = CompleteTaskInput { task_id: first.id.clone(), evidence: "did it".into(), manual_minutes: done_low, topic_outcome: None, dsa_position: None, start_next: None };
        db.tx(|tx| tasks::complete(tx, "dev", &input, today, chrono::Utc::now()).map(|_| ())).unwrap();

        // Up to Normal (150): finished work counts, the rest (including a top-up) fills the day.
        db.tx(|tx| set(tx, today, "normal", today)).unwrap();
        let (todo, done) = day_minutes(&db, today);
        assert_eq!(done, done_low);
        assert_eq!(todo + done, 150);
        let list = db.read(|c| tasks::for_date(c, today)).unwrap();
        assert!(list.iter().all(|t| !t.title.ends_with("(more time)")), "no split slices");
        let per = |slot: Slot| list.iter().filter(|t| t.slot == slot).count();
        assert_eq!((per(Slot::Workday), per(Slot::Night), per(Slot::Any)), (1, 2, 0), "one workday task, two at night");

        // Up to High (180): one extra task on top.
        db.tx(|tx| set(tx, today, "high", today)).unwrap();
        let (todo, done) = day_minutes(&db, today);
        assert_eq!(todo + done, 180);
        assert_eq!(cap(&db), 180);

        // Down to Low again: the finished task stays, the rest shrinks to what is left of 60.
        db.tx(|tx| set(tx, today, "low", today)).unwrap();
        let (todo, done) = day_minutes(&db, today);
        assert_eq!(done, done_low);
        assert_eq!(todo + done, 60);
        assert_eq!(cap(&db), 60);

        // Finish enough to cover Low: what is left is set aside, and comes back on a bigger day.
        for t in db.read(|c| tasks::for_date(c, today)).unwrap().into_iter().filter(|t| t.status == TaskStatus::Todo) {
            let input = CompleteTaskInput { task_id: t.id, evidence: "done".into(), manual_minutes: t.estimated_minutes, topic_outcome: None, dsa_position: None, start_next: None };
            db.tx(|tx| tasks::complete(tx, "dev", &input, today, chrono::Utc::now()).map(|_| ())).unwrap();
        }
        db.tx(|tx| set(tx, today, "normal", today)).unwrap();
        let (todo, done) = day_minutes(&db, today);
        assert_eq!(todo + done, 150, "a bigger day after finishing Low adds work back");
        db.tx(|tx| set(tx, today, "low", today)).unwrap();
        let (todo, _) = day_minutes(&db, today);
        assert_eq!(todo, 0, "Low is already covered, nothing left to do");
    }
}
