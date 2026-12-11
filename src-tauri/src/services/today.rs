use chrono::{DateTime, Datelike, Local, Timelike, Utc};
use rusqlite::{Connection, OptionalExtension, Transaction};

use crate::error::AppResult;
use crate::models::*;
use crate::services::{achievements, dsa, learning, plan_steps, planner, progress, prefs, roadmap, sessions, streaks, tasks};
use crate::util::{add_days, date_str, parse_hhmm, week_start};

/// Workday until 90 minutes before the night block starts.
pub fn current_slot(conn: &Connection, now: DateTime<Local>) -> AppResult<Slot> {
    let r = prefs::reminders(conn)?;
    let night = parse_hhmm(&r.night_start).unwrap_or(21 * 60);
    let minute = now.hour() * 60 + now.minute();
    // Past midnight but before the day ends, the night is still going.
    Ok(if minute + 90 >= night || (minute as i64) < crate::util::day_end_minutes() { Slot::Night } else { Slot::Workday })
}

/// The task to do next: the one being timed, else the first open task of the current slot
/// (by priority, then order), else any open task.
pub fn next_task(list: &[Task], active: Option<&ActiveSession>, slot: Slot) -> Option<String> {
    if let Some(id) = active.and_then(|a| a.task_id.clone()) {
        if list.iter().any(|t| t.id == id) {
            return Some(id);
        }
    }
    let open: Vec<&Task> = list.iter().filter(|t| t.status == TaskStatus::Todo).collect();
    let best = |pred: &dyn Fn(&Task) -> bool| {
        open.iter().filter(|t| pred(t)).min_by_key(|t| (t.priority, t.ord)).map(|t| t.id.clone())
    };
    best(&|t| t.slot == slot).or_else(|| best(&|t| t.slot == Slot::Any)).or_else(|| best(&|_| true))
}

pub fn week(conn: &Connection, today: chrono::NaiveDate, minimum: i32) -> AppResult<Vec<DayStat>> {
    let start = week_start(today);
    days(conn, start, add_days(start, 6), today, minimum)
}

pub fn days(
    conn: &Connection,
    from: chrono::NaiveDate,
    to: chrono::NaiveDate,
    today: chrono::NaiveDate,
    minimum: i32,
) -> AppResult<Vec<DayStat>> {
    let minutes = sessions::minutes_by_date(conn, from, to)?;
    let mut out = Vec::new();
    let mut d = from;
    while d <= to {
        let plan = planner::get_plan(conn, d)?;
        let m = minutes.get(&date_str(d)).copied().unwrap_or(0);
        out.push(DayStat {
            date: date_str(d),
            minutes: m,
            capacity_minutes: plan.as_ref().map(|p| p.capacity_minutes),
            mode: plan.as_ref().map(|p| p.mode),
            met_minimum: m >= minimum,
            is_today: d == today,
            is_future: d > today,
        });
        d = add_days(d, 1);
    }
    Ok(out)
}

pub fn view(tx: &Transaction, device_id: &str, now: DateTime<Local>) -> AppResult<TodayView> {
    let today = crate::util::study_date(now);
    let plan = planner::ensure_today(tx, today)?;
    let list = tasks::for_date(tx, today)?;
    let active = sessions::active_view(tx, device_id, now.with_timezone(&Utc))?;
    let cap = prefs::capacity(tx)?;
    let slot = current_slot(tx, now)?;
    let mut completed = sessions::minutes_by_date(tx, today, today)?.get(&date_str(today)).copied().unwrap_or(0);
    if let Some(a) = &active {
        completed += a.elapsed_seconds / 60;
    }
    let milestone = roadmap::current(tx, today)?;
    let carryover = tasks::carryover(tx, today)?.len() as i32;
    let last_active = achievements::last_active_before(tx, today)?;
    let returning = completed == 0 && last_active.is_some_and(|d| (today - d).num_days() >= 3);
    let (dsa_due, items_due) = (dsa::due_count(tx, today)?, learning::due_count(tx, today)?);
    let step_progress = step_progress(tx, &list)?;
    Ok(TodayView {
        streak: streaks::info(tx, today)?,
        date: date_str(today),
        mode: plan.mode,
        capacity_minutes: plan.capacity_minutes,
        minimum_minutes: cap.minimum,
        planned_minutes: list.iter().filter(|t| t.status != TaskStatus::Skipped).map(|t| t.estimated_minutes).sum(),
        completed_minutes: completed,
        next_task_id: next_task(&list, active.as_ref(), slot),
        tasks: list,
        active_session: active,
        phase_title: milestone.as_ref().map(|m| m.phase_title.clone()),
        milestone,
        week: week(tx, today, cap.minimum)?,
        recent_achievement: achievements::recent(tx, add_days(today, -14))?,
        carryover_count: carryover,
        revisions_due: dsa_due + items_due,
        dsa_due,
        items_due,
        current_slot: slot,
        returning_after_break: returning,
        high_day: crate::services::day_level::is_high(tx, today)?,
        rest_day: crate::services::day_level::is_rest(tx, today)?,
        day_off: crate::services::day_level::is_day_off(tx, today)?,
        plan_style: prefs::plan_style(tx)?,
        menu: if prefs::is_menu(tx)? { crate::services::menu::cards(tx, today)? } else { Vec::new() },
        step_progress,
    })
}

/// For each open plan-step task: the step's estimate, the time already on it, and what comes after it.
fn step_progress(conn: &Connection, list: &[Task]) -> AppResult<Vec<StepProgress>> {
    let open: Vec<&Task> = list.iter().filter(|t| t.status == TaskStatus::Todo && t.plan_step_id.is_some()).collect();
    if open.is_empty() {
        return Ok(Vec::new());
    }
    let spent = progress::progress_by_step(conn)?;
    let mut credit: std::collections::HashMap<String, i32> = std::collections::HashMap::new();
    for (_, to, m) in progress::forward_credit(conn)? {
        *credit.entry(to).or_default() += m;
    }
    let mut out = Vec::new();
    for t in open {
        let Some(step) = plan_steps::get(conn, t.plan_step_id.as_deref().unwrap_or_default())? else { continue };
        let track = plan_steps::steps(conn, Some(&step.track))?;
        let next_title = track.iter().skip_while(|s| s.id != step.id).nth(1).map(|s| s.title.clone());
        let earlier_sessions: i32 = conn.query_row(
            "SELECT COUNT(*) FROM tasks WHERE plan_step_id = ?1 AND status = 'done' AND deleted_at IS NULL AND id != ?2",
            rusqlite::params![step.id, t.id],
            |r| r.get(0),
        )?;
        let last: Option<(String, String)> = conn
            .query_row(
                "SELECT evidence, plan_date FROM tasks
                 WHERE plan_step_id = ?1 AND status = 'done' AND deleted_at IS NULL AND id != ?2 AND TRIM(evidence) != ''
                 ORDER BY COALESCE(completed_at, plan_date) DESC LIMIT 1",
                rusqlite::params![step.id, t.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        out.push(StepProgress {
            task_id: t.id.clone(),
            step_minutes: step.minutes,
            logged_minutes: spent.get(&step.id).copied().unwrap_or(0),
            credit_minutes: credit.get(&step.id).copied().unwrap_or(0),
            next_title,
            earlier_sessions,
            last_evidence: last.as_ref().map(|l| l.0.clone()),
            last_on: last.map(|l| l.1),
        });
    }
    Ok(out)
}

pub fn weekday_name(d: chrono::NaiveDate) -> &'static str {
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][d.weekday().num_days_from_monday() as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use chrono::TimeZone;

    #[test]
    fn today_view_answers_what_next() {
        let db = Db::open_in_memory().unwrap();
        let evening = Local.with_ymd_and_hms(2026, 12, 7, 21, 15, 0).unwrap();
        let v = db.tx(|tx| view(tx, "dev", evening)).unwrap();
        assert_eq!(v.capacity_minutes, 120);
        assert_eq!(v.current_slot, Slot::Night);
        let next = v.tasks.iter().find(|t| Some(&t.id) == v.next_task_id.as_ref()).unwrap();
        assert_eq!(next.slot, Slot::Night);
        assert_eq!(v.week.len(), 7);
        assert!(v.milestone.is_some());
        let morning = Local.with_ymd_and_hms(2026, 12, 7, 10, 0, 0).unwrap();
        let v = db.tx(|tx| view(tx, "dev", morning)).unwrap();
        let next = v.tasks.iter().find(|t| Some(&t.id) == v.next_task_id.as_ref()).unwrap();
        assert_eq!(next.slot, Slot::Workday);
    }
}
