//! "Where am I?" setup: DSA sheet position, Java topics already known, and the capstone project.
//! Saving it re-plans today's untouched tasks so the Today page reflects the answers at once.

use std::collections::HashMap;

use chrono::NaiveDate;
use rusqlite::{Connection, Transaction};

use crate::db::{kv_get, kv_set, KvTable};
use crate::error::{invalid, AppResult};
use crate::fields;
use crate::models::*;
use crate::services::{learning, planner, prefs};
use crate::store;
use crate::util::stable_id;

const KEY: &str = "studySetup";
const SUGGESTED_CAPSTONE: &str = "Wallet and Payment Ledger";

pub fn load(conn: &Connection) -> AppResult<StudySetup> {
    Ok(match kv_get(conn, KvTable::Preferences, KEY)? {
        Some(raw) => serde_json::from_str(&raw).unwrap_or_default(),
        None => StudySetup::default(),
    })
}

fn save(conn: &Connection, s: &StudySetup) -> AppResult<()> {
    kv_set(conn, KvTable::Preferences, KEY, &serde_json::to_string(s)?)
}

pub fn set_dsa_position(conn: &Connection, position: &str) -> AppResult<()> {
    let mut s = load(conn)?;
    s.dsa_position = position.trim().chars().take(200).collect();
    save(conn, &s)
}

pub fn topic_progress(stage: i32) -> TopicProgress {
    match stage {
        0 => TopicProgress::Todo,
        1 => TopicProgress::Learning,
        _ => TopicProgress::Known,
    }
}

fn capstone_milestone() -> String {
    stable_id("milestone:m4-capstone")
}

struct CapRow {
    id: String,
    title: String,
    seeded: bool,
    untouched: bool,
    deleted: bool,
}

fn capstone_rows(conn: &Connection) -> AppResult<Vec<CapRow>> {
    let mut st = conn.prepare(
        "SELECT id, title, slug IS NOT NULL, stage = 0 AND evidence = '' AND notes = '' AND mistakes = ''
                AND example = '' AND links IN ('', '[]') AND checklist NOT LIKE '%true%',
                deleted_at IS NOT NULL
         FROM learning_items WHERE kind = 'capstone' ORDER BY ord, created_at",
    )?;
    let rows = st.query_map([], |r| {
        Ok(CapRow { id: r.get(0)?, title: r.get(1)?, seeded: r.get(2)?, untouched: r.get(3)?, deleted: r.get(4)? })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// (capstone block, block capstone time is taken from) among the night blocks.
fn night_blocks(conn: &Connection) -> AppResult<(Option<ScheduleBlock>, Option<ScheduleBlock>)> {
    let blocks = prefs::blocks(conn)?;
    let night = |cat: &str| blocks.iter().find(|b| b.slot == Slot::Night && b.category == cat).cloned();
    Ok((night("capstone"), night("focus").or_else(|| night("alternate")).or_else(|| night("java"))))
}

pub fn view(conn: &Connection, today: NaiveDate) -> AppResult<StudySetupView> {
    let groups: HashMap<String, String> = {
        let mut st = conn.prepare("SELECT id, title FROM milestones")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    let java_topics = learning::list(conn, &[ItemKind::Java], today)?
        .into_iter()
        .map(|i| TopicState {
            group: i.milestone_id.as_ref().and_then(|m| groups.get(m)).cloned().unwrap_or_else(|| "Your topics".into()),
            id: i.id,
            title: i.title,
            state: topic_progress(i.stage),
        })
        .collect();
    let rows = capstone_rows(conn)?;
    let (cap, focus) = night_blocks(conn)?;
    Ok(StudySetupView {
        setup: load(conn)?,
        capstone_features: rows.iter().filter(|r| !r.deleted).map(|r| r.title.clone()).collect(),
        suggested_capstone_features: rows.iter().filter(|r| r.seeded).map(|r| r.title.clone()).collect(),
        capstone_night_minutes: cap.as_ref().map_or(0, |b| b.minutes),
        night_focus_minutes: focus.map_or(0, |b| b.minutes),
        java_topics,
    })
}

fn apply_topics(tx: &Transaction, changes: &[TopicChange], today: NaiveDate) -> AppResult<()> {
    for c in changes {
        let item = learning::get(tx, &c.id, today)?;
        if item.kind != ItemKind::Java || topic_progress(item.stage) == c.state {
            continue;
        }
        // "Known" = practised (the Java target level); evidence is only required above it.
        let stage = match c.state {
            TopicProgress::Todo => 0,
            TopicProgress::Learning => 1,
            TopicProgress::Known => 3,
        };
        learning::update(tx, &c.id, &ItemPatch { stage: Some(stage), ..Default::default() }, today)?;
    }
    Ok(())
}

/// Makes the capstone item list match the chosen project. Items with recorded work are never
/// removed; untouched ones that no longer belong are tombstoned (and come back if re-chosen).
fn apply_capstone(tx: &Transaction, s: &StudySetup, features: &[String], today: NaiveDate) -> AppResult<()> {
    let rows = capstone_rows(tx)?;
    let wanted: Vec<String> = match s.capstone_status {
        CapstoneStatus::Undecided => return Ok(()),
        CapstoneStatus::Suggested => rows.iter().filter(|r| r.seeded).map(|r| r.title.clone()).collect(),
        CapstoneStatus::Custom => features.to_vec(),
    };
    let key = |t: &str| t.trim().to_lowercase();
    let mut seen = std::collections::HashSet::new();
    for (ord, title) in wanted.iter().enumerate() {
        if !seen.insert(key(title)) {
            continue;
        }
        let ord = 4000 + ord as i32;
        match rows.iter().find(|r| key(&r.title) == key(title)) {
            Some(r) if r.deleted => store::restore(tx, "learning_items", &r.id, fields! {"ord" => ord})?,
            Some(r) => {
                store::update(tx, "learning_items", &r.id, fields! {"ord" => ord})?;
            }
            None => {
                let item = learning::create(
                    tx,
                    &NewItem {
                        kind: ItemKind::Capstone,
                        milestone_id: Some(capstone_milestone()),
                        title: title.trim().to_string(),
                        summary: None,
                        practical_task: None,
                    },
                    today,
                )?;
                store::update(tx, "learning_items", &item.id, fields! {"ord" => ord})?;
            }
        }
    }
    for r in rows.iter().filter(|r| !r.deleted && r.untouched && !seen.contains(&key(&r.title))) {
        store::soft_delete(tx, "learning_items", &r.id)?;
    }
    let name = match s.capstone_status {
        CapstoneStatus::Custom => s.capstone_name.trim(),
        _ => SUGGESTED_CAPSTONE,
    };
    tx.execute("UPDATE milestones SET title = ?1 WHERE id = ?2", rusqlite::params![format!("Capstone: {name}"), capstone_milestone()])?;
    Ok(())
}

/// Capstone time comes out of the night focus block, so the night total stays the same.
fn apply_capstone_time(tx: &Transaction, minutes: i32) -> AppResult<()> {
    if !(0..=180).contains(&minutes) || minutes % 5 != 0 {
        return invalid("Capstone time is 0-180 minutes, in steps of 5.");
    }
    let (cap, focus) = night_blocks(tx)?;
    let current = cap.as_ref().map_or(0, |b| b.minutes);
    if current == minutes {
        return Ok(());
    }
    if let Some(f) = &focus {
        let left = f.minutes - (minutes - current);
        if left < 10 {
            return invalid(format!(
                "Your night \"{}\" block has {} minutes; it can give at most {} to the capstone. Change the schedule in Settings to add more night time.",
                f.title,
                f.minutes,
                f.minutes - 10 + current
            ));
        }
        prefs::save_block(tx, &ScheduleBlockInput {
            id: Some(f.id.clone()), slot: f.slot, category: f.category.clone(), title: f.title.clone(), minutes: left,
        })?;
    }
    match (cap, minutes) {
        (Some(b), 0) => prefs::delete_block(tx, &b.id)?,
        (Some(b), m) => {
            prefs::save_block(tx, &ScheduleBlockInput { id: Some(b.id), slot: Slot::Night, category: "capstone".into(), title: b.title, minutes: m })?;
        }
        (None, m) => {
            prefs::save_block(tx, &ScheduleBlockInput {
                id: None, slot: Slot::Night, category: "capstone".into(), title: "Capstone project".into(), minutes: m,
            })?;
        }
    }
    Ok(())
}

pub fn apply(tx: &Transaction, input: &StudySetupInput, today: NaiveDate) -> AppResult<StudySetupView> {
    let mut s = input.setup.clone();
    s.dsa_source = s.dsa_source.trim().chars().take(80).collect();
    if s.dsa_source.is_empty() {
        s.dsa_source = StudySetup::default().dsa_source;
    }
    s.dsa_position = s.dsa_position.trim().chars().take(200).collect();
    s.capstone_name = s.capstone_name.trim().chars().take(80).collect();
    s.capstone_summary = s.capstone_summary.trim().chars().take(400).collect();
    s.capstone_stack = s.capstone_stack.trim().chars().take(120).collect();
    let features: Vec<String> = input
        .capstone_features
        .iter()
        .map(|f| f.trim().chars().take(120).collect::<String>())
        .filter(|f| !f.is_empty())
        .collect();
    if s.capstone_status == CapstoneStatus::Custom {
        if s.capstone_name.is_empty() {
            return invalid("Give your capstone project a name.");
        }
        if features.is_empty() {
            return invalid("List at least one capstone feature, one per line.");
        }
        if features.len() > 30 {
            return invalid("Keep the capstone to 30 features or fewer.");
        }
    }
    s.completed = true;
    save(tx, &s)?;
    apply_topics(tx, &input.java_topics, today)?;
    apply_capstone(tx, &s, &features, today)?;
    apply_capstone_time(tx, input.capstone_night_minutes)?;
    planner::replan(tx, today)?;
    view(tx, today)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::services::tasks;
    use crate::util::parse_date;

    fn input(db: &Db, day: NaiveDate) -> StudySetupInput {
        let v = db.read(|c| view(c, day)).unwrap();
        StudySetupInput {
            setup: v.setup,
            java_topics: vec![],
            capstone_features: vec![],
            capstone_night_minutes: v.capstone_night_minutes,
        }
    }

    #[test]
    fn custom_capstone_replaces_untouched_features_and_gets_night_time() {
        let db = Db::open_in_memory().unwrap();
        crate::services::planner::use_classic_blocks(&db);
        let day = parse_date("2026-12-07").unwrap();
        db.tx(|tx| planner::ensure_today(tx, day).map(|_| ())).unwrap();
        let mut i = input(&db, day);
        i.setup.capstone_status = CapstoneStatus::Custom;
        i.setup.capstone_name = "URL shortener".into();
        i.capstone_features = vec!["Create short link".into(), " ".into(), "Redirect with analytics".into()];
        i.capstone_night_minutes = 30;
        let v = db.tx(|tx| apply(tx, &i, day)).unwrap();
        assert_eq!(v.capstone_features, vec!["Create short link", "Redirect with analytics"]);
        assert_eq!(v.capstone_night_minutes, 30);
        assert_eq!(v.night_focus_minutes, 15, "taken from the 45-minute night block");
        let list = db.read(|c| tasks::for_date(c, day)).unwrap();
        assert_eq!(list.iter().map(|t| t.estimated_minutes).sum::<i32>(), 120, "day total unchanged");
        assert!(list.iter().any(|t| t.title.starts_with("Capstone: Create short link")), "{:?}", list.iter().map(|t| &t.title).collect::<Vec<_>>());

        // Back to the suggested project: seeded features return, untouched custom ones go.
        i.setup.capstone_status = CapstoneStatus::Suggested;
        i.capstone_night_minutes = 0;
        let v = db.tx(|tx| apply(tx, &i, day)).unwrap();
        assert_eq!(v.capstone_features.len(), 12);
        assert_eq!(v.night_focus_minutes, 45);
    }

    #[test]
    fn known_topics_skip_ahead_and_custom_capstone_needs_a_name() {
        let db = Db::open_in_memory().unwrap();
        crate::services::planner::use_classic_blocks(&db);
        let day = parse_date("2026-12-07").unwrap();
        let v = db.read(|c| view(c, day)).unwrap();
        let mut i = input(&db, day);
        i.java_topics = v.java_topics.iter().take(2).map(|t| TopicChange { id: t.id.clone(), state: TopicProgress::Known }).collect();
        db.tx(|tx| apply(tx, &i, day)).unwrap();
        let list = db.read(|c| tasks::for_date(c, day)).unwrap();
        let third = &v.java_topics[2].title;
        assert!(list.iter().any(|t| t.title == format!("Java: {third}")), "{:?}", list.iter().map(|t| &t.title).collect::<Vec<_>>());
        i.setup.capstone_status = CapstoneStatus::Custom;
        assert!(db.tx(|tx| apply(tx, &i, day)).is_err());
    }
}
