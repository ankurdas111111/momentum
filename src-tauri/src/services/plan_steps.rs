//! The user's own study plan, uploaded as CSV at any time. Each track's steps are worked one
//! after another: a step stays on the plan until the user marks it done, then the next appears.
//! A new upload is the user's current state: it replaces the tracks it mentions and keeps the
//! progress of steps whose titles did not change.

use std::collections::{BTreeMap, HashMap};

use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::error::{invalid, AppError, AppResult};
use crate::models::*;
use crate::util::{date_str, new_id, now_ts};

pub const TRACKS: &[&str] = &["java", "dsa", "lld", "spring", "backend", "capstone", "interview", "other"];
const MAX_ROWS: usize = 2000;

pub const SAMPLE_CSV: &str = include_str!("plan_sample.csv");

pub fn label(track: &str) -> &'static str {
    match track {
        "java" => "Java",
        "dsa" => "DSA",
        "lld" => "LLD",
        "spring" => "Spring Boot",
        "backend" => "Backend",
        "capstone" => "Capstone",
        "interview" => "Interview prep",
        _ => "Study",
    }
}

pub fn category(track: &str) -> TaskCategory {
    TaskCategory::parse(track).unwrap_or(TaskCategory::Other)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub track: String,
    pub step: Option<i32>,
    pub title: String,
    pub minutes: Option<i32>,
    pub notes: String,
    pub status: Option<StepStatus>,
}

fn track_alias(s: &str) -> Option<&'static str> {
    let s = s.trim().to_lowercase();
    let s = match s.as_str() {
        "spring boot" | "springboot" => "spring",
        "system design" | "hld" => "backend",
        "interview prep" | "mock" | "mocks" => "interview",
        "project" => "capstone",
        other => other,
    };
    TRACKS.iter().find(|t| **t == s).copied()
}

/// Reads the CSV. Every problem is reported with its line number, all at once.
pub fn parse(text: &str) -> AppResult<Vec<Row>> {
    let text = text.trim_start_matches('\u{feff}');
    let mut rdr = csv::ReaderBuilder::new().flexible(true).trim(csv::Trim::All).from_reader(text.as_bytes());
    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| AppError::Validation(format!("Could not read the CSV header: {e}")))?
        .iter()
        .map(|h| h.trim().to_lowercase().replace(' ', "_"))
        .collect();
    let col = |names: &[&str]| headers.iter().position(|h| names.contains(&h.as_str()));
    let (Some(c_track), Some(c_title)) = (col(&["track"]), col(&["title", "step_title", "topic"])) else {
        return invalid("The CSV needs a header row with at least 'track' and 'title' columns. Save the sample CSV from Plan setup to see the format.");
    };
    let c_step = col(&["step", "order", "#"]);
    let c_min = col(&["total_minutes", "minutes", "estimate_minutes"]);
    let c_notes = col(&["notes", "note", "link"]);
    let c_status = col(&["status", "state"]);

    let mut rows = Vec::new();
    let mut errors = Vec::new();
    for (i, rec) in rdr.records().enumerate() {
        let line = i + 2;
        let rec = match rec {
            Ok(r) => r,
            Err(e) => {
                errors.push(format!("Line {line}: {e}"));
                continue;
            }
        };
        let get = |c: Option<usize>| c.and_then(|c| rec.get(c)).unwrap_or("").trim().to_string();
        if rec.iter().all(|f| f.trim().is_empty()) {
            continue;
        }
        let raw_track = get(Some(c_track));
        let Some(track) = track_alias(&raw_track) else {
            errors.push(format!("Line {line}: track '{raw_track}' must be one of {}.", TRACKS.join(", ")));
            continue;
        };
        let title: String = get(Some(c_title)).chars().take(200).collect();
        if title.is_empty() {
            errors.push(format!("Line {line}: the title is empty."));
            continue;
        }
        let num = |s: String, what: &str, lo: i32, hi: i32| -> Result<Option<i32>, String> {
            if s.is_empty() {
                return Ok(None);
            }
            match s.parse::<i32>() {
                Ok(n) if (lo..=hi).contains(&n) => Ok(Some(n)),
                _ => Err(format!("Line {line}: {what} '{s}' must be a whole number from {lo} to {hi}.")),
            }
        };
        let step = num(get(c_step), "step", 1, 100_000);
        let minutes = num(get(c_min), "total_minutes", 5, 10_000);
        let status = match get(c_status).to_lowercase().as_str() {
            "" => Ok(None),
            "todo" | "to do" | "not started" | "pending" => Ok(Some(StepStatus::Todo)),
            "doing" | "in progress" | "started" | "current" => Ok(Some(StepStatus::Doing)),
            "done" | "complete" | "completed" | "finished" => Ok(Some(StepStatus::Done)),
            other => Err(format!("Line {line}: status '{other}' must be todo, doing or done (or empty).")),
        };
        match (step, minutes, status) {
            (Ok(step), Ok(minutes), Ok(status)) => rows.push(Row {
                track: track.to_string(),
                step,
                title,
                minutes,
                notes: get(c_notes).chars().take(1000).collect(),
                status,
            }),
            (a, b, c) => errors.extend([a.err(), b.err(), c.err()].into_iter().flatten()),
        }
        if rows.len() > MAX_ROWS {
            return invalid(format!("The plan has more than {MAX_ROWS} steps. Split it and upload the part you are working on."));
        }
    }
    if !errors.is_empty() {
        let shown: Vec<_> = errors.iter().take(8).cloned().collect();
        let more = if errors.len() > 8 { format!(" (and {} more)", errors.len() - 8) } else { String::new() };
        return invalid(format!("Fix these and upload again: {}{more}", shown.join(" ")));
    }
    if rows.is_empty() {
        return invalid("The CSV has no steps. Add one row per step under the header.");
    }
    Ok(rows)
}

fn map_step(r: &rusqlite::Row) -> rusqlite::Result<PlanStep> {
    let status: String = r.get(6)?;
    Ok(PlanStep {
        id: r.get(0)?,
        track: r.get(1)?,
        ord: r.get(2)?,
        title: r.get(3)?,
        minutes: r.get(4)?,
        notes: r.get(5)?,
        status: StepStatus::parse(&status).unwrap_or(StepStatus::Todo),
        done_on: r.get(7)?,
    })
}

const STEP_COLS: &str = "id, track, ord, title, minutes, notes, status, done_on";

pub fn steps(conn: &Connection, track: Option<&str>) -> AppResult<Vec<PlanStep>> {
    let sql = format!("SELECT {STEP_COLS} FROM plan_steps WHERE (?1 IS NULL OR track = ?1) ORDER BY track, ord");
    let mut st = conn.prepare(&sql)?;
    let rows = st.query_map([track], map_step)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Option<PlanStep>> {
    Ok(conn
        .query_row(&format!("SELECT {STEP_COLS} FROM plan_steps WHERE id = ?1"), [id], map_step)
        .optional()?)
}

pub fn has_track(conn: &Connection, track: &str) -> AppResult<bool> {
    Ok(conn.query_row("SELECT EXISTS(SELECT 1 FROM plan_steps WHERE track = ?1)", [track], |r| r.get(0))?)
}

/// The step to work on: the one in progress, else the first not done.
pub fn current(conn: &Connection, track: &str) -> AppResult<Option<(PlanStep, i32, i32)>> {
    let list = steps(conn, Some(track))?;
    let total = list.len() as i32;
    let pos = list
        .iter()
        .position(|s| s.status == StepStatus::Doing)
        .or_else(|| list.iter().position(|s| s.status == StepStatus::Todo));
    Ok(pos.map(|i| (list[i].clone(), i as i32 + 1, total)))
}

/// Track for the night "focus" block: first track (in roadmap order) with work left.
pub fn focus_track(conn: &Connection) -> AppResult<Option<String>> {
    for t in ["java", "lld", "spring", "backend", "capstone", "interview", "other"] {
        if current(conn, t)?.is_some() {
            return Ok(Some(t.to_string()));
        }
    }
    Ok(None)
}

pub fn set_status(tx: &Transaction, id: &str, status: StepStatus, today: NaiveDate) -> AppResult<()> {
    let done_on = (status == StepStatus::Done).then(|| date_str(today));
    tx.execute(
        "UPDATE plan_steps SET status = ?1, done_on = ?2, updated_at = ?3 WHERE id = ?4",
        params![status.as_str(), done_on, now_ts(), id],
    )?;
    Ok(())
}

fn summarize(list: &[PlanStep]) -> Vec<PlanTrackSummary> {
    let mut by: BTreeMap<usize, (String, Vec<&PlanStep>)> = BTreeMap::new();
    for s in list {
        let k = TRACKS.iter().position(|t| *t == s.track).unwrap_or(99);
        by.entry(k).or_insert_with(|| (s.track.clone(), Vec::new())).1.push(s);
    }
    by.into_values()
        .map(|(track, v)| PlanTrackSummary {
            total: v.len() as i32,
            done: v.iter().filter(|s| s.status == StepStatus::Done).count() as i32,
            current: v
                .iter()
                .find(|s| s.status == StepStatus::Doing)
                .or_else(|| v.iter().find(|s| s.status == StepStatus::Todo))
                .map(|s| s.title.clone()),
            track,
        })
        .collect()
}

pub fn view(conn: &Connection) -> AppResult<MyPlanView> {
    let list = steps(conn, None)?;
    Ok(MyPlanView { tracks: summarize(&list), steps: list })
}

/// Rows grouped per track in step order, with the status each would get on import.
fn resolve(conn: &Connection, rows: &[Row], today: NaiveDate) -> AppResult<BTreeMap<String, Vec<PlanStep>>> {
    let mut grouped: BTreeMap<String, Vec<(usize, &Row)>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        grouped.entry(r.track.clone()).or_default().push((i, r));
    }
    let mut out = BTreeMap::new();
    for (track, mut list) in grouped {
        list.sort_by_key(|(i, r)| (r.step.unwrap_or(i32::MAX), *i));
        let existing: HashMap<String, PlanStep> =
            steps(conn, Some(&track))?.into_iter().map(|s| (s.title.trim().to_lowercase(), s)).collect();
        let mut used = std::collections::HashSet::new();
        let resolved = list
            .into_iter()
            .enumerate()
            .map(|(ord, (_, r))| {
                // Same title as an existing step: keep its id and, unless the file says otherwise, its progress.
                let prev = existing.get(&r.title.to_lowercase()).filter(|p| used.insert(p.id.clone()));
                let status = r.status.or(prev.map(|p| p.status)).unwrap_or(StepStatus::Todo);
                PlanStep {
                    id: prev.map(|p| p.id.clone()).unwrap_or_else(new_id),
                    track: track.clone(),
                    ord: ord as i32,
                    title: r.title.clone(),
                    minutes: r.minutes,
                    notes: r.notes.clone(),
                    status,
                    done_on: match status {
                        StepStatus::Done => prev.and_then(|p| p.done_on.clone()).or_else(|| Some(date_str(today))),
                        _ => None,
                    },
                }
            })
            .collect();
        out.insert(track, resolved);
    }
    Ok(out)
}

fn report(conn: &Connection, rows: usize, resolved: &BTreeMap<String, Vec<PlanStep>>) -> AppResult<PlanImport> {
    let all: Vec<PlanStep> = resolved.values().flatten().cloned().collect();
    let mut untouched: Vec<String> = steps(conn, None)?
        .into_iter()
        .map(|s| s.track)
        .filter(|t| !resolved.contains_key(t))
        .collect();
    untouched.dedup();
    Ok(PlanImport { rows: rows as i32, tracks: summarize(&all), untouched_tracks: untouched })
}

pub fn preview(conn: &Connection, text: &str, today: NaiveDate) -> AppResult<PlanImport> {
    let rows = parse(text)?;
    let resolved = resolve(conn, &rows, today)?;
    report(conn, rows.len(), &resolved)
}

/// Replaces the tracks named in the file with its steps, then re-plans today's untouched tasks.
pub fn import(tx: &Transaction, text: &str, today: NaiveDate) -> AppResult<PlanImport> {
    let rows = parse(text)?;
    let resolved = resolve(tx, &rows, today)?;
    let result = report(tx, rows.len(), &resolved)?;
    let now = now_ts();
    for (track, list) in &resolved {
        tx.execute("DELETE FROM plan_steps WHERE track = ?1", [track])?;
        for s in list {
            tx.execute(
                "INSERT INTO plan_steps (id, track, ord, title, minutes, notes, status, done_on, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
                params![s.id, s.track, s.ord, s.title, s.minutes, s.notes, s.status.as_str(), s.done_on, now],
            )?;
        }
    }
    crate::services::planner::replan(tx, today)?;
    Ok(result)
}

/// Ticks or unticks one step from the plan page, then re-plans today's untouched tasks.
pub fn set_step_status(tx: &Transaction, id: &str, status: StepStatus, today: NaiveDate) -> AppResult<()> {
    let exists: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM plan_steps WHERE id = ?1)", [id], |r| r.get(0))?;
    if !exists {
        return invalid("That plan step no longer exists. Reload the plan.");
    }
    set_status(tx, id, status, today)?;
    crate::services::planner::replan(tx, today)
}

/// Starts the plan over: every step back to not done, so Today begins at step 1 of each track.
pub fn reset_progress(tx: &Transaction, today: NaiveDate) -> AppResult<()> {
    tx.execute("UPDATE plan_steps SET status = 'todo', done_on = NULL, updated_at = ?1", [now_ts()])?;
    crate::services::planner::replan(tx, today)
}

pub fn clear_track(tx: &Transaction, track: &str, today: NaiveDate) -> AppResult<()> {
    if !TRACKS.contains(&track) {
        return invalid(format!("Unknown track {track}"));
    }
    tx.execute("DELETE FROM plan_steps WHERE track = ?1", [track])?;
    crate::services::planner::replan(tx, today)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::services::{planner, tasks};
    use crate::util::parse_date;

    const CSV: &str = "track,step,title,total_minutes,notes,status\n\
        java,2,Streams,45,,\n\
        java,1,Generics,60,\"Repository<T, ID>\",done\n\
        Spring Boot,1,Beans and DI,,,\n\
        dsa,1,Striver step 3: arrays,,,doing\n";

    #[test]
    fn ticking_and_starting_over_move_today() {
        let db = Db::open_in_memory().unwrap();
        let day = parse_date("2026-12-07").unwrap();
        db.tx(|tx| import(tx, CSV, day).map(|_| ())).unwrap();
        let java_first = |db: &Db| current_title(db, "java");
        assert_eq!(java_first(&db), "Streams");
        let generics = db.read(|c| steps(c, Some("java"))).unwrap().into_iter().find(|s| s.title == "Generics").unwrap();
        db.tx(|tx| set_step_status(tx, &generics.id, StepStatus::Todo, day)).unwrap();
        assert_eq!(java_first(&db), "Generics", "unticked step comes back first");
        db.tx(|tx| set_step_status(tx, &generics.id, StepStatus::Done, day)).unwrap();
        assert_eq!(java_first(&db), "Streams");
        db.tx(|tx| reset_progress(tx, day)).unwrap();
        assert!(db.read(|c| steps(c, None)).unwrap().iter().all(|s| s.status == StepStatus::Todo && s.done_on.is_none()));
        assert_eq!(current_title(&db, "dsa"), "Striver step 3: arrays");
        assert!(db.tx(|tx| set_step_status(tx, "missing", StepStatus::Done, day)).is_err());
    }

    #[test]
    fn a_new_upload_replaces_started_tasks_of_the_old_plan() {
        let db = Db::open_in_memory().unwrap();
        crate::services::planner::use_classic_blocks(&db);
        let day = parse_date("2026-12-08").unwrap();
        db.tx(|tx| import(tx, CSV, day).map(|_| ())).unwrap();
        db.tx(|tx| planner::ensure_today(tx, day).map(|_| ())).unwrap();
        let java = db.read(|c| tasks::for_date(c, day)).unwrap().into_iter().find(|t| t.category == TaskCategory::Java).unwrap();
        assert!(java.title.contains("Streams"), "{}", java.title);
        // Time logged on it, then a different plan is uploaded.
        db.tx(|tx| crate::services::sessions::start(tx, "dev", &java.id, day, chrono::Utc::now()).map(|_| ())).unwrap();
        db.tx(|tx| crate::services::sessions::finish(tx, "dev", SessionState::Stopped, chrono::Utc::now()).map(|_| ())).unwrap();
        db.tx(|tx| import(tx, "track,step,title,total_minutes\njava,1,Records and sealed types,60\n", day).map(|_| ())).unwrap();
        let after = db.read(|c| tasks::for_date(c, day)).unwrap().into_iter().find(|t| t.id == java.id).unwrap();
        assert!(after.title.contains("Records and sealed types"), "started task follows the new plan: {}", after.title);
        assert!(after.session_minutes >= 0);
    }

    fn current_title(db: &Db, track: &str) -> String {
        db.read(|c| current(c, track)).unwrap().unwrap().0.title
    }

    #[test]
    fn parses_aliases_quotes_and_reports_bad_lines() {
        let rows = parse(CSV).unwrap();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[1].notes, "Repository<T, ID>");
        assert_eq!(rows[2].track, "spring");
        let err = parse("track,title,status\njav,X,\njava,,\njava,Y,maybe\n").unwrap_err().to_string();
        assert!(err.contains("Line 2") && err.contains("Line 3") && err.contains("Line 4"), "{err}");
        assert!(parse("name,topic\n").is_err());
    }

    #[test]
    fn plan_drives_tasks_one_step_after_another_and_reupload_keeps_progress() {
        let db = Db::open_in_memory().unwrap();
        crate::services::planner::use_classic_blocks(&db);
        let day = parse_date("2026-12-07").unwrap();
        db.tx(|tx| planner::ensure_today(tx, day).map(|_| ())).unwrap();
        let r = db.tx(|tx| import(tx, CSV, day)).unwrap();
        let java = r.tracks.iter().find(|t| t.track == "java").unwrap();
        assert_eq!((java.total, java.done, java.current.as_deref()), (2, 1, Some("Streams")));

        let list = db.read(|c| tasks::for_date(c, day)).unwrap();
        let titles: Vec<_> = list.iter().map(|t| t.title.as_str()).collect();
        assert!(titles.contains(&"Java · step 2 of 2: Streams"), "{titles:?}");
        assert!(titles.contains(&"DSA · step 1 of 1: Striver step 3: arrays"), "{titles:?}");

        // Finish the Java step: the flexible night block moves on to the next track with steps left.
        let t = list.iter().find(|t| t.title == "Java · step 2 of 2: Streams").unwrap();
        let input = CompleteTaskInput { task_id: t.id.clone(), evidence: "Wrote collectors".into(), manual_minutes: 20, topic_outcome: Some(TopicOutcome::MoveOn), dsa_position: None, start_next: None };
        db.tx(|tx| tasks::complete(tx, "dev", &input, day, chrono::Utc::now())).unwrap();
        assert!(db.read(|c| current(c, "java")).unwrap().is_none());
        let tomorrow = parse_date("2026-12-08").unwrap();
        db.tx(|tx| planner::ensure_today(tx, tomorrow).map(|_| ())).unwrap();
        let next_day = db.read(|c| tasks::for_date(c, tomorrow)).unwrap();
        let todo: Vec<_> = next_day.iter().map(|t| t.title.as_str()).collect();
        assert!(todo.contains(&"Spring Boot · step 1 of 1: Beans and DI"), "{todo:?}");
        assert!(!todo.iter().any(|t| t.starts_with("Java")), "{todo:?}");

        // Re-upload with a new step appended and no status column: finished steps stay done.
        let next = "track,step,title\njava,1,Generics\njava,2,Streams\njava,3,Concurrency\n";
        let r = db.tx(|tx| import(tx, next, day)).unwrap();
        let java = r.tracks.iter().find(|t| t.track == "java").unwrap();
        assert_eq!((java.total, java.done, java.current.as_deref()), (3, 2, Some("Concurrency")));
        assert!(r.untouched_tracks.is_empty() || !r.untouched_tracks.contains(&"java".to_string()));
        assert!(db.read(|c| has_track(c, "spring")).unwrap(), "tracks not in the file are kept");
    }

    #[test]
    fn finishing_a_step_early_hands_the_rest_of_the_card_to_the_next_step() {
        use crate::services::sessions;
        let db = Db::open_in_memory().unwrap();
        let day = parse_date("2026-12-08").unwrap(); // a Java night
        db.tx(|tx| planner::ensure_today(tx, day).map(|_| ())).unwrap();
        db.tx(|tx| import(tx, "track,title,minutes\njava,Generics,60\njava,Streams,60\njava,Concurrency,60\n", day).map(|_| ()))
            .unwrap();
        let total = |db: &Db| -> i32 {
            db.read(|c| tasks::for_date(c, day)).unwrap().iter().filter(|t| t.status != TaskStatus::Skipped).map(|t| t.estimated_minutes).sum()
        };
        let before = total(&db);
        let list = db.read(|c| tasks::for_date(c, day)).unwrap();
        let card = list.iter().find(|t| t.title.ends_with("Generics")).unwrap().clone();
        assert!(card.estimated_minutes >= 30, "{}", card.estimated_minutes);

        // 20 minutes of focus, then "Finish and start the next step".
        let t0 = chrono::Utc::now();
        db.tx(|tx| sessions::start(tx, "dev", &card.id, day, t0).map(|_| ())).unwrap();
        let input = CompleteTaskInput {
            task_id: card.id.clone(),
            evidence: "Wrote a generic repository".into(),
            manual_minutes: 0,
            topic_outcome: Some(TopicOutcome::MoveOn),
            dsa_position: None,
            start_next: Some(true),
        };
        db.tx(|tx| tasks::complete(tx, "dev", &input, day, t0 + chrono::Duration::minutes(20))).unwrap();

        let done = db.read(|c| tasks::get(c, &card.id)).unwrap();
        assert_eq!(done.estimated_minutes, 20, "the finished card keeps only the time used");
        let active = db.read(|c| sessions::active(c, "dev")).unwrap().expect("next step's timer runs");
        let next = db.read(|c| tasks::get(c, active.task_id.as_deref().unwrap())).unwrap();
        assert!(next.title.ends_with("Streams"), "{}", next.title);
        assert_eq!(next.estimated_minutes, card.estimated_minutes - 20);
        assert_eq!(total(&db), before, "the day's planned total is unchanged");
        db.tx(|tx| planner::replan(tx, day)).unwrap();
        assert_eq!(total(&db), before, "and stays unchanged after a replan");

        // The step's time so far (shown on its card on later days) includes this session.
        db.tx(|tx| sessions::finish(tx, "dev", SessionState::Stopped, t0 + chrono::Duration::minutes(45)).map(|_| ())).unwrap();
        let spent = db.read(crate::services::progress::spent_by_step).unwrap();
        assert_eq!(spent.get(next.plan_step_id.as_deref().unwrap()).copied(), Some(25));
    }

    #[test]
    fn sample_csv_is_valid() {
        let rows = parse(SAMPLE_CSV).unwrap();
        assert!(rows.len() >= 20);
    }
}
