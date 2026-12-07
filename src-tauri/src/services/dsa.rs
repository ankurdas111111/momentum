//! C++ DSA tracker. Mastery and the next revision date are recomputed from the attempt history on
//! every change (local or synced), so they always reflect evidence, never a manual claim.

use chrono::NaiveDate;
use rusqlite::{params, Connection, Row, Transaction};

use crate::db::seed::DSA_PATTERNS;
use crate::error::{invalid, AppError, AppResult};
use crate::fields;
use crate::models::*;
use crate::services::{achievements, ladder, learning, revision};
use crate::store;
use crate::util::{date_str, new_id, parse_date};

const COLS: &str = "p.id, p.title, p.url, p.platform, p.pattern, p.difficulty, p.key_insight, p.notes, p.mastery,
  p.confidence, p.next_review_on, p.last_attempted_on,
  (SELECT COUNT(*) FROM dsa_attempts a WHERE a.problem_id = p.id AND a.deleted_at IS NULL),
  (SELECT COALESCE(SUM(minutes),0) FROM dsa_attempts a WHERE a.problem_id = p.id AND a.deleted_at IS NULL)";

fn map_problem(r: &Row, today: NaiveDate) -> rusqlite::Result<DsaProblem> {
    let mastery: i32 = r.get(8)?;
    let next: Option<String> = r.get(10)?;
    let diff: String = r.get(5)?;
    Ok(DsaProblem {
        id: r.get(0)?,
        title: r.get(1)?,
        url: r.get(2)?,
        platform: r.get(3)?,
        pattern: r.get(4)?,
        difficulty: Difficulty::parse(&diff).unwrap_or(Difficulty::Medium),
        key_insight: r.get(6)?,
        notes: r.get(7)?,
        mastery,
        mastery_label: ladder::DSA_MASTERY[mastery.clamp(0, 5) as usize].to_string(),
        confidence: r.get(9)?,
        review_due: next.as_deref().and_then(parse_date).is_some_and(|d| d <= today),
        next_review_on: next,
        last_attempted_on: r.get(11)?,
        attempts: r.get(12)?,
        total_minutes: r.get(13)?,
    })
}

pub fn get(conn: &Connection, id: &str, today: NaiveDate) -> AppResult<DsaProblem> {
    conn.query_row(
        &format!("SELECT {COLS} FROM dsa_problems p WHERE p.id = ?1 AND p.deleted_at IS NULL"),
        [id],
        |r| map_problem(r, today),
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => AppError::NotFound("problem".into()),
        e => e.into(),
    })
}

fn all(conn: &Connection, today: NaiveDate) -> AppResult<Vec<DsaProblem>> {
    let mut st = conn.prepare(&format!(
        "SELECT {COLS} FROM dsa_problems p WHERE p.deleted_at IS NULL ORDER BY p.created_at DESC"
    ))?;
    let rows = st.query_map([], |r| map_problem(r, today))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Patterns: the 14 core ones plus any custom pattern in use. Weak = attempted but average
/// mastery below "Solution understood".
pub fn pattern_stats(problems: &[DsaProblem]) -> Vec<PatternStat> {
    let mut names: Vec<String> = DSA_PATTERNS.iter().map(|s| s.to_string()).collect();
    for p in problems {
        if !names.contains(&p.pattern) {
            names.push(p.pattern.clone());
        }
    }
    names
        .into_iter()
        .map(|pattern| {
            let ps: Vec<&DsaProblem> = problems.iter().filter(|p| p.pattern == pattern).collect();
            let attempted: Vec<&&DsaProblem> = ps.iter().filter(|p| p.attempts > 0).collect();
            let avg = if attempted.is_empty() {
                0.0
            } else {
                attempted.iter().map(|p| p.mastery as f64).sum::<f64>() / attempted.len() as f64
            };
            PatternStat {
                problems: ps.len() as i32,
                attempted: attempted.len() as i32,
                resolved: ps.iter().filter(|p| p.mastery >= 4).count() as i32,
                avg_mastery: (avg * 10.0).round() / 10.0,
                due: ps.iter().filter(|p| p.review_due).count() as i32,
                weak: !attempted.is_empty() && avg < 3.0,
                pattern,
            }
        })
        .collect()
}

pub fn overview(conn: &Connection, f: &DsaFilter, today: NaiveDate) -> AppResult<DsaOverview> {
    let problems = all(conn, today)?;
    let patterns = pattern_stats(&problems);
    let weak: Vec<&str> = patterns.iter().filter(|p| p.weak).map(|p| p.pattern.as_str()).collect();
    let q = f.search.as_deref().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());
    let due_count = problems.iter().filter(|p| p.review_due).count() as i32;
    let filtered = problems
        .into_iter()
        .filter(|p| f.pattern.as_ref().is_none_or(|x| &p.pattern == x))
        .filter(|p| f.difficulty.is_none_or(|d| p.difficulty == d))
        .filter(|p| f.mastery.is_none_or(|m| p.mastery == m))
        .filter(|p| !f.due_only.unwrap_or(false) || p.review_due)
        .filter(|p| !f.unsolved_only.unwrap_or(false) || p.mastery < 3)
        .filter(|p| !f.weak_only.unwrap_or(false) || weak.contains(&p.pattern.as_str()))
        .filter(|p| q.as_ref().is_none_or(|q| p.title.to_lowercase().contains(q) || p.platform.to_lowercase().contains(q)))
        .collect();
    Ok(DsaOverview {
        problems: filtered,
        patterns,
        mastery_labels: ladder::DSA_MASTERY.iter().map(|s| s.to_string()).collect(),
        due_count,
    })
}

fn clean(s: &Option<String>) -> String {
    s.as_deref().unwrap_or("").trim().to_string()
}

pub fn create(tx: &Transaction, n: &NewProblem, today: NaiveDate) -> AppResult<DsaProblem> {
    let title = n.title.trim();
    if title.is_empty() || n.pattern.trim().is_empty() {
        return invalid("A problem needs a name and a pattern.");
    }
    let id = new_id();
    store::insert(tx, "dsa_problems", &id, fields! {
        "title" => title, "url" => clean(&n.url), "platform" => clean(&n.platform),
        "pattern" => n.pattern.trim(), "difficulty" => n.difficulty.as_str(),
        "key_insight" => "", "notes" => clean(&n.notes)
    })?;
    get(tx, &id, today)
}

pub fn update(tx: &Transaction, id: &str, p: &ProblemPatch, today: NaiveDate) -> AppResult<DsaProblem> {
    let mut f = store::Fields::new();
    for (k, v) in [
        ("title", &p.title),
        ("url", &p.url),
        ("platform", &p.platform),
        ("pattern", &p.pattern),
        ("key_insight", &p.key_insight),
        ("notes", &p.notes),
    ] {
        if let Some(v) = v {
            if (k == "title" || k == "pattern") && v.trim().is_empty() {
                return invalid(format!("{k} cannot be empty"));
            }
            f.insert(k.into(), v.trim().into());
        }
    }
    if let Some(d) = p.difficulty {
        f.insert("difficulty".into(), d.as_str().into());
    }
    store::update(tx, "dsa_problems", id, f)?;
    recompute(tx, id)?;
    get(tx, id, today)
}

pub fn delete(tx: &Transaction, id: &str) -> AppResult<()> {
    let attempt_ids: Vec<String> = {
        let mut st = tx.prepare("SELECT id FROM dsa_attempts WHERE problem_id = ?1 AND deleted_at IS NULL")?;
        let ids = st.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
        ids
    };
    for a in attempt_ids {
        store::soft_delete(tx, "dsa_attempts", &a)?;
    }
    store::soft_delete(tx, "dsa_problems", id)
}

pub fn attempts(conn: &Connection, problem_id: &str) -> AppResult<Vec<DsaAttempt>> {
    let mut st = conn.prepare(
        "SELECT id, problem_id, attempted_on, minutes, solved, hints_used, solution_viewed, explained,
                confidence, mistakes, insight
         FROM dsa_attempts WHERE problem_id = ?1 AND deleted_at IS NULL ORDER BY attempted_on, created_at",
    )?;
    let rows: Vec<DsaAttempt> = st
        .query_map([problem_id], |r| {
            Ok(DsaAttempt {
                id: r.get(0)?,
                problem_id: r.get(1)?,
                attempted_on: r.get(2)?,
                minutes: r.get(3)?,
                solved: r.get(4)?,
                hints_used: r.get(5)?,
                solution_viewed: r.get(6)?,
                explained: r.get(7)?,
                confidence: r.get(8)?,
                mistakes: r.get(9)?,
                insight: r.get(10)?,
                outcome_label: String::new(),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows
        .into_iter()
        .enumerate()
        .map(|(i, mut a)| {
            let (_, m) = revision::classify(&facts(&a), i > 0);
            a.outcome_label = ladder::DSA_MASTERY[m as usize].to_string();
            a
        })
        .rev()
        .collect())
}

fn facts(a: &DsaAttempt) -> revision::AttemptFacts {
    revision::AttemptFacts {
        attempted_on: parse_date(&a.attempted_on).unwrap_or_default(),
        solved: a.solved,
        hints_used: a.hints_used,
        solution_viewed: a.solution_viewed,
        explained: a.explained,
        confidence: a.confidence,
        had_mistakes: !a.mistakes.trim().is_empty(),
    }
}

/// Rewrites the derived columns (local cache, not synced) from the attempt history.
pub fn recompute(conn: &Connection, problem_id: &str) -> AppResult<i32> {
    let diff: Option<String> = conn
        .query_row("SELECT difficulty FROM dsa_problems WHERE id = ?1", [problem_id], |r| r.get(0))
        .map(Some)
        .or_else(|e| if matches!(e, rusqlite::Error::QueryReturnedNoRows) { Ok(None) } else { Err(e) })?;
    let Some(diff) = diff else { return Ok(0) };
    let mut list = attempts(conn, problem_id)?;
    list.reverse();
    let facts: Vec<_> = list.iter().map(facts).collect();
    let s = revision::replay(Difficulty::parse(&diff)?, &facts);
    conn.execute(
        "UPDATE dsa_problems SET mastery = ?1, confidence = ?2, review_interval_days = ?3,
                next_review_on = ?4, last_attempted_on = ?5 WHERE id = ?6",
        params![
            s.mastery,
            s.confidence,
            s.interval,
            s.next_review_on.map(date_str),
            s.last_attempted_on.map(date_str),
            problem_id
        ],
    )?;
    Ok(s.mastery)
}

pub fn log_attempt(tx: &Transaction, a: &NewAttempt, today: NaiveDate) -> AppResult<DsaProblem> {
    if !(1..=5).contains(&a.confidence) {
        return invalid("Confidence is rated 1 to 5.");
    }
    if !(0..=600).contains(&a.minutes) || !(0..=20).contains(&a.hints_used) {
        return invalid("Minutes must be 0-600 and hints 0-20.");
    }
    if a.explained && !(a.solved && a.hints_used == 0 && !a.solution_viewed) {
        return invalid("\"Explained independently\" only counts after solving it without hints or the solution.");
    }
    let on = match &a.attempted_on {
        Some(d) => parse_date(d).ok_or_else(|| AppError::Validation("Invalid date".into()))?,
        None => today,
    };
    if on > today {
        return invalid("An attempt can't be in the future.");
    }
    let before = get(tx, &a.problem_id, today)?;
    store::insert(tx, "dsa_attempts", &new_id(), fields! {
        "problem_id" => a.problem_id, "attempted_on" => date_str(on), "minutes" => a.minutes,
        "solved" => a.solved, "hints_used" => a.hints_used, "solution_viewed" => a.solution_viewed,
        "explained" => a.explained, "confidence" => a.confidence,
        "mistakes" => clean(&a.mistakes), "insight" => clean(&a.insight)
    })?;
    let insight = clean(&a.insight);
    if before.key_insight.is_empty() && !insight.is_empty() {
        store::update(tx, "dsa_problems", &a.problem_id, fields! {"key_insight" => insight})?;
    }
    let mastery = recompute(tx, &a.problem_id)?;
    if mastery != before.mastery {
        learning::record_progress(tx, "dsa_problems", &a.problem_id, "dsa", before.mastery, mastery, on)?;
    }
    if mastery >= 4 && mastery > before.mastery {
        let title = if mastery == 5 {
            format!("Explained {} independently", before.title)
        } else {
            format!("Re-solved {} independently", before.title)
        };
        achievements::award(tx, &format!("dsa:{}:{mastery}", a.problem_id), "independent", &title, &before.pattern, on)?;
    }
    get(tx, &a.problem_id, today)
}

pub fn due_count(conn: &Connection, day: NaiveDate) -> AppResult<i32> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM dsa_problems WHERE deleted_at IS NULL AND next_review_on <= ?1",
        [date_str(day)],
        |r| r.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn attempt(problem_id: &str, solved: bool, hints: i32, viewed: bool, day: &str) -> NewAttempt {
        NewAttempt {
            problem_id: problem_id.into(),
            attempted_on: Some(day.into()),
            minutes: 30,
            solved,
            hints_used: hints,
            solution_viewed: viewed,
            explained: false,
            confidence: 3,
            mistakes: None,
            insight: Some("use a hashmap of complements".into()),
        }
    }

    #[test]
    fn attempts_drive_mastery_revision_and_achievements() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-10").unwrap();
        let p = db
            .tx(|tx| create(tx, &NewProblem { title: "Two Sum".into(), url: None, platform: Some("LeetCode".into()), pattern: "Hashing".into(), difficulty: Difficulty::Easy, notes: None }, today))
            .unwrap();
        let after_view = db.tx(|tx| log_attempt(tx, &attempt(&p.id, true, 0, true, "2026-12-01"), today)).unwrap();
        assert_eq!(after_view.mastery, 3);
        assert_eq!(after_view.key_insight, "use a hashmap of complements");
        assert!(after_view.review_due, "solution-viewed problems come back within days");
        let resolved = db.tx(|tx| log_attempt(tx, &attempt(&p.id, true, 0, false, "2026-12-10"), today)).unwrap();
        assert_eq!(resolved.mastery, 4);
        assert!(!resolved.review_due);
        let n: i64 = db.read(|c| Ok(c.query_row("SELECT COUNT(*) FROM achievements", [], |r| r.get(0))?)).unwrap();
        assert_eq!(n, 1);
        let ov = db.read(|c| overview(c, &DsaFilter { weak_only: Some(true), ..Default::default() }, today)).unwrap();
        assert!(ov.problems.is_empty(), "mastery 4 is not weak");
    }

    #[test]
    fn explained_requires_clean_solve_and_no_future_dates() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-10").unwrap();
        let p = db
            .tx(|tx| create(tx, &NewProblem { title: "LIS".into(), url: None, platform: None, pattern: "Dynamic programming".into(), difficulty: Difficulty::Medium, notes: None }, today))
            .unwrap();
        let mut a = attempt(&p.id, true, 1, false, "2026-12-09");
        a.explained = true;
        assert!(db.tx(|tx| log_attempt(tx, &a, today)).is_err());
        let future = attempt(&p.id, false, 0, false, "2026-12-11");
        assert!(db.tx(|tx| log_attempt(tx, &future, today)).is_err());
    }
}
