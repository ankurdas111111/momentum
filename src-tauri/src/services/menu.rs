//! Today as a study menu (decision 0001, 2026-12-12): one card per lane with its current plan step. The owner picks
//! when sitting down; one card is "Suggested" (least studied in the last 7 days) for tired evenings.

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::error::{invalid, AppResult};
use crate::models::{MenuCard, Slot};
use crate::services::{plan_steps, planner, sessions};
use crate::util::{add_days, date_str};

/// Lanes in display order. Java, LLD and Spring share one lane in plan order (Spring builds on both); interview prep
/// joins once that lane is done, so the menu stays at three or four cards.
const LANES: &[&[&str]] = &[&["dsa"], &["java", "lld", "spring"], &["backend"], &["interview"]];
/// A study card started from the menu: one focused hour, or less when the step has less left.
const SESSION_MINUTES: i32 = 60;

/// Minutes studied per track in [from, to], from focus time and typed minutes on plan-step tasks.
fn minutes_by_track(conn: &Connection, from: NaiveDate, to: NaiveDate) -> AppResult<std::collections::HashMap<String, (i32, String)>> {
    let mut st = conn.prepare(
        "SELECT p.track,
                SUM(COALESCE((SELECT SUM(s.accumulated_seconds) FROM study_sessions s
                              WHERE s.task_id = t.id AND s.deleted_at IS NULL AND s.state != 'abandoned'), 0) / 60
                    + t.manual_minutes),
                MAX(t.plan_date)
         FROM tasks t JOIN plan_steps p ON p.id = t.plan_step_id
         WHERE t.deleted_at IS NULL AND t.plan_date BETWEEN ?1 AND ?2
         GROUP BY p.track",
    )?;
    let rows = st.query_map(params![date_str(from), date_str(to)], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, i32>(1)?, r.get::<_, String>(2)?))))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Day a track was last studied (a done task or recorded minutes on one of its steps), any time before `day`.
fn last_studied(conn: &Connection, track: &str, day: NaiveDate) -> AppResult<Option<NaiveDate>> {
    let d: Option<String> = conn
        .query_row(
            "SELECT MAX(t.plan_date) FROM tasks t JOIN plan_steps p ON p.id = t.plan_step_id
             WHERE p.track = ?1 AND t.deleted_at IS NULL AND t.plan_date <= ?2
               AND (t.status = 'done' OR t.manual_minutes > 0
                    OR EXISTS (SELECT 1 FROM study_sessions s WHERE s.task_id = t.id AND s.deleted_at IS NULL
                               AND s.state != 'abandoned' AND s.accumulated_seconds >= 60))",
            params![track, date_str(day)],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(d.and_then(|s| crate::util::parse_date(&s)))
}

pub fn cards(conn: &Connection, day: NaiveDate) -> AppResult<Vec<MenuCard>> {
    let week = minutes_by_track(conn, add_days(day, -6), day)?;
    let mut out = Vec::new();
    for lane in LANES {
        // Interview prep waits for the Java / LLD / Spring lane, like the plan intends.
        if lane[0] == "interview" && out.iter().any(|c: &MenuCard| ["java", "lld", "spring"].contains(&c.track.as_str())) {
            continue;
        }
        let Some((track, step)) = lane.iter().find_map(|t| plan_steps::current(conn, t).ok().flatten().map(|(s, _, _)| (*t, s))) else { continue };
        let minutes_7d = lane.iter().map(|t| week.get(*t).map(|w| w.0).unwrap_or(0)).sum();
        let last = lane.iter().filter_map(|t| last_studied(conn, t, day).ok().flatten()).max();
        let open_task_id: Option<String> = conn
            .query_row(
                "SELECT id FROM tasks WHERE plan_date = ?1 AND plan_step_id = ?2 AND status = 'todo' AND deleted_at IS NULL
                 ORDER BY ord LIMIT 1",
                params![date_str(day), step.id],
                |r| r.get(0),
            )
            .optional()?;
        out.push(MenuCard {
            track: track.to_string(),
            label: plan_steps::label(track).to_string(),
            category: plan_steps::category(track),
            step_id: step.id.clone(),
            step_title: step.title.clone(),
            notes: step.notes.clone(),
            minutes_7d,
            days_since: last.map(|d| (day - d).num_days() as i32),
            suggested: false,
            open_task_id,
        });
    }
    // The least-studied lane this week; ties go to the one untouched longest, then to display order.
    if let Some(i) = (0..out.len()).min_by_key(|&i| (out[i].minutes_7d, -out[i].days_since.unwrap_or(i32::MAX / 2))) {
        out[i].suggested = true;
    }
    Ok(out)
}

/// Starts a focus session on a track's current step: today's open card for it, else a new one-hour card.
pub fn start(tx: &Transaction, device_id: &str, track: &str, day: NaiveDate, now: DateTime<Utc>) -> AppResult<String> {
    let Some((step, _, _)) = plan_steps::current(tx, track)? else {
        return invalid("That part of your plan is finished.");
    };
    let open: Option<String> = tx
        .query_row(
            "SELECT id FROM tasks WHERE plan_date = ?1 AND plan_step_id = ?2 AND status = 'todo' AND deleted_at IS NULL ORDER BY ord LIMIT 1",
            params![date_str(day), step.id],
            |r| r.get(0),
        )
        .optional()?;
    let id = match open {
        Some(id) => id,
        None => {
            let spent = crate::services::progress::progress_by_step(tx)?.get(&step.id).copied().unwrap_or(0);
            let left = step.minutes.map(|m| (m - spent).max(25)).unwrap_or(SESSION_MINUTES);
            planner::ensure_today(tx, day)?;
            planner::add_next_step(tx, day, track, Slot::Any, left.min(SESSION_MINUTES))?
                .ok_or_else(|| crate::error::AppError::Validation("That part of your plan is finished.".into()))?
        }
    };
    sessions::start(tx, device_id, &id, day, now)?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{kv_set, Db, KvTable};
    use crate::models::TaskStatus;
    use crate::services::tasks;
    use crate::util::parse_date;

    const CSV: &str = "track,title,minutes,notes\ndsa,Arrays,120,Re-solve two sum. Then more.\ndsa,Graphs,120,\njava,Interfaces,90,PaymentMethod with UPI.\nlld,Parking lot,120,\nbackend,Schema design,120,Keys and constraints.\ninterview,Mock round,60,\n";

    fn menu_db(day: NaiveDate) -> Db {
        let db = Db::open_in_memory().unwrap();
        db.tx(|tx| kv_set(tx, KvTable::Preferences, "planStyle", "\"menu\"")).unwrap();
        db.tx(|tx| plan_steps::import(tx, CSV, day).map(|_| ())).unwrap();
        db
    }

    #[test]
    fn a_menu_day_hands_out_only_job_applications_and_offers_one_card_per_lane() {
        let day = parse_date("2026-12-14").unwrap(); // a Monday
        let db = menu_db(day);
        db.tx(|tx| planner::ensure_today(tx, day).map(|_| ())).unwrap();
        let list = db.read(|c| tasks::for_date(c, day)).unwrap();
        assert_eq!(list.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), vec![planner::JOB_APPLICATIONS_TITLE], "nothing is pre-assigned");
        assert_eq!(db.read(|c| planner::get_plan(c, day)).unwrap().unwrap().capacity_minutes, 120, "the day keeps its time goal");

        let menu = db.read(|c| cards(c, day)).unwrap();
        assert_eq!(menu.iter().map(|c| c.track.as_str()).collect::<Vec<_>>(), vec!["dsa", "java", "backend"], "interview waits for Java / LLD");
        assert_eq!(menu.iter().filter(|c| c.suggested).count(), 1);
        assert_eq!(menu[1].step_title, "Interfaces");
    }

    #[test]
    fn starting_a_card_times_its_step_and_the_suggestion_moves_to_what_was_skipped() {
        let day = parse_date("2026-12-14").unwrap();
        let db = menu_db(day);
        db.tx(|tx| planner::ensure_today(tx, day).map(|_| ())).unwrap();
        let id = db.tx(|tx| start(tx, "dev", "backend", day, Utc::now())).unwrap();
        let t = db.read(|c| tasks::get(c, &id)).unwrap();
        assert_eq!((t.slot, t.estimated_minutes, t.status), (Slot::Any, 60, TaskStatus::Todo));
        assert!(t.title.contains("Schema design"));
        // Starting it again (after a stop) continues the same card.
        db.tx(|tx| sessions::finish(tx, "dev", crate::models::SessionState::Stopped, Utc::now()).map(|_| ())).unwrap();
        assert_eq!(db.read(|c| cards(c, day)).unwrap().iter().find(|c| c.track == "backend").unwrap().open_task_id.as_deref(), Some(id.as_str()));
        assert_eq!(db.tx(|tx| start(tx, "dev", "backend", day, Utc::now())).unwrap(), id);

        // A day later, with 45 min of backend logged, backend is no longer the suggestion.
        db.tx(|tx| sessions::finish(tx, "dev", crate::models::SessionState::Stopped, Utc::now()).map(|_| ())).unwrap();
        db.tx(|tx| tx.execute("UPDATE tasks SET manual_minutes = 45 WHERE id = ?1", [&id]).map(|_| ()).map_err(Into::into)).unwrap();
        let next = crate::util::add_days(day, 1);
        let menu = db.read(|c| cards(c, next)).unwrap();
        let backend = menu.iter().find(|c| c.track == "backend").unwrap();
        assert_eq!((backend.minutes_7d, backend.days_since, backend.suggested), (45, Some(1), false));
        assert!(db.tx(|tx| start(tx, "dev", "capstone", day, Utc::now())).is_err());
    }

    #[test]
    fn bonus_on_a_menu_day_raises_the_goal_without_choosing_for_me() {
        let day = parse_date("2026-12-14").unwrap();
        let db = menu_db(day);
        db.tx(|tx| planner::ensure_today(tx, day).map(|_| ())).unwrap();
        let before = db.read(|c| tasks::for_date(c, day)).unwrap().len();
        db.tx(|tx| crate::services::day_level::set(tx, day, "high", day)).unwrap();
        assert!(db.read(|c| crate::services::day_level::is_high(c, day)).unwrap());
        assert_eq!(db.read(|c| tasks::for_date(c, day)).unwrap().len(), before, "no extra card");
        assert_eq!(db.read(|c| planner::get_plan(c, day)).unwrap().unwrap().capacity_minutes, 180);
        db.tx(|tx| crate::services::day_level::add_extra(tx, day, 30).map(|_| ())).unwrap();
        assert_eq!(db.read(|c| planner::get_plan(c, day)).unwrap().unwrap().capacity_minutes, 210);
        db.tx(|tx| crate::services::day_level::set(tx, day, "normal", day)).unwrap();
        assert!(!db.read(|c| crate::services::day_level::is_high(c, day)).unwrap());
        assert_eq!(db.read(|c| planner::get_plan(c, day)).unwrap().unwrap().capacity_minutes, 120);
    }
}
