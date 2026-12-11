//! Progress view: plan hours left against days left to the target date, plus XP, levels and
//! daily quests (owner request 2026-12-07). Everything is derived from recorded study time and
//! completed work, so nothing here can be ticked off by hand.

use std::collections::HashMap;

use chrono::NaiveDate;
use rusqlite::{params, Connection};

use crate::db::{kv_get, kv_set, KvTable};
use crate::error::{invalid, AppResult};
use crate::models::*;
use crate::services::{plan_steps, prefs, sessions};
use crate::util::{add_days, date_str, human_minutes, parse_date};

const TARGET_KEY: &str = "targetDate";
pub const DEFAULT_TARGET: &str = "2027-01-31";

pub const XP_TASK: i32 = 50;
pub const XP_STEP: i32 = 150;
pub const XP_MIN_DAY: i32 = 20;

pub fn target_date(conn: &Connection) -> AppResult<NaiveDate> {
    let raw = kv_get(conn, KvTable::Preferences, TARGET_KEY)?.and_then(|s| serde_json::from_str::<String>(&s).ok());
    Ok(raw.as_deref().and_then(parse_date).unwrap_or_else(|| parse_date(DEFAULT_TARGET).unwrap()))
}

pub fn set_target_date(conn: &Connection, date: &str, today: NaiveDate) -> AppResult<()> {
    let Some(d) = parse_date(date) else { return invalid("Pick a valid date.") };
    if d < today {
        return invalid("The target date has to be today or later.");
    }
    kv_set(conn, KvTable::Preferences, TARGET_KEY, &serde_json::to_string(&date_str(d))?)
}

/// XP needed to go from `level` to the next one: 300, 450, 600, ... A full SDE-1 plan (~120 h)
/// reaches "Interview ready" (level 15) at roughly three quarters of the way.
fn level_size(level: i32) -> i32 {
    300 + 150 * (level - 1)
}

fn level_title(level: i32) -> &'static str {
    match level {
        ..=2 => "Beginner",
        3..=4 => "Learner",
        5..=7 => "Builder",
        8..=10 => "Problem solver",
        11..=14 => "Engineer",
        _ => "Interview ready",
    }
}

pub fn level_for(xp: i32) -> LevelInfo {
    let mut level = 1;
    let mut left = xp.max(0);
    while left >= level_size(level) {
        left -= level_size(level);
        level += 1;
    }
    LevelInfo { xp, level, title: level_title(level).into(), into_level: left, level_size: level_size(level) }
}

/// Extra minutes on a card that finished its plan step: (step finished, next open step of the track, minutes).
/// Studying past a card's planned time moves the plan forward instead of shortening the next card (owner
/// request 2026-12-09: "if I put extra time I finish my plan faster").
pub fn forward_credit(conn: &Connection) -> AppResult<Vec<(String, String, i32)>> {
    let mut st = conn.prepare(
        "SELECT ps.id, ps.track, ps.ord,
                COALESCE((SELECT SUM(s.accumulated_seconds) FROM study_sessions s
                          WHERE s.task_id = t.id AND s.deleted_at IS NULL AND s.state IN ('completed','stopped')), 0) / 60
                  + t.manual_minutes - t.estimated_minutes
         FROM tasks t JOIN plan_steps ps ON ps.id = t.plan_step_id
         WHERE t.deleted_at IS NULL AND t.status = 'done' AND ps.status = 'done'",
    )?;
    let rows: Vec<(String, String, i32, i32)> =
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    let mut out = Vec::new();
    for (from, track, ord, over) in rows.into_iter().filter(|r| r.3 > 0) {
        let next: Option<String> = conn
            .query_row(
                "SELECT id FROM plan_steps WHERE track = ?1 AND ord > ?2 AND status != 'done' ORDER BY ord LIMIT 1",
                params![track, ord],
                |r| r.get(0),
            )
            .ok();
        if let Some(to) = next {
            out.push((from, to, over));
        }
    }
    Ok(out)
}

/// Minutes actually logged against each plan step (focus sessions plus manual minutes of finished tasks).
/// Used for pace (time taken against the estimate).
pub fn spent_by_step(conn: &Connection) -> AppResult<HashMap<String, i32>> {
    let mut out: HashMap<String, i32> = HashMap::new();
    let mut st = conn.prepare(
        "SELECT t.plan_step_id, SUM(s.accumulated_seconds) FROM study_sessions s JOIN tasks t ON t.id = s.task_id
         WHERE s.deleted_at IS NULL AND s.state IN ('completed','stopped') AND t.plan_step_id IS NOT NULL
         GROUP BY t.plan_step_id",
    )?;
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
        let (id, secs) = row?;
        *out.entry(id).or_default() += ((secs + 30) / 60) as i32;
    }
    let mut st = conn.prepare(
        "SELECT plan_step_id, SUM(manual_minutes) FROM tasks
         WHERE deleted_at IS NULL AND status = 'done' AND plan_step_id IS NOT NULL GROUP BY plan_step_id",
    )?;
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i32>(1)?)))? {
        let (id, m) = row?;
        *out.entry(id).or_default() += m;
    }
    Ok(out)
}

/// How far each plan step has got: logged minutes, with a finishing card's extra time moved to the track's
/// next step (`forward_credit`). Used for progress, time left and the finish date; pace uses `spent_by_step`.
pub fn progress_by_step(conn: &Connection) -> AppResult<HashMap<String, i32>> {
    let mut out = spent_by_step(conn)?;
    for (from, to, m) in forward_credit(conn)? {
        *out.entry(from).or_default() -= m;
        *out.entry(to).or_default() += m;
    }
    Ok(out)
}

/// Minutes studied past each session's planned length (completed or stopped sessions), for one day or all time.
pub fn overtime_minutes(conn: &Connection, day: Option<NaiveDate>) -> AppResult<i32> {
    let day = day.map(date_str);
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(MAX(0, accumulated_seconds / 60 - planned_minutes)), 0) FROM study_sessions
         WHERE deleted_at IS NULL AND state IN ('completed','stopped') AND (?1 IS NULL OR session_date = ?1)",
        params![day],
        |r| r.get(0),
    )?)
}

fn count(conn: &Connection, sql: &str, p: impl rusqlite::Params) -> AppResult<i32> {
    Ok(conn.query_row(sql, p, |r| r.get(0))?)
}

pub fn compute(conn: &Connection, today: NaiveDate) -> AppResult<ProgressView> {
    let target = target_date(conn)?;
    let days_left = ((target - today).num_days() + 1).max(0) as i32;
    let minimum = prefs::capacity(conn)?.minimum;

    // Plan hours.
    let steps = plan_steps::steps(conn, None)?;
    let spent = progress_by_step(conn)?;
    let mut tracks: Vec<TrackProgress> = Vec::new();
    let mut unestimated = 0;
    for s in &steps {
        let i = match tracks.iter().position(|t| t.track == s.track) {
            Some(i) => i,
            None => {
                tracks.push(TrackProgress {
                    track: s.track.clone(),
                    label: plan_steps::label(&s.track).into(),
                    steps_total: 0,
                    steps_done: 0,
                    total_minutes: 0,
                    remaining_minutes: 0,
                });
                tracks.len() - 1
            }
        };
        let t = &mut tracks[i];
        t.steps_total += 1;
        let Some(m) = s.minutes else {
            if s.status != StepStatus::Done {
                unestimated += 1;
            }
            t.steps_done += (s.status == StepStatus::Done) as i32;
            continue;
        };
        t.total_minutes += m;
        if s.status == StepStatus::Done {
            t.steps_done += 1;
        } else {
            t.remaining_minutes += (m - spent.get(&s.id).copied().unwrap_or(0)).max(0);
        }
    }
    // Plan order (Java, DSA, LLD, ...) rather than the alphabetical order steps come back in.
    tracks.sort_by_key(|t| plan_steps::TRACKS.iter().position(|x| *x == t.track).unwrap_or(usize::MAX));
    let plan_minutes: i32 = tracks.iter().map(|t| t.total_minutes).sum();
    let remaining: i32 = tracks.iter().map(|t| t.remaining_minutes).sum();

    // Pace.
    let by_day = sessions::minutes_by_date(conn, parse_date("2000-01-01").unwrap(), today)?;
    let on = |d: NaiveDate| by_day.get(&date_str(d)).copied().unwrap_or(0);
    let today_minutes = on(today);
    // Pace counts study only: job-application time keeps the day honest but doesn't move the plan.
    let study = sessions::study_minutes_by_date(conn, add_days(today, -7), today)?;
    let on_study = |d: NaiveDate| study.get(&date_str(d)).copied().unwrap_or(0);
    let today_study = on_study(today);
    let avg_last7 = ((1..=7).map(|i| on_study(add_days(today, -i))).sum::<i32>() as f64 / 7.0).round() as i32;
    let required = if remaining == 0 {
        0
    } else if days_left == 0 {
        remaining
    } else {
        (remaining + days_left - 1) / days_left
    };
    let projected_finish = (remaining > 0 && avg_last7 > 0).then(|| {
        let days = (remaining + avg_last7 - 1) / avg_last7;
        date_str(add_days(today, days as i64 - 1))
    });
    let status = if steps.is_empty() {
        "no_plan"
    } else if remaining == 0 && unestimated == 0 {
        "finished"
    } else if days_left == 0 {
        "behind"
    } else if avg_last7 == 0 {
        "not_started"
    } else if avg_last7 as f64 >= required as f64 * 1.1 {
        "ahead"
    } else if avg_last7 as f64 >= required as f64 * 0.9 {
        "on_track"
    } else {
        "behind"
    };

    // XP: one per studied minute, plus finished tasks, finished plan steps and minimum days.
    let studied_total: i32 = by_day.values().sum();
    let min_days = by_day.values().filter(|m| **m >= minimum && minimum > 0).count() as i32;
    let tasks_done = count(conn, "SELECT COUNT(*) FROM tasks WHERE deleted_at IS NULL AND status = 'done'", [])?;
    let steps_done = steps.iter().filter(|s| s.status == StepStatus::Done).count() as i32;
    // Going past a session's planned time earns double: one bonus XP per extra minute (owner request
    // 2026-12-08: choosing "Keep going" should be rewarded). Abandoned time never counts.
    let overtime = overtime_minutes(conn, None)?;
    let xp = studied_total + overtime + XP_TASK * tasks_done + XP_STEP * steps_done + XP_MIN_DAY * min_days;

    // Today's quests.
    let tasks_today = count(
        conn,
        "SELECT COUNT(*) FROM tasks WHERE deleted_at IS NULL AND status = 'done' AND plan_date = ?1",
        params![date_str(today)],
    )?;
    let steps_today = steps.iter().filter(|s| s.done_on.as_deref() == Some(date_str(today).as_str())).count();
    let mut quests = vec![Quest {
        key: "minimum".into(),
        title: "Show up".into(),
        detail: format!("Study your minimum of {} today.", human_minutes(minimum)),
        xp: XP_MIN_DAY,
        done: minimum > 0 && today_minutes >= minimum,
    }];
    if required > 0 && days_left > 0 {
        // Never ask for more than today holds (audit 2026-12-07): a 5-hour quest on a 150-minute day only discourages.
        let day_cap = crate::services::planner::get_plan(conn, today)?
            .map(|p| p.capacity_minutes)
            .unwrap_or(prefs::capacity(conn)?.normal)
            .max(minimum);
        // Job-application time is part of the day but not study, so the quest never asks for it.
        let apps: i32 = conn.query_row(
            "SELECT COALESCE(SUM(estimated_minutes), 0) FROM tasks
             WHERE plan_date = ?1 AND deleted_at IS NULL AND status != 'skipped' AND category = 'other' AND title = ?2",
            params![date_str(today), crate::services::planner::JOB_APPLICATIONS_TITLE],
            |r| r.get(0),
        )?;
        let pace_today = required.min((day_cap - apps).max(minimum));
        let detail = if required > day_cap {
            format!(
                "Your Steady day ({}) is today's whole win. To reach {} sooner, add a Bonus round on fresh days or move the date in Progress.",
                human_minutes(pace_today),
                target.format("%-d %b")
            )
        } else {
            format!("Study {} today to stay on course for {}.", human_minutes(required), target.format("%-d %b"))
        };
        quests.push(Quest { key: "pace".into(), title: "Keep the pace".into(), detail, xp: pace_today, done: today_study >= pace_today });
    }
    quests.push(Quest {
        key: "task".into(),
        title: "Finish something".into(),
        detail: "Complete one task with evidence.".into(),
        xp: XP_TASK,
        done: tasks_today > 0,
    });
    if !steps.is_empty() && remaining > 0 {
        quests.push(Quest {
            key: "step".into(),
            title: "Bonus: close a plan step".into(),
            detail: "Mark a step of your plan done.".into(),
            xp: XP_STEP,
            done: steps_today > 0,
        });
    }

    Ok(ProgressView {
        today: date_str(today),
        target_date: date_str(target),
        days_left,
        plan_minutes,
        remaining_minutes: remaining,
        unestimated_steps: unestimated,
        required_per_day: required,
        avg_last7,
        today_minutes,
        overtime_today: overtime_minutes(conn, Some(today))?,
        minimum_minutes: minimum,
        projected_finish,
        status: status.into(),
        studied_minutes_total: studied_total,
        tracks,
        level: level_for(xp),
        quests,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    #[test]
    fn levels_grow_by_150_xp_each() {
        assert_eq!(level_for(0).level, 1);
        assert_eq!(level_for(299).level, 1);
        let l = level_for(300);
        assert_eq!((l.level, l.into_level, l.level_size), (2, 0, 450));
        assert_eq!(level_for(300 + 450 + 600).level, 4);
        assert_eq!(level_for(300 + 450 + 600).title, "Learner");
    }

    #[test]
    fn counts_hours_left_against_days_left() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2027-01-22").unwrap();
        let empty = db.read(|c| compute(c, today)).unwrap();
        assert_eq!(empty.status, "no_plan");
        assert_eq!(empty.target_date, DEFAULT_TARGET);
        assert_eq!(empty.days_left, 10, "22 to 31 January, both included");

        let csv = "track,step,title,total_minutes,status\njava,1,A,60,done\njava,2,B,120,doing\nlld,1,C,,\nlld,2,D,300,\n";
        db.tx(|tx| plan_steps::import(tx, csv, today).map(|_| ())).unwrap();
        let p = db.read(|c| compute(c, today)).unwrap();
        assert_eq!(p.plan_minutes, 480);
        assert_eq!(p.remaining_minutes, 420);
        assert_eq!(p.unestimated_steps, 1);
        assert_eq!(p.required_per_day, 42);
        assert_eq!(p.status, "not_started");
        assert!(p.projected_finish.is_none());
        let java = p.tracks.iter().find(|t| t.track == "java").unwrap();
        assert_eq!((java.steps_done, java.steps_total, java.remaining_minutes), (1, 2, 120));
        assert!(p.level.xp >= XP_STEP, "a finished step earns XP");
        assert!(p.quests.iter().any(|q| q.key == "pace" && q.xp == 42 && !q.done));
    }

    #[test]
    fn the_pace_quest_never_asks_for_more_than_the_day_holds() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2027-01-28").unwrap();
        db.tx(|tx| plan_steps::import(tx, "track,step,title,total_minutes\njava,1,Big topic,1200\n", today).map(|_| ())).unwrap();
        let p = db.read(|c| compute(c, today)).unwrap();
        assert!(p.required_per_day > 120, "4 days for 20 h");
        let pace = p.quests.iter().find(|q| q.key == "pace").unwrap();
        assert_eq!(pace.xp, 90, "capped at the day's study time (2 h less 30 min of job applications)");
        assert!(pace.detail.contains("Steady day (1 h 30 min) is today's whole win"), "{}", pace.detail);
    }

    #[test]
    fn minutes_past_the_planned_time_earn_double() {
        let db = Db::open_in_memory().unwrap();
        let day = parse_date("2026-12-08").unwrap();
        db.tx(|tx| crate::services::planner::ensure_today(tx, day).map(|_| ())).unwrap();
        let t = db.read(|c| crate::services::tasks::for_date(c, day)).unwrap().into_iter().next().unwrap();
        let xp0 = db.read(|c| compute(c, day)).unwrap().level.xp;
        let t0 = chrono::Utc::now();
        db.tx(|tx| sessions::start(tx, "dev", &t.id, day, t0).map(|_| ())).unwrap();
        let extra = 12;
        let end = t0 + chrono::Duration::minutes((t.estimated_minutes + extra) as i64);
        db.tx(|tx| sessions::finish(tx, "dev", SessionState::Stopped, end).map(|_| ())).unwrap();
        assert_eq!(db.read(|c| overtime_minutes(c, Some(day))).unwrap(), extra);
        let xp1 = db.read(|c| compute(c, day)).unwrap().level.xp;
        assert_eq!(xp1 - xp0, t.estimated_minutes + 2 * extra + XP_MIN_DAY, "planned minutes once, extra minutes twice, plus the minimum day");
    }

    #[test]
    fn target_date_is_editable_but_not_in_the_past() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-07").unwrap();
        assert!(db.tx(|tx| set_target_date(tx, "2026-12-01", today)).is_err());
        db.tx(|tx| set_target_date(tx, "2027-02-28", today)).unwrap();
        let p = db.read(|c| compute(c, today)).unwrap();
        assert_eq!(p.target_date, "2027-02-28");
        assert_eq!(p.days_left, 84);
    }
}
