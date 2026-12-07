//! Spaced revision. Pure functions: intervals depend on the outcome, difficulty, confidence and
//! whether mistakes were recorded. Failure shortens the interval; it never inflates mastery.

use chrono::NaiveDate;

use crate::models::Difficulty;
use crate::util::add_days;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Tried alone, did not solve.
    Failed,
    SolutionViewed,
    WithHints,
    /// First independent solve: understood, retention not yet proven.
    FirstIndependent,
    /// Independent solve after an earlier attempt.
    Resolved,
    /// Re-solved and explained without help.
    Explained,
}

pub struct ReviewInput {
    pub outcome: Outcome,
    pub difficulty: Difficulty,
    pub confidence: i32,
    pub had_mistakes: bool,
    pub previous_interval: Option<i32>,
}

pub fn next_interval(i: &ReviewInput) -> i32 {
    let prev = i.previous_interval.unwrap_or(0) as f64;
    let base = match i.outcome {
        Outcome::Failed => 1.0,
        Outcome::SolutionViewed => 2.0,
        Outcome::WithHints => 3.0,
        Outcome::FirstIndependent => 5.0,
        Outcome::Resolved => (prev * 2.2).max(7.0),
        Outcome::Explained => (prev * 2.5).max(10.0),
    };
    let difficulty = match i.difficulty {
        Difficulty::Easy => 1.25,
        Difficulty::Medium => 1.0,
        Difficulty::Hard => 0.8,
    };
    let confidence = 0.6 + 0.12 * i.confidence.clamp(1, 5) as f64;
    let mistakes = if i.had_mistakes { 0.75 } else { 1.0 };
    (base * difficulty * confidence * mistakes).round().clamp(1.0, 90.0) as i32
}

/// One DSA attempt as needed for mastery and scheduling.
#[derive(Debug, Clone)]
pub struct AttemptFacts {
    pub attempted_on: NaiveDate,
    pub solved: bool,
    pub hints_used: i32,
    pub solution_viewed: bool,
    pub explained: bool,
    pub confidence: i32,
    pub had_mistakes: bool,
}

/// Outcome and mastery stage (index into ladder::DSA_MASTERY) for one attempt.
pub fn classify(a: &AttemptFacts, has_prior_attempt: bool) -> (Outcome, i32) {
    if a.solution_viewed {
        (Outcome::SolutionViewed, 3)
    } else if !a.solved {
        (Outcome::Failed, 1)
    } else if a.hints_used > 0 {
        (Outcome::WithHints, 2)
    } else if !has_prior_attempt {
        // Solved on first try: counts as understood; a later re-solve proves retention.
        (Outcome::FirstIndependent, 3)
    } else if a.explained {
        (Outcome::Explained, 5)
    } else {
        (Outcome::Resolved, 4)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ProblemState {
    pub mastery: i32,
    pub confidence: Option<i32>,
    pub interval: Option<i32>,
    pub next_review_on: Option<NaiveDate>,
    pub last_attempted_on: Option<NaiveDate>,
}

/// Replays attempts in order. Mastery reflects the latest attempt, so a failed revision is shown
/// truthfully instead of keeping an old best.
pub fn replay(difficulty: Difficulty, attempts: &[AttemptFacts]) -> ProblemState {
    let mut state = ProblemState { mastery: 0, confidence: None, interval: None, next_review_on: None, last_attempted_on: None };
    for (i, a) in attempts.iter().enumerate() {
        let (outcome, mastery) = classify(a, i > 0);
        let interval = next_interval(&ReviewInput {
            outcome,
            difficulty,
            confidence: a.confidence,
            had_mistakes: a.had_mistakes,
            previous_interval: state.interval,
        });
        state = ProblemState {
            mastery,
            confidence: Some(a.confidence),
            interval: Some(interval),
            next_review_on: Some(add_days(a.attempted_on, interval as i64)),
            last_attempted_on: Some(a.attempted_on),
        };
    }
    state
}

/// Learning-item review: confidence (1-5) drives the outcome.
pub fn item_review_interval(confidence: i32, previous_interval: Option<i32>) -> i32 {
    let outcome = match confidence {
        c if c >= 4 => Outcome::Resolved,
        3 => Outcome::FirstIndependent,
        2 => Outcome::WithHints,
        _ => Outcome::Failed,
    };
    next_interval(&ReviewInput {
        outcome,
        difficulty: Difficulty::Medium,
        confidence,
        had_mistakes: false,
        previous_interval,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::parse_date;

    fn attempt(day: &str, solved: bool, hints: i32, viewed: bool, explained: bool, conf: i32) -> AttemptFacts {
        AttemptFacts {
            attempted_on: parse_date(day).unwrap(),
            solved,
            hints_used: hints,
            solution_viewed: viewed,
            explained,
            confidence: conf,
            had_mistakes: false,
        }
    }

    #[test]
    fn harder_problems_and_mistakes_come_back_sooner() {
        let base = ReviewInput { outcome: Outcome::Resolved, difficulty: Difficulty::Medium, confidence: 3, had_mistakes: false, previous_interval: Some(5) };
        let hard = ReviewInput { difficulty: Difficulty::Hard, ..base };
        let mistakes = ReviewInput { had_mistakes: true, ..ReviewInput { ..base } };
        assert!(next_interval(&hard) < next_interval(&base));
        assert!(next_interval(&mistakes) < next_interval(&base));
    }

    #[test]
    fn interval_is_clamped() {
        let huge = ReviewInput { outcome: Outcome::Explained, difficulty: Difficulty::Easy, confidence: 5, had_mistakes: false, previous_interval: Some(80) };
        assert_eq!(next_interval(&huge), 90);
        let tiny = ReviewInput { outcome: Outcome::Failed, difficulty: Difficulty::Hard, confidence: 1, had_mistakes: true, previous_interval: None };
        assert_eq!(next_interval(&tiny), 1);
    }

    #[test]
    fn mastery_progresses_only_with_evidence() {
        let attempts = [
            attempt("2026-12-01", false, 0, false, false, 2),
            attempt("2026-12-02", true, 0, true, false, 3),
            attempt("2026-12-05", true, 0, false, false, 4),
            attempt("2026-12-20", true, 0, false, true, 5),
        ];
        let labels: Vec<i32> = (1..=attempts.len()).map(|n| replay(Difficulty::Medium, &attempts[..n]).mastery).collect();
        assert_eq!(labels, vec![1, 3, 4, 5]);
    }

    #[test]
    fn failed_revision_lowers_mastery_and_interval() {
        let attempts = vec![
            attempt("2026-12-01", true, 0, false, false, 4),
            attempt("2026-12-06", true, 0, false, false, 4),
            attempt("2026-12-20", false, 0, false, false, 2),
        ];
        let s = replay(Difficulty::Medium, &attempts);
        assert_eq!(s.mastery, 1);
        assert_eq!(s.interval, Some(1));
        assert_eq!(s.next_review_on, parse_date("2026-12-21"));
    }

    #[test]
    fn first_try_solve_is_understood_not_resolved() {
        let s = replay(Difficulty::Easy, &[attempt("2026-12-01", true, 0, false, true, 5)]);
        assert_eq!(s.mastery, 3);
    }
}
