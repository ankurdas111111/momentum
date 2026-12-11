//! Interview readiness by area (owner request 2026-12-11): a 1-5 self-rating per area, kept as a short history,
//! so the weekly check-in shows what is ready and where the extra effort should go. Hours studied can't say that.

use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate, Weekday};
use rusqlite::Connection;

use crate::db::{kv_get, kv_set, KvTable};
use crate::error::{invalid, AppResult};
use crate::models::{ReadinessArea, ReadinessView};
use crate::util::{add_days, date_str};

const KEY: &str = "readiness";
const HISTORY: usize = 26;

/// (key, label, what "ready" means in an interview).
pub const AREAS: &[(&str, &str, &str)] = &[
    ("dsa", "DSA", "Solve an unseen medium in about 25 minutes, talking through it."),
    ("java", "Core Java", "Explain collections, equals/hashCode, exceptions and basic concurrency without notes."),
    ("lld", "LLD and machine coding", "Design and code a Parking Lot-sized problem in 75 minutes."),
    ("spring", "Spring Boot", "Explain a request's path through the app; build a validated CRUD API."),
    ("backend", "Backend and databases", "Explain indexes, isolation levels, idempotency and caching trade-offs."),
    ("hld", "System design", "Talk through a payment system or URL shortener for 45 minutes."),
    ("stories", "Your work stories", "Tell a production incident: symptom, evidence, root cause, fix, prevention."),
];

type History = BTreeMap<String, Vec<(String, i32)>>;

fn history(conn: &Connection) -> AppResult<History> {
    Ok(kv_get(conn, KvTable::Preferences, KEY)?
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default())
}

pub fn view(conn: &Connection, today: NaiveDate) -> AppResult<ReadinessView> {
    let h = history(conn)?;
    let areas: Vec<ReadinessArea> = AREAS
        .iter()
        .map(|(key, label, prompt)| {
            let list = h.get(*key).map(Vec::as_slice).unwrap_or(&[]);
            let last = list.last();
            ReadinessArea {
                key: (*key).into(),
                label: (*label).into(),
                prompt: (*prompt).into(),
                score: last.map(|r| r.1),
                previous: list.len().checked_sub(2).and_then(|i| list.get(i)).map(|r| r.1),
                rated_on: last.map(|r| r.0.clone()),
            }
        })
        .collect();
    let weakest = areas
        .iter()
        .filter_map(|a| a.score.map(|s| (s, a)))
        .min_by_key(|(s, _)| *s)
        .filter(|(s, _)| *s < 5)
        .map(|(_, a)| a.key.clone());
    // The check-in is due on the last study day of the week (the day before the weekly day off, else Sunday)
    // when nothing was rated in the last 6 days.
    let since = date_str(add_days(today, -6));
    let recent = areas.iter().any(|a| a.rated_on.as_deref().is_some_and(|d| d >= since.as_str()));
    let checkin_day = crate::services::prefs::off_weekday(conn)?.map(|d| d.pred()).unwrap_or(Weekday::Sun);
    Ok(ReadinessView { areas, weakest, checkin_due: today.weekday() == checkin_day && !recent })
}

/// Records today's rating for an area; rating twice on one day keeps the last.
pub fn rate(conn: &Connection, key: &str, score: i32, today: NaiveDate) -> AppResult<()> {
    if !AREAS.iter().any(|(k, _, _)| *k == key) {
        return invalid(format!("Unknown area {key}"));
    }
    if !(1..=5).contains(&score) {
        return invalid("Rate from 1 to 5.");
    }
    let mut h = history(conn)?;
    let list = h.entry(key.to_string()).or_default();
    let day = date_str(today);
    if list.last().is_some_and(|r| r.0 == day) {
        list.pop();
    }
    list.push((day, score));
    if list.len() > HISTORY {
        list.drain(..list.len() - HISTORY);
    }
    kv_set(conn, KvTable::Preferences, KEY, &serde_json::to_string(&h)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::util::parse_date;

    #[test]
    fn ratings_keep_a_trend_and_point_at_the_weakest_area() {
        let db = Db::open_in_memory().unwrap();
        let sat = parse_date("2026-12-12").unwrap();
        let v = db.read(|c| view(c, sat)).unwrap();
        assert_eq!(v.areas.len(), AREAS.len());
        assert!(v.checkin_due, "nothing rated yet, and Saturday is the day before the Sunday off");
        assert!(v.weakest.is_none());

        let mon = parse_date("2026-12-07").unwrap();
        db.tx(|tx| rate(tx, "hld", 2, mon)).unwrap();
        db.tx(|tx| rate(tx, "java", 3, mon)).unwrap();
        db.tx(|tx| rate(tx, "hld", 1, mon)).unwrap(); // same day: replaced
        db.tx(|tx| rate(tx, "hld", 3, sat)).unwrap();
        let v = db.read(|c| view(c, sat)).unwrap();
        let hld = v.areas.iter().find(|a| a.key == "hld").unwrap();
        assert_eq!((hld.score, hld.previous, hld.rated_on.as_deref()), (Some(3), Some(1), Some("2026-12-12")));
        assert_eq!(v.weakest.as_deref(), Some("java"), "ties go to the first area in the list");
        assert!(!v.checkin_due, "rated today");
        assert!(!db.read(|c| view(c, mon)).unwrap().checkin_due, "other days never nag");
        assert!(db.tx(|tx| rate(tx, "hld", 6, sat)).is_err());
        assert!(db.tx(|tx| rate(tx, "cooking", 3, sat)).is_err());
    }
}
