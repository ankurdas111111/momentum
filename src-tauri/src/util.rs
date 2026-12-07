use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, SecondsFormat, Utc};
use uuid::Uuid;

/// Namespace for deterministic ids (seed rows, per-day plans, generated tasks, achievements).
/// Two devices that create "the plan for 2026-12-05" produce the same id, so sync merges them
/// instead of duplicating them.
const NS: Uuid = Uuid::from_u128(0x6d6f_6d65_6e74_756d_0000_0000_0000_0001);

pub fn stable_id(key: &str) -> String {
    Uuid::new_v5(&NS, key.as_bytes()).to_string()
}

pub fn new_id() -> String {
    Uuid::now_v7().to_string()
}

pub fn ts(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn now_ts() -> String {
    ts(Utc::now())
}

pub fn parse_ts(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s).ok().map(|d| d.with_timezone(&Utc))
}

pub fn date_str(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// Monday of the week containing `d`.
pub fn week_start(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

pub fn add_days(d: NaiveDate, n: i64) -> NaiveDate {
    d + Duration::days(n)
}

/// Parses "HH:MM" into minutes after midnight.
pub fn parse_hhmm(s: &str) -> Option<u32> {
    let (h, m) = s.split_once(':')?;
    let (h, m): (u32, u32) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// "45 min", "2 h", "1 h 30 min".
pub fn human_minutes(m: i32) -> String {
    match (m / 60, m % 60) {
        (0, r) => format!("{r} min"),
        (h, 0) => format!("{h} h"),
        (h, r) => format!("{h} h {r} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_ids_are_deterministic_and_distinct() {
        assert_eq!(stable_id("plan:2026-12-05"), stable_id("plan:2026-12-05"));
        assert_ne!(stable_id("plan:2026-12-05"), stable_id("plan:2026-12-06"));
    }

    #[test]
    fn week_start_is_monday() {
        let fri = parse_date("2026-12-04").unwrap();
        assert_eq!(date_str(week_start(fri)), "2026-11-30");
        let mon = parse_date("2026-11-30").unwrap();
        assert_eq!(week_start(mon), mon);
    }

    #[test]
    fn hhmm_parsing() {
        assert_eq!(parse_hhmm("21:30"), Some(21 * 60 + 30));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("x"), None);
    }
}
