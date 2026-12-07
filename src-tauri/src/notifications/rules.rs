//! Which reminder (if any) is due right now. Pure: the runner gathers context, this decides.
//! At most one reminder per tick, nothing during quiet hours or snooze, nothing once the day's
//! work is done, and every reminder is keyed so it fires once.

use std::collections::HashSet;

use chrono::{Datelike, NaiveDateTime, Timelike};

use crate::models::{ReminderPrefs, SessionState};
use crate::util::parse_hhmm;

#[derive(Debug, Clone)]
pub struct NextTask {
    pub title: String,
    pub minutes: i32,
    pub category: String,
}

#[derive(Debug, Clone)]
pub struct ActiveTimer {
    pub id: String,
    pub title: String,
    pub state: SessionState,
    pub elapsed_seconds: i64,
    pub planned_minutes: i32,
}

#[derive(Debug, Clone)]
pub struct Context {
    pub now: NaiveDateTime,
    pub prefs: ReminderPrefs,
    pub snoozed_until: Option<NaiveDateTime>,
    pub next_task: Option<NextTask>,
    pub next_workday_task: Option<NextTask>,
    pub remaining_minutes: i32,
    pub completed_minutes: i32,
    pub minimum_minutes: i32,
    pub active: Option<ActiveTimer>,
    pub fired_today: HashSet<String>,
    pub last_workday_nudge: Option<NaiveDateTime>,
    pub last_activity: Option<NaiveDateTime>,
    pub app_started_at: NaiveDateTime,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reminder {
    pub key: String,
    pub title: String,
    pub body: String,
}

fn minute_of_day(t: NaiveDateTime) -> u32 {
    t.hour() * 60 + t.minute()
}

/// [start, end) in minutes; handles windows that cross midnight.
pub fn in_window(now: u32, start: u32, end: u32) -> bool {
    if start <= end {
        now >= start && now < end
    } else {
        now >= start || now < end
    }
}

fn hhmm(s: &str, fallback: u32) -> u32 {
    parse_hhmm(s).unwrap_or(fallback)
}

fn human_category(c: &str) -> &str {
    match c {
        "java" => "Java",
        "dsa" => "DSA",
        "lld" => "LLD",
        "spring" => "Spring Boot",
        "backend" => "backend",
        "capstone" => "capstone",
        "interview" => "interview prep",
        "review" => "review",
        _ => "study",
    }
}

pub fn due(ctx: &Context) -> Option<Reminder> {
    let p = &ctx.prefs;
    if !p.enabled {
        return None;
    }
    let now_m = minute_of_day(ctx.now);
    if in_window(now_m, hhmm(&p.quiet_start, 23 * 60 + 45), hhmm(&p.quiet_end, 8 * 60)) {
        return None;
    }
    if ctx.snoozed_until.is_some_and(|s| ctx.now < s) {
        return None;
    }
    let fired = |k: &str| ctx.fired_today.contains(k);

    if let Some(a) = &ctx.active {
        let key = format!("timer:{}", a.id);
        if a.state == SessionState::Running && a.elapsed_seconds >= a.planned_minutes as i64 * 60 && !fired(&key) {
            return Some(Reminder {
                key,
                title: "Planned time reached".into(),
                body: format!(
                    "{}: {} minutes done. Complete it with evidence, or keep going.",
                    a.title, a.planned_minutes
                ),
            });
        }
    }
    if p.minimum_alert && ctx.minimum_minutes > 0 && ctx.completed_minutes >= ctx.minimum_minutes && !fired("minimum") {
        return Some(Reminder {
            key: "minimum".into(),
            title: "Minimum target met".into(),
            body: format!(
                "You completed your minimum study target today ({} minutes recorded).",
                ctx.completed_minutes
            ),
        });
    }
    // While a timer runs, the user is already studying: no nudges.
    if ctx.active.as_ref().is_some_and(|a| a.state == SessionState::Running) {
        return None;
    }
    let night = (hhmm(&p.night_start, 21 * 60), hhmm(&p.night_end, 23 * 60 + 30));
    if let Some(t) = &ctx.next_task {
        if in_window(now_m, night.0, night.1) && ctx.remaining_minutes > 0 {
            if !fired("night") {
                return Some(Reminder {
                    key: "night".into(),
                    title: format!("Your next task is {}", t.title),
                    body: format!(
                        "A {}-minute {} session is planned. {} minutes left in today's plan.",
                        t.minutes,
                        human_category(&t.category),
                        ctx.remaining_minutes
                    ),
                });
            }
            let near_end_from = (night.1 + 24 * 60 - 45) % (24 * 60);
            if p.near_end_alert
                && in_window(now_m, near_end_from, night.1)
                && ctx.remaining_minutes <= 15
                && !fired("near_end")
            {
                return Some(Reminder {
                    key: "near_end".into(),
                    title: format!("You have {} minutes left in today's preparation plan", ctx.remaining_minutes),
                    body: format!("Next: {}.", t.title),
                });
            }
        }
    }
    let weekday = ctx.now.weekday().number_from_monday();
    if let Some(t) = &ctx.next_workday_task {
        let interval = chrono::Duration::minutes(p.workday_interval_minutes as i64);
        let quiet_since = |at: Option<NaiveDateTime>| at.is_none_or(|x| ctx.now - x >= interval);
        if p.workdays.contains(&weekday)
            && in_window(now_m, hhmm(&p.workday_start, 10 * 60), hhmm(&p.workday_end, 18 * 60 + 30))
            && quiet_since(ctx.last_workday_nudge)
            && quiet_since(ctx.last_activity)
            && ctx.now - ctx.app_started_at >= chrono::Duration::minutes(5)
        {
            return Some(Reminder {
                key: format!("workday:{:02}{:02}", ctx.now.hour(), ctx.now.minute()),
                title: format!("You have a {}-minute {} session planned", t.minutes, human_category(&t.category)),
                body: t.title.clone(),
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn prefs() -> ReminderPrefs {
        ReminderPrefs {
            enabled: true,
            workdays: vec![1, 2, 3, 4, 5],
            workday_start: "10:00".into(),
            workday_end: "18:30".into(),
            workday_interval_minutes: 150,
            night_start: "21:00".into(),
            night_end: "23:30".into(),
            quiet_start: "23:45".into(),
            quiet_end: "08:00".into(),
            near_end_alert: true,
            minimum_alert: true,
        }
    }

    fn at(day: u32, h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(h, m, 0).unwrap()
    }

    fn task() -> NextTask {
        NextTask { title: "Parking Lot LLD implementation".into(), minutes: 20, category: "java".into() }
    }

    fn ctx(now: NaiveDateTime) -> Context {
        Context {
            now,
            prefs: prefs(),
            snoozed_until: None,
            next_task: Some(task()),
            next_workday_task: Some(task()),
            remaining_minutes: 120,
            completed_minutes: 0,
            minimum_minutes: 25,
            active: None,
            fired_today: HashSet::new(),
            last_workday_nudge: None,
            last_activity: None,
            app_started_at: now - chrono::Duration::hours(1),
        }
    }

    #[test]
    fn night_reminder_fires_once_and_respects_quiet_hours() {
        let mut c = ctx(at(7, 21, 5));
        let r = due(&c).unwrap();
        assert_eq!(r.key, "night");
        assert!(r.title.contains("Parking Lot"));
        c.fired_today.insert("night".into());
        assert!(due(&c).is_none(), "no repeat");
        let quiet = ctx(at(7, 23, 50));
        assert!(due(&quiet).is_none());
    }

    #[test]
    fn nothing_once_the_day_is_done_or_snoozed() {
        let mut c = ctx(at(7, 21, 5));
        c.remaining_minutes = 0;
        c.next_task = None;
        c.next_workday_task = None;
        assert!(due(&c).is_none());
        let mut s = ctx(at(7, 21, 5));
        s.snoozed_until = Some(at(7, 22, 0));
        assert!(due(&s).is_none());
    }

    #[test]
    fn workday_nudges_are_spaced_and_skip_weekends() {
        let mut c = ctx(at(7, 11, 0)); // Monday
        let r = due(&c).unwrap();
        assert!(r.title.starts_with("You have a 20-minute Java session planned"));
        c.last_workday_nudge = Some(at(7, 10, 0));
        assert!(due(&c).is_none(), "interval not elapsed");
        let sat = ctx(at(12, 11, 0));
        assert!(due(&sat).is_none());
    }

    #[test]
    fn minimum_and_timer_messages() {
        let mut c = ctx(at(7, 21, 30));
        c.fired_today.insert("night".into());
        c.completed_minutes = 30;
        assert_eq!(due(&c).unwrap().key, "minimum");
        c.fired_today.insert("minimum".into());
        c.active = Some(ActiveTimer { id: "s1".into(), title: "Generics".into(), state: SessionState::Running, elapsed_seconds: 20 * 60, planned_minutes: 20 });
        let r = due(&c).unwrap();
        assert_eq!(r.key, "timer:s1");
        c.fired_today.insert("timer:s1".into());
        assert!(due(&c).is_none(), "running timer suppresses nudges");
    }

    #[test]
    fn near_end_reminder() {
        let mut c = ctx(at(7, 23, 0));
        c.fired_today.insert("night".into());
        c.remaining_minutes = 10;
        let r = due(&c).unwrap();
        assert_eq!(r.title, "You have 10 minutes left in today's preparation plan");
    }

    #[test]
    fn windows_across_midnight() {
        assert!(in_window(30, 23 * 60, 8 * 60));
        assert!(!in_window(12 * 60, 23 * 60, 8 * 60));
    }
}
