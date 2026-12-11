//! Streaks and streak badges (owner request 2026-12-05). Built to motivate without punishing:
//! a day counts when the *minimum* target is met (so Minimum and Reduced days keep the streak),
//! one missed day per calendar week is forgiven, today never breaks a streak before it ends,
//! a rest day (sick or worn out) neither breaks nor grows it, and badges once earned are kept forever.

use std::collections::HashMap;

use chrono::{Datelike, NaiveDate};
use rusqlite::Transaction;

use crate::error::AppResult;
use crate::models::StreakInfo;
use crate::services::{achievements, prefs, sessions};
use crate::util::{add_days, date_str};

pub const BADGES: &[i32] = &[3, 7, 14, 30, 60, 100];
const HISTORY_DAYS: i64 = 400;

#[derive(Debug, PartialEq)]
pub struct Streak {
    pub current: i32,
    pub best: i32,
    pub grace_used_this_week: bool,
}

/// `met[i]` is whether day `from + i` met the minimum; the last entry is today.
#[cfg(test)]
pub fn compute(from: NaiveDate, met: &[bool]) -> Streak {
    compute_with_rest(from, met, &[])
}

/// As `compute`; `rest[i]` marks a rest day, which holds the streak without growing it.
pub fn compute_with_rest(from: NaiveDate, met: &[bool], rest: &[bool]) -> Streak {
    let mut run = 0;
    let mut best = 0;
    let mut grace_week: Option<(i32, u32)> = None;
    let last = met.len().saturating_sub(1);
    for (i, ok) in met.iter().enumerate() {
        let day = add_days(from, i as i64);
        let week = (day.iso_week().year(), day.iso_week().week());
        if *ok {
            run += 1;
        } else if rest.get(i).copied().unwrap_or(false) || i == last {
            // A rest day holds the streak; today is not over, so it can't break it yet.
        } else if run > 0 && grace_week != Some(week) {
            grace_week = Some(week); // forgiven, the streak holds but does not grow
        } else {
            run = 0;
        }
        best = best.max(run);
    }
    let today = add_days(from, last as i64);
    let this_week = (today.iso_week().year(), today.iso_week().week());
    Streak { current: run, best, grace_used_this_week: grace_week == Some(this_week) && run > 0 }
}

pub fn info(tx: &Transaction, today: NaiveDate) -> AppResult<StreakInfo> {
    let minimum = prefs::capacity(tx)?.minimum;
    let from = add_days(today, -HISTORY_DAYS);
    let minutes: HashMap<String, i32> = sessions::minutes_by_date(tx, from, today)?;
    let met: Vec<bool> = (0..=HISTORY_DAYS)
        .map(|i| minutes.get(&date_str(add_days(from, i))).copied().unwrap_or(0) >= minimum)
        .collect();
    let rest = crate::services::day_level::rest_flags(tx, from, HISTORY_DAYS + 1)?;
    let s = compute_with_rest(from, &met, &rest);
    for &b in BADGES.iter().filter(|b| s.best >= **b) {
        achievements::award(
            tx,
            &format!("streak:{b}"),
            "streak",
            &format!("{b}-day streak"),
            &format!("You met your minimum study target {b} days in a row."),
            today,
        )?;
    }
    Ok(StreakInfo {
        current: s.current,
        best: s.best,
        today_counted: met.last().copied().unwrap_or(false),
        grace_used_this_week: s.grace_used_this_week,
        earned_badges: BADGES.iter().copied().filter(|b| s.best >= *b).collect(),
        next_badge: BADGES.iter().copied().find(|b| *b > s.current),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::parse_date;

    // 2026-11-30 is a Monday.
    fn run(pattern: &str) -> Streak {
        let met: Vec<bool> = pattern.chars().map(|c| c == 'x').collect();
        compute(parse_date("2026-11-30").unwrap(), &met)
    }

    #[test]
    fn consecutive_days_build_a_streak() {
        assert_eq!(run("xxxx").current, 4);
    }

    #[test]
    fn today_unfinished_does_not_break_it() {
        assert_eq!(run("xxx.").current, 3);
    }

    #[test]
    fn one_miss_per_week_is_forgiven_two_are_not() {
        assert_eq!(run("xx.xx").current, 4);
        let s = run("xx.x.x");
        assert_eq!(s.current, 1);
        assert_eq!(s.best, 3);
    }

    #[test]
    fn grace_resets_each_week() {
        // Mon..Sun with one miss, then next week one miss again: both forgiven.
        let s = run("xx.xxxxx.xx");
        assert_eq!(s.current, 9);
        assert!(s.grace_used_this_week);
    }

    #[test]
    fn a_miss_with_no_streak_is_not_grace() {
        assert_eq!(run(".x").current, 1);
        assert_eq!(run("..").current, 0);
    }

    #[test]
    fn rest_days_hold_the_streak_without_using_grace() {
        // x = met, r = rest day, . = missed. Three sick days, then a missed day still has its weekly grace.
        let pattern = "xxrrr.xx";
        let met: Vec<bool> = pattern.chars().map(|c| c == 'x').collect();
        let rest: Vec<bool> = pattern.chars().map(|c| c == 'r').collect();
        let s = compute_with_rest(parse_date("2026-11-30").unwrap(), &met, &rest);
        assert_eq!(s.current, 4, "rest days neither break nor grow the streak");
    }
}
