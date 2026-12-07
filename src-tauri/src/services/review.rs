//! Weekly review: what was planned vs done, where time went, what moved, and a short suggestion
//! list derived from the data. Missed work is reported plainly, never as a debt to repay.

use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::error::{invalid, AppResult};
use crate::fields;
use crate::models::*;
use crate::services::{dsa, learning, planner, prefs, roadmap, today as today_svc};
use crate::store;
use crate::util::{add_days, date_str, stable_id, week_start};

pub fn compute(conn: &Connection, any_day: NaiveDate, today: NaiveDate) -> AppResult<WeekReview> {
    let start = week_start(any_day);
    let end = add_days(start, 6);
    let (s, e) = (date_str(start), date_str(end));
    let minimum = prefs::capacity(conn)?.minimum;
    let days = today_svc::days(conn, start, end, today, minimum)?;
    let (sessions_completed, tasks_done, tasks_missed): (i32, i32, i32) = conn.query_row(
        "SELECT
           (SELECT COUNT(*) FROM study_sessions WHERE deleted_at IS NULL AND state = 'completed' AND session_date BETWEEN ?1 AND ?2),
           (SELECT COUNT(*) FROM tasks WHERE deleted_at IS NULL AND status = 'done' AND plan_date BETWEEN ?1 AND ?2),
           (SELECT COUNT(*) FROM tasks WHERE deleted_at IS NULL AND status = 'todo' AND plan_date BETWEEN ?1 AND ?2 AND plan_date < ?3)",
        params![s, e, date_str(today)],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let mut st = conn.prepare(
        "SELECT category, SUM(m) FROM (
           SELECT t.category, (s.accumulated_seconds + 30) / 60 AS m FROM study_sessions s JOIN tasks t ON t.id = s.task_id
            WHERE s.deleted_at IS NULL AND s.state IN ('completed','stopped') AND s.session_date BETWEEN ?1 AND ?2
           UNION ALL
           SELECT category, manual_minutes FROM tasks
            WHERE deleted_at IS NULL AND status = 'done' AND plan_date BETWEEN ?1 AND ?2)
         GROUP BY category HAVING SUM(m) > 0 ORDER BY SUM(m) DESC",
    )?;
    let topics: Vec<TopicMinutes> = st
        .query_map(params![s, e], |r| Ok(TopicMinutes { category: r.get(0)?, minutes: r.get(1)? }))?
        .collect::<Result<_, _>>()?;
    let revisions_done: i32 = conn.query_row(
        "SELECT (SELECT COUNT(*) FROM dsa_attempts a WHERE a.deleted_at IS NULL AND a.attempted_on BETWEEN ?1 AND ?2
                   AND EXISTS (SELECT 1 FROM dsa_attempts b WHERE b.problem_id = a.problem_id AND b.deleted_at IS NULL
                               AND b.attempted_on < a.attempted_on))
              + (SELECT COUNT(*) FROM learning_items WHERE deleted_at IS NULL AND last_reviewed_on BETWEEN ?1 AND ?2)",
        params![s, e],
        |r| r.get(0),
    )?;
    let (progress_steps, independent_steps): (i32, i32) = conn.query_row(
        "SELECT COALESCE(SUM(to_level > from_level), 0), COALESCE(SUM(to_level > from_level AND to_level >= 4), 0)
         FROM progress_events WHERE deleted_at IS NULL AND occurred_on BETWEEN ?1 AND ?2",
        params![s, e],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let revisions_due = dsa::due_count(conn, today)? + learning::due_count(conn, today)?;
    let ov = dsa::overview(conn, &DsaFilter::default(), today)?;
    let mut weak: Vec<&PatternStat> = ov.patterns.iter().filter(|p| p.weak).collect();
    weak.sort_by(|a, b| a.avg_mastery.partial_cmp(&b.avg_mastery).unwrap_or(std::cmp::Ordering::Equal));
    let weakest: Vec<String> = weak.iter().take(3).map(|p| p.pattern.clone()).collect();
    let (all_ms, _, _) = roadmap::progress_all(conn, today)?;
    let upcoming: Vec<MilestoneProgress> = all_ms
        .into_iter()
        .filter(|m| matches!(m.status, MilestoneStatus::InProgress | MilestoneStatus::Available))
        .take(3)
        .collect();
    let planned: i32 = days.iter().filter_map(|d| d.capacity_minutes).sum();
    let actual: i32 = days.iter().map(|d| d.minutes).sum();
    // The "busy days" hint compares finished days only: today and later aren't missed yet (review 2026-12-08).
    let past_planned: i32 = days.iter().filter(|d| !d.is_future && !d.is_today).filter_map(|d| d.capacity_minutes).sum();
    let past_actual: i32 = days.iter().filter(|d| !d.is_future && !d.is_today).map(|d| d.minutes).sum();

    let mut suggestions = Vec::new();
    if revisions_due > 5 {
        suggestions.push(format!("Clear the {revisions_due} due revisions before adding new problems."));
    }
    if let Some(p) = weakest.first() {
        suggestions.push(format!("Give two DSA blocks to {p}: it has the lowest mastery among patterns you have tried."));
    }
    if let Some(m) = upcoming.first() {
        suggestions.push(format!(
            "Move \"{}\" forward: {} of {} items are at the target level.",
            m.title, m.items_met, m.items_total
        ));
    }
    if past_planned > 0 && past_actual * 2 < past_planned {
        suggestions.push("Plan Reduced or Minimum mode for your busiest days. A short day still counts.".into());
    }
    if independent_steps == 0 {
        suggestions.push("Take one item to an independent implementation this week and record the evidence.".into());
    }

    let notes: Option<(String, String, String)> = conn
        .query_row(
            "SELECT went_well, was_hard, next_focus FROM weekly_reviews WHERE week_start = ?1 AND deleted_at IS NULL",
            [&s],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let (went_well, was_hard, next_focus) = notes.unwrap_or_default();
    let next_start = add_days(start, 7);
    Ok(WeekReview {
        week_start: s,
        week_end: e,
        planned_minutes: planned,
        actual_minutes: actual,
        sessions_completed,
        tasks_done,
        tasks_missed,
        active_days: days.iter().filter(|d| d.minutes > 0).count() as i32,
        topics,
        weakest,
        revisions_done,
        revisions_due,
        progress_steps,
        independent_steps,
        upcoming_milestones: upcoming,
        suggestions,
        went_well,
        was_hard,
        next_focus,
        next_week: today_svc::days(conn, next_start, add_days(next_start, 6), today, minimum)?,
    })
}

pub fn save_notes(tx: &Transaction, n: &WeekNotes) -> AppResult<()> {
    let start = crate::util::parse_date(&n.week_start).map(week_start);
    let Some(start) = start else { return invalid("Invalid week") };
    let id = stable_id(&format!("week:{}", date_str(start)));
    let f = fields! {"went_well" => n.went_well.trim(), "was_hard" => n.was_hard.trim(), "next_focus" => n.next_focus.trim()};
    if store::exists(tx, "weekly_reviews", &id)? {
        store::update(tx, "weekly_reviews", &id, f)?;
    } else {
        let mut f = f;
        f.insert("week_start".into(), date_str(start).into());
        store::insert(tx, "weekly_reviews", &id, f)?;
    }
    Ok(())
}

/// Plans the mode for a coming day (up to two weeks ahead). Tasks are generated on the day.
pub fn plan_day(tx: &Transaction, day: NaiveDate, mode: StudyMode, today: NaiveDate) -> AppResult<()> {
    if day < today || day > add_days(today, 14) {
        return invalid("You can plan today and the next two weeks.");
    }
    planner::set_mode(tx, day, mode, today)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::util::parse_date;

    #[test]
    fn week_review_and_next_week_planning() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-09").unwrap();
        db.tx(|tx| plan_day(tx, parse_date("2026-12-15").unwrap(), StudyMode::Reduced, today)).unwrap();
        assert!(db.tx(|tx| plan_day(tx, parse_date("2026-12-01").unwrap(), StudyMode::Full, today)).is_err());
        db.tx(|tx| save_notes(tx, &WeekNotes { week_start: "2026-12-09".into(), went_well: "LLD".into(), was_hard: "".into(), next_focus: "DP".into() })).unwrap();
        let w = db.read(|c| compute(c, today, today)).unwrap();
        assert_eq!(w.week_start, "2026-12-07");
        assert_eq!(w.went_well, "LLD");
        let tue = w.next_week.iter().find(|d| d.date == "2026-12-15").unwrap();
        assert_eq!(tue.mode, Some(StudyMode::Reduced));
        assert_eq!(tue.capacity_minutes, Some(60));
        assert!(!w.suggestions.is_empty());
    }
}
