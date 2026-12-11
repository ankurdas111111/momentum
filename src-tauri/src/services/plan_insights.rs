//! Plan-driven analytics (owner request 2026-12-07): for each track of the user's own plan, how far
//! along it is, where the time went, pace against the plan's estimates and follow-through on planned
//! tasks. Each track is judged strong / steady / weak by the rules below, and the reasons are returned
//! as sentences so the UI never shows a verdict without its evidence.

use std::collections::{BTreeMap, HashMap};

use chrono::NaiveDate;
use rusqlite::{params, Connection};

use crate::error::AppResult;
use crate::models::*;
use crate::services::{plan_steps, progress};
use crate::util::{date_str, human_minutes, parse_date};

/// Finished steps slower than this multiple of their estimate are a concern; faster than FAST a strength.
const SLOW: f64 = 1.3;
const FAST: f64 = 0.9;
/// Finished steps needed before pace against the estimate counts.
const MIN_MEASURED: i32 = 2;
/// Planned minutes in the range needed before follow-through counts.
const MIN_PLANNED: i32 = 90;
/// Days without study, while the track is on the plan, before it counts as neglected.
const NEGLECT_DAYS: i32 = 4;

/// Task category -> plan track. Review and extra-time tasks are not a track.
fn track_of(category: &str) -> Option<&str> {
    plan_steps::TRACKS.iter().copied().find(|t| *t == category)
}

#[derive(Default)]
struct Acc {
    studied_all: i32,
    studied_range: i32,
    planned_range: i32,
    planned: i32,
    done: i32,
    skipped: i32,
    last: Option<String>,
}

pub fn compute(conn: &Connection, today: NaiveDate, from: NaiveDate) -> AppResult<(Vec<TrackInsight>, Vec<TrackDayMinutes>)> {
    let steps = plan_steps::steps(conn, None)?;
    if steps.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let (from_s, today_s) = (date_str(from), date_str(today));
    let mut acc: HashMap<String, Acc> = HashMap::new();
    let mut by_day: BTreeMap<(String, String), i32> = BTreeMap::new();
    let mut add_minutes = |acc: &mut HashMap<String, Acc>, track: &str, date: String, m: i32| {
        let a = acc.entry(track.to_string()).or_default();
        a.studied_all += m;
        if m > 0 && a.last.as_deref().is_none_or(|l| date.as_str() > l) {
            a.last = Some(date.clone());
        }
        if date >= from_s && date <= today_s {
            a.studied_range += m;
            *by_day.entry((date, track.to_string())).or_default() += m;
        }
    };

    // Focus-timer minutes, by the task's track and the session's day.
    let mut st = conn.prepare(
        "SELECT t.category, s.session_date, SUM(s.accumulated_seconds) FROM study_sessions s JOIN tasks t ON t.id = s.task_id
         WHERE s.deleted_at IS NULL AND s.state IN ('completed','stopped') GROUP BY t.category, s.session_date",
    )?;
    let rows: Vec<(String, String, i64)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    for (cat, date, secs) in rows {
        if let Some(t) = track_of(&cat) {
            add_minutes(&mut acc, t, date, ((secs + 30) / 60) as i32);
        }
    }
    // Minutes entered by hand when finishing a task count on the task's day (same rule as the day totals).
    let mut st = conn.prepare(
        "SELECT category, plan_date, SUM(manual_minutes) FROM tasks
         WHERE deleted_at IS NULL AND status = 'done' AND plan_date IS NOT NULL GROUP BY category, plan_date",
    )?;
    let rows: Vec<(String, String, i32)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    for (cat, date, m) in rows {
        if let Some(t) = track_of(&cat) {
            add_minutes(&mut acc, t, date, m);
        }
    }

    // Follow-through: tasks planned in the range. Today's open tasks are not late yet.
    let mut st = conn.prepare(
        "SELECT id, category, status, estimated_minutes, plan_date FROM tasks
         WHERE deleted_at IS NULL AND plan_date BETWEEN ?1 AND ?2",
    )?;
    let rows: Vec<(String, String, String, i32, String)> = st
        .query_map(params![from_s, today_s], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<Result<_, _>>()?;
    // Tasks the planner set aside when a day got smaller are not the user's skips (review 2026-12-08).
    let mut auto_skipped = std::collections::HashSet::new();
    let mut st = conn.prepare("SELECT value FROM meta WHERE key LIKE 'autoSkipped:%'")?;
    for v in st.query_map([], |r| r.get::<_, String>(0))? {
        if let Ok(ids) = serde_json::from_str::<Vec<String>>(&v?) {
            auto_skipped.extend(ids);
        }
    }
    for (id, cat, status, est, date) in rows {
        if auto_skipped.contains(&id) {
            continue;
        }
        let Some(t) = track_of(&cat) else { continue };
        if status == "todo" && date == today_s {
            continue;
        }
        let a = acc.entry(t.to_string()).or_default();
        a.planned += 1;
        a.planned_range += est;
        match status.as_str() {
            "done" => a.done += 1,
            "skipped" => a.skipped += 1,
            _ => {}
        }
    }

    let spent = progress::spent_by_step(conn)?;
    let progressed = progress::progress_by_step(conn)?;
    let range_days = (today - from).num_days() as i32 + 1;
    let mut out = Vec::new();
    for track in plan_steps::TRACKS {
        let mine: Vec<&PlanStep> = steps.iter().filter(|s| s.track == *track).collect();
        if mine.is_empty() {
            continue;
        }
        let a = acc.remove(*track).unwrap_or_default();
        out.push(judge(conn, track, &mine, &a, &spent, &progressed, today, &from_s, range_days)?);
    }
    let track_days = by_day.into_iter().map(|((date, track), minutes)| TrackDayMinutes { date, track, minutes }).collect();
    Ok((out, track_days))
}

#[allow(clippy::too_many_arguments)]
fn judge(
    conn: &Connection,
    track: &str,
    steps: &[&PlanStep],
    a: &Acc,
    spent: &HashMap<String, i32>,
    progressed: &HashMap<String, i32>,
    today: NaiveDate,
    from_s: &str,
    range_days: i32,
) -> AppResult<TrackInsight> {
    let label = plan_steps::label(track).to_string();
    let done: Vec<&&PlanStep> = steps.iter().filter(|s| s.status == StepStatus::Done).collect();
    let steps_done_in_range = done.iter().filter(|s| s.done_on.as_deref().is_some_and(|d| d >= from_s)).count() as i32;
    let plan_minutes: i32 = steps.iter().filter_map(|s| s.minutes).sum();
    let done_plan_minutes: i32 = done.iter().filter_map(|s| s.minutes).sum();

    // Pace against the estimate: only finished steps that have both an estimate and recorded time.
    let (mut est_sum, mut spent_sum, mut measured) = (0, 0, 0);
    for s in &done {
        if let (Some(e), Some(m)) = (s.minutes, spent.get(&s.id).copied().filter(|m| *m > 0)) {
            est_sum += e;
            spent_sum += m;
            measured += 1;
        }
    }
    let ratio = (measured > 0 && est_sum > 0).then(|| spent_sum as f64 / est_sum as f64);

    let current = plan_steps::current(conn, track)?.map(|(s, _, _)| s);
    // The current step's progress includes extra time carried over from the step before it.
    let current_spent = current.as_ref().and_then(|s| progressed.get(&s.id).copied()).unwrap_or(0);
    let current_estimate = current.as_ref().and_then(|s| s.minutes);
    let days_since = a.last.as_deref().and_then(parse_date).map(|d| (today - d).num_days() as i32);
    let finished = done.len() == steps.len();

    let mut strengths = Vec::new();
    let mut concerns = Vec::new();
    let window = format!("the last {range_days} days");
    if let Some(r) = ratio.filter(|_| measured >= MIN_MEASURED) {
        if r >= SLOW {
            concerns.push(format!(
                "Finished steps took {r:.1}× their estimate ({} against {} planned).",
                human_minutes(spent_sum),
                human_minutes(est_sum)
            ));
        } else if r <= FAST {
            strengths.push(format!("Finishing steps faster than estimated ({r:.1}× the planned time)."));
        }
    }
    if let (Some(c), Some(e)) = (&current, current_estimate) {
        if current_spent >= (e * 3 / 2).max(60) {
            concerns.push(format!(
                "\"{}\" has taken {} so far against {} estimated.",
                c.title,
                human_minutes(current_spent),
                human_minutes(e)
            ));
        }
    }
    if a.planned_range >= MIN_PLANNED {
        let share = a.studied_range as f64 / a.planned_range as f64;
        let what = format!("Studied {} of {} planned in {window}", human_minutes(a.studied_range), human_minutes(a.planned_range));
        if share < 0.5 {
            concerns.push(format!("{what}."));
        } else if share >= 0.85 {
            strengths.push(format!("{what}."));
        }
    }
    if a.skipped >= 2 {
        concerns.push(format!("{} of {} planned tasks were skipped.", a.skipped, a.planned));
    }
    if !finished && a.planned >= 2 {
        match days_since {
            Some(d) if d >= NEGLECT_DAYS => concerns.push(format!("Not studied for {d} days although it's on your plan.")),
            None => concerns.push(format!("On your plan {} times but not studied yet.", a.planned)),
            _ => {}
        }
    }
    if steps_done_in_range >= 2 {
        strengths.push(format!("Finished {steps_done_in_range} steps in {window}."));
    }

    let started = a.studied_all > 0 || !done.is_empty() || a.planned > 0;
    let verdict = if finished {
        "finished"
    } else if !started {
        "not_started"
    } else if !concerns.is_empty() {
        "weak"
    } else if !strengths.is_empty() {
        "strong"
    } else if a.planned_range < MIN_PLANNED && measured < MIN_MEASURED {
        "early"
    } else {
        "steady"
    };
    let cur = current.as_ref().map(|c| format!("\"{}\"", c.title)).unwrap_or_default();
    let stuck = concerns.iter().any(|c| c.contains("so far against"));
    let slow = ratio.is_some_and(|r| r >= SLOW) && measured >= MIN_MEASURED;
    let next = match verdict {
        "finished" => "All steps done. Revisit it with interview questions closer to the target date.".to_string(),
        "not_started" => "Starts once your plan reaches it. Nothing to do yet.".to_string(),
        "weak" if stuck => format!("Split {cur} into a smaller piece for the next session, or tick it in My plan if it's good enough."),
        "weak" if slow => format!("{label} needs more time than planned: raise the estimates in your CSV or give it a longer block."),
        "weak" => format!("Put {label} first next session: {cur} is waiting."),
        "strong" => format!("Keep the rhythm. Next up: {cur}."),
        _ => format!("Next up: {cur}."),
    };

    Ok(TrackInsight {
        track: track.to_string(),
        label,
        steps_total: steps.len() as i32,
        steps_done: done.len() as i32,
        steps_done_in_range,
        plan_minutes,
        done_plan_minutes,
        studied_minutes: a.studied_all,
        studied_in_range: a.studied_range,
        planned_in_range: a.planned_range,
        tasks_planned: a.planned,
        tasks_done: a.done,
        tasks_skipped: a.skipped,
        estimate_ratio: ratio,
        measured_steps: measured,
        measured_estimate: est_sum,
        measured_spent: spent_sum,
        current_step: current.map(|c| c.title),
        current_spent,
        current_estimate,
        last_studied: a.last.clone(),
        days_since,
        verdict: verdict.into(),
        strengths,
        concerns,
        next,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::services::{planner, tasks};

    const CSV: &str = "track,step,title,total_minutes\n\
        dsa,1,Arrays,60\ndsa,2,Hashing,60\ndsa,3,Two pointers,60\n\
        java,1,Collections,60\njava,2,Streams,60\n";

    #[test]
    fn no_plan_means_no_track_insights() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-07").unwrap();
        let (tracks, days) = db.read(|c| compute(c, today, crate::util::add_days(today, -27))).unwrap();
        assert!(tracks.is_empty() && days.is_empty());
    }

    #[test]
    fn fast_finished_steps_are_strong_and_a_skipped_track_is_weak() {
        let db = Db::open_in_memory().unwrap();
        crate::services::planner::use_classic_blocks(&db);
        // Sat and Sun below: no weekly day off, so Sunday is a study day.
        db.tx(|tx| crate::db::kv_set(tx, crate::db::KvTable::Preferences, "offDay", "\"\"")).unwrap();
        let today = parse_date("2026-12-07").unwrap();
        let (d1, d2) = (crate::util::add_days(today, -2), crate::util::add_days(today, -1));
        db.tx(|tx| plan_steps::import(tx, CSV, d1).map(|_| ())).unwrap();
        db.tx(|tx| planner::ensure_today(tx, d1).map(|_| ())).unwrap();
        // Two DSA steps finished on day 1 in 40 minutes each (estimate 60).
        // One DSA session a day: the first step adds the next one to today.
        for outcome in [TopicOutcome::MoveOnAddNext, TopicOutcome::MoveOn] {
            let t = db.read(|c| tasks::for_date(c, d1)).unwrap().into_iter()
                .find(|t| t.category == TaskCategory::Dsa && t.status == TaskStatus::Todo).unwrap();
            let input = CompleteTaskInput { task_id: t.id, evidence: "Solved the set".into(), manual_minutes: 40, topic_outcome: Some(outcome), dsa_position: None, start_next: None };
            db.tx(|tx| tasks::complete(tx, "dev", &input, d1, chrono::Utc::now()).map(|_| ())).unwrap();
        }
        db.tx(|tx| planner::ensure_today(tx, d2).map(|_| ())).unwrap();

        let (tracks, days) = db.read(|c| compute(c, today, crate::util::add_days(today, -27))).unwrap();
        let dsa = tracks.iter().find(|t| t.track == "dsa").unwrap();
        assert_eq!((dsa.steps_done, dsa.measured_steps, dsa.studied_in_range), (2, 2, 80));
        assert!((dsa.estimate_ratio.unwrap() - 0.67).abs() < 0.01);
        assert_eq!(dsa.verdict, "strong", "{:?}", dsa);
        assert!(dsa.strengths.iter().any(|s| s.contains("faster than estimated")));
        assert_eq!(dsa.current_step.as_deref(), Some("Two pointers"));

        let java = tracks.iter().find(|t| t.track == "java").unwrap();
        assert_eq!(java.verdict, "weak", "{:?}", java);
        assert!(java.concerns.iter().any(|c| c.contains("not studied yet")), "{:?}", java.concerns);
        assert_eq!(days.iter().map(|d| d.minutes).sum::<i32>(), 80);
        assert!(days.iter().all(|d| d.track == "dsa"));
    }
}
