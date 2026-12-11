//! Light / Steady / Bonus days (owner requests 2026-12-07, renamed 2026-12-11; internal keys stay low / normal /
//! high). Light, Steady and Minimum are the stored day modes (reduced, full, minimum). Bonus is a Steady day plus
//! one optional 60-min round on the track not studied tonight, remembered locally so it can be taken back if
//! it is still untouched.

use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, OptionalExtension, Transaction};

use crate::db::{kv_get, kv_set, KvTable};
use crate::error::{invalid, AppResult};
use crate::models::*;
use crate::fields;
use crate::services::{plan_steps, planner, prefs, review, tasks};
use crate::store;
use crate::util::date_str;

pub const HIGH_EXTRA_MINUTES: i32 = 60;

fn key(day: NaiveDate) -> String {
    format!("highDay:{}", date_str(day))
}

fn rest_key(day: NaiveDate) -> String {
    format!("restDay:{}", date_str(day))
}

/// A rest day (sick or worn out, owner request 2026-12-11): no tasks, and the streak neither breaks nor grows.
/// The weekly day off is one by default; choosing a level that day ("0") makes it a study day.
pub fn is_rest(conn: &Connection, day: NaiveDate) -> AppResult<bool> {
    Ok(match kv_get(conn, KvTable::Meta, &rest_key(day))?.as_deref() {
        Some("1") => true,
        Some("0") => false,
        _ => prefs::off_weekday(conn)? == Some(day.weekday()),
    })
}

/// Resting because it is the weekly day off (nothing was chosen for the day).
pub fn is_day_off(conn: &Connection, day: NaiveDate) -> AppResult<bool> {
    let chosen = kv_get(conn, KvTable::Meta, &rest_key(day))?.is_some_and(|v| v == "1" || v == "0");
    Ok(!chosen && prefs::off_weekday(conn)? == Some(day.weekday()))
}

/// Rest flags for `n` days from `from` (chosen rest days and untouched weekly days off), for streaks.
pub fn rest_flags(conn: &Connection, from: NaiveDate, n: i64) -> AppResult<Vec<bool>> {
    let mut st = conn.prepare("SELECT substr(key, 9), value FROM meta WHERE key LIKE 'restDay:%' AND value IN ('0', '1')")?;
    let marks: std::collections::HashMap<String, String> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let off = prefs::off_weekday(conn)?;
    Ok((0..n)
        .map(|i| {
            let day = crate::util::add_days(from, i);
            match marks.get(&date_str(day)).map(String::as_str) {
                Some("1") => true,
                Some("0") => false,
                _ => off == Some(day.weekday()),
            }
        })
        .collect())
}

/// The extra task of a High day, if it still exists.
fn extra_task(conn: &Connection, day: NaiveDate) -> AppResult<Option<Task>> {
    let Some(raw) = kv_get(conn, KvTable::Meta, &key(day))?.filter(|s| !s.is_empty()) else { return Ok(None) };
    let id = raw.trim_start_matches('+');
    Ok(tasks::get(conn, id).ok().filter(|t| t.status != TaskStatus::Skipped))
}

/// A menu-mode Bonus day has no extra card, only a bigger goal: its marker is "*".
const GOAL_ONLY: &str = "*";

pub fn is_high(conn: &Connection, day: NaiveDate) -> AppResult<bool> {
    Ok(kv_get(conn, KvTable::Meta, &key(day))?.as_deref() == Some(GOAL_ONLY) || extra_task(conn, day)?.is_some())
}

/// Removes the High-day extra task unless work was already done on it.
fn drop_extra(tx: &Transaction, day: NaiveDate) -> AppResult<()> {
    let extended = kv_get(tx, KvTable::Meta, &key(day))?.is_some_and(|v| v.starts_with('+'));
    if let Some(t) = extra_task(tx, day)? {
        if extended {
            // Bonus only lengthened an existing Any time task: take back just its minutes.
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
        "rest" | "minimum" => StudyMode::Minimum,
        "low" => StudyMode::Reduced,
        "normal" | "high" => StudyMode::Full,
        _ => return invalid("Choose Rest, Light, Steady or Bonus."),
    };
    // Set before the day is re-planned: the planner gives a rest day no blocks.
    kv_set(tx, KvTable::Meta, &rest_key(day), if level == "rest" { "1" } else { "0" })?;
    if level == "rest" {
        drop_extra(tx, day)?;
        review::plan_day(tx, day, mode, today)?;
        store::update(tx, "daily_plans", &planner::plan_id(day), fields! {"capacity_minutes" => 0})?;
        return Ok(());
    }
    review::plan_day(tx, day, mode, today)?;
    if level != "high" {
        return drop_extra(tx, day);
    }
    // A High day is Normal plus the extra task, and its total says so.
    let high = prefs::capacity(tx)?.normal + HIGH_EXTRA_MINUTES;
    store::update(tx, "daily_plans", &planner::plan_id(day), fields! {"capacity_minutes" => high})?;
    if is_high(tx, day)? {
        return Ok(());
    }
    if prefs::is_menu(tx)? {
        // Menu days (decision 0001): the Bonus round raises the goal; the owner picks what to study.
        return kv_set(tx, KvTable::Meta, &key(day), GOAL_ONLY);
    }
    let (id, extended) = add_extra_detail(tx, day, HIGH_EXTRA_MINUTES)?;
    kv_set(tx, KvTable::Meta, &key(day), &if extended { format!("+{id}") } else { id })
}


/// One extra task for a day: the next plan step of the track not studied tonight (DSA after a Java night,
/// Java / the main track after a DSA night), or a revision task when no plan steps are left. Used by the
/// Bonus round and by "Add 30 min" after a won day.
pub fn add_extra(tx: &Transaction, day: NaiveDate, minutes: i32) -> AppResult<String> {
    if prefs::is_menu(tx)? {
        // Menu days: "Add 30 min" raises today's goal instead of adding a pre-chosen card.
        let plan = planner::get_plan(tx, day)?.ok_or_else(|| crate::error::AppError::NotFound("today's plan".into()))?;
        store::update(tx, "daily_plans", &plan.id, fields! {"capacity_minutes" => plan.capacity_minutes + minutes})?;
        return Ok(plan.id);
    }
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
    // Switching track gives a tired brain something different (owner feedback 2026-12-11).
    let dsa_tonight: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM tasks t JOIN plan_steps s ON s.id = t.plan_step_id
                        WHERE t.plan_date = ?1 AND t.deleted_at IS NULL AND t.status != 'skipped' AND s.track = 'dsa')",
        [date_str(day)],
        |r| r.get(0),
    )?;
    let dsa_left = plan_steps::current(tx, "dsa")?.is_some();
    let track = match plan_steps::focus_track(tx)? {
        Some(_) if dsa_left && !dsa_tonight => Some("dsa".to_string()),
        Some(t) => Some(t),
        None if dsa_left => Some("dsa".to_string()),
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

    #[test]
    fn a_rest_day_has_no_tasks_and_coming_back_restores_the_plan() {
        let db = Db::open_in_memory().unwrap();
        let day = parse_date("2026-12-10").unwrap();
        db.tx(|tx| planner::ensure_today(tx, day).map(|_| ())).unwrap();
        let open = |db: &Db| db.read(|c| tasks::for_date(c, day)).unwrap().into_iter().filter(|t| t.status == TaskStatus::Todo).count();
        let before = open(&db);
        assert!(before > 0);

        db.tx(|tx| set(tx, day, "rest", day)).unwrap();
        assert!(db.read(|c| is_rest(c, day)).unwrap());
        assert_eq!(open(&db), 0, "a rest day asks for nothing");
        assert_eq!(db.read(|c| planner::get_plan(c, day)).unwrap().unwrap().capacity_minutes, 0);
        assert_eq!(db.read(|c| rest_flags(c, day, 1)).unwrap(), vec![true]);

        db.tx(|tx| set(tx, day, "low", day)).unwrap();
        assert!(!db.read(|c| is_rest(c, day)).unwrap());
        assert!(open(&db) > 0, "a Light day brings the night blocks back");
    }

    #[test]
    fn the_weekly_day_off_opens_empty_and_can_still_be_a_study_day() {
        // Owner 2026-12-11: "mostly Sunday I take a day off". Sunday is the default day off.
        let db = Db::open_in_memory().unwrap();
        let sun = parse_date("2026-12-13").unwrap();
        db.tx(|tx| planner::ensure_today(tx, sun).map(|_| ())).unwrap();
        assert!(db.read(|c| is_day_off(c, sun)).unwrap());
        assert!(db.read(|c| tasks::for_date(c, sun)).unwrap().is_empty(), "nothing is due on the day off");
        assert_eq!(db.read(|c| planner::get_plan(c, sun)).unwrap().unwrap().capacity_minutes, 0);
        assert_eq!(db.read(|c| rest_flags(c, parse_date("2026-12-12").unwrap(), 2)).unwrap(), vec![false, true]);

        // Studying anyway: Steady brings the blocks back and the day is no longer a day off.
        db.tx(|tx| set(tx, sun, "normal", sun)).unwrap();
        assert!(!db.read(|c| is_rest(c, sun)).unwrap() && !db.read(|c| is_day_off(c, sun)).unwrap());
        assert!(!db.read(|c| tasks::for_date(c, sun)).unwrap().is_empty());
    }

    #[test]
    fn the_bonus_round_is_an_hour_on_the_track_not_studied_tonight() {
        // Owner feedback 2026-12-11: after a Java night the bonus is DSA, after a DSA night it is Java.
        let csv = "track,title,minutes\ndsa,Arrays,120\ndsa,Graphs,120\njava,Interfaces,120\njava,Generics,120\n";
        for (date, night, bonus) in [("2026-12-10", "java", "dsa"), ("2026-12-09", "dsa", "java")] {
            let db = Db::open_in_memory().unwrap();
            let day = parse_date(date).unwrap();
            db.tx(|tx| plan_steps::import(tx, csv, day).map(|_| ())).unwrap();
            db.tx(|tx| planner::ensure_today(tx, day).map(|_| ())).unwrap();
            let track_of = |c: &Connection, t: &Task| -> String {
                c.query_row("SELECT track FROM plan_steps WHERE id = ?1", [t.plan_step_id.as_deref().unwrap_or("")], |r| r.get(0)).unwrap_or_default()
            };
            let tonight = db.read(|c| Ok(tasks::for_date(c, day)?.iter().filter(|t| t.slot == Slot::Night).map(|t| track_of(c, t)).collect::<Vec<_>>())).unwrap();
            assert!(tonight.iter().any(|t| t == night), "{date}: {tonight:?}");
            db.tx(|tx| set(tx, day, "high", day)).unwrap();
            let extra = db.read(|c| extra_task(c, day)).unwrap().unwrap();
            assert_eq!(extra.estimated_minutes, HIGH_EXTRA_MINUTES);
            assert_eq!(db.read(|c| Ok(track_of(c, &extra))).unwrap(), bonus, "{date}");
        }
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

        // Up to Normal (120): finished work counts, the rest (including a top-up) fills the day.
        db.tx(|tx| set(tx, today, "normal", today)).unwrap();
        let (todo, done) = day_minutes(&db, today);
        assert_eq!(done, done_low);
        assert_eq!(todo + done, 120);
        let list = db.read(|c| tasks::for_date(c, today)).unwrap();
        assert!(list.iter().all(|t| !t.title.ends_with("(more time)")), "no split slices");
        let per = |slot: Slot| list.iter().filter(|t| t.slot == slot).count();
        assert_eq!((per(Slot::Workday), per(Slot::Night), per(Slot::Any)), (1, 2, 0), "one workday task, two at night");

        // Up to Bonus (180 = Steady 2 h + 60): one extra task on top.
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
        assert_eq!(todo + done, 120, "a bigger day after finishing Low adds work back");
        db.tx(|tx| set(tx, today, "low", today)).unwrap();
        let (todo, _) = day_minutes(&db, today);
        assert_eq!(todo, 0, "Low is already covered, nothing left to do");
    }
}
