//! Java concepts, LLD exercises, Spring topics, backend topics, capstone features and interview
//! areas share one table and one set of rules: stages map to evidence levels, independent stages
//! need written evidence, every level change is recorded in progress history.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use rusqlite::{params, Connection, Row, Transaction};
use serde_json::Value;

use crate::error::{invalid, AppError, AppResult};
use crate::models::*;
use crate::services::{achievements, ladder, revision, roadmap};
use crate::store::{self, Fields};
use crate::util::{add_days, date_str, new_id, parse_date};

const COLS: &str = "id, kind, milestone_id, title, summary, practical_task, stage, understanding, confidence,
  checklist, evidence, notes, mistakes, example, links, related_item_id, next_review_on, last_reviewed_on, slug";

fn map_row(r: &Row, today: NaiveDate) -> rusqlite::Result<LearningItem> {
    let kind_s: String = r.get(1)?;
    let kind = ItemKind::parse(&kind_s).unwrap_or(ItemKind::Java);
    let stage: i32 = r.get(6)?;
    let checklist_raw: String = r.get(9)?;
    let done: BTreeMap<String, bool> = serde_json::from_str(&checklist_raw).unwrap_or_default();
    let links_raw: String = r.get(14)?;
    let next_review_on: Option<String> = r.get(16)?;
    let slug: Option<String> = r.get(18)?;
    Ok(LearningItem {
        id: r.get(0)?,
        kind,
        milestone_id: r.get(2)?,
        title: r.get(3)?,
        summary: r.get(4)?,
        practical_task: r.get(5)?,
        stage,
        stage_label: ladder::stage_label(kind, stage).to_string(),
        level: ladder::level(kind, stage),
        understanding: r.get(7)?,
        confidence: r.get(8)?,
        checklist: ladder::checklist(kind)
            .iter()
            .map(|(key, label)| ChecklistEntry {
                key: key.to_string(),
                label: label.to_string(),
                done: done.get(*key).copied().unwrap_or(false),
            })
            .collect(),
        evidence: r.get(10)?,
        notes: r.get(11)?,
        mistakes: r.get(12)?,
        example: r.get(13)?,
        links: serde_json::from_str(&links_raw).unwrap_or_default(),
        related_item_id: r.get(15)?,
        review_due: next_review_on.as_deref().and_then(parse_date).is_some_and(|d| d <= today),
        next_review_on,
        last_reviewed_on: r.get(17)?,
        custom: slug.is_none(),
    })
}

pub fn list(conn: &Connection, kinds: &[ItemKind], today: NaiveDate) -> AppResult<Vec<LearningItem>> {
    let kinds: Vec<&str> = kinds.iter().map(|k| k.as_str()).collect();
    let placeholders = (1..=kinds.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(",");
    let sql = format!(
        "SELECT {COLS} FROM learning_items WHERE deleted_at IS NULL AND kind IN ({placeholders}) ORDER BY ord, created_at"
    );
    let mut st = conn.prepare(&sql)?;
    let rows = st.query_map(rusqlite::params_from_iter(kinds), |r| map_row(r, today))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn all(conn: &Connection, today: NaiveDate) -> AppResult<Vec<LearningItem>> {
    list(conn, ItemKind::ALL, today)
}

pub fn get(conn: &Connection, id: &str, today: NaiveDate) -> AppResult<LearningItem> {
    conn.query_row(
        &format!("SELECT {COLS} FROM learning_items WHERE id = ?1 AND deleted_at IS NULL"),
        [id],
        |r| map_row(r, today),
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => AppError::NotFound("item".into()),
        e => e.into(),
    })
}

fn rating(name: &str, v: Option<i32>) -> AppResult<()> {
    match v {
        Some(x) if !(1..=5).contains(&x) => invalid(format!("{name} is rated 1 to 5")),
        _ => Ok(()),
    }
}

pub fn update(tx: &Transaction, id: &str, p: &ItemPatch, today: NaiveDate) -> AppResult<LearningItem> {
    let before = get(tx, id, today)?;
    let mut f = Fields::new();
    if let Some(t) = &p.title {
        if t.trim().is_empty() {
            return invalid("Title cannot be empty.");
        }
        f.insert("title".into(), Value::from(t.trim()));
    }
    for (key, v) in [
        ("summary", &p.summary),
        ("practical_task", &p.practical_task),
        ("evidence", &p.evidence),
        ("notes", &p.notes),
        ("mistakes", &p.mistakes),
        ("example", &p.example),
    ] {
        if let Some(v) = v {
            f.insert(key.into(), Value::from(v.as_str()));
        }
    }
    rating("Understanding", p.understanding)?;
    rating("Confidence", p.confidence)?;
    if let Some(u) = p.understanding {
        f.insert("understanding".into(), Value::from(u));
    }
    if let Some(c) = p.confidence {
        f.insert("confidence".into(), Value::from(c));
    }
    if let Some(entries) = &p.checklist {
        let allowed = ladder::checklist(before.kind);
        let mut map = serde_json::Map::new();
        for e in entries {
            if !allowed.iter().any(|(k, _)| *k == e.key) {
                return invalid(format!("Unknown checklist step {}", e.key));
            }
            map.insert(e.key.clone(), Value::Bool(e.done));
        }
        f.insert("checklist".into(), Value::from(Value::Object(map).to_string()));
    }
    if let Some(links) = &p.links {
        for l in links {
            if l.url.trim().is_empty() && l.label.trim().is_empty() {
                return invalid("A link needs a label or a URL.");
            }
            if !["note", "code", "github", "test", "feature", "other"].contains(&l.kind.as_str()) {
                return invalid(format!("Unknown link kind {}", l.kind));
            }
        }
        f.insert("links".into(), Value::from(serde_json::to_string(links)?));
    }
    if let Some(rel) = &p.related_item_id {
        f.insert("related_item_id".into(), if rel.is_empty() { Value::Null } else { Value::from(rel.as_str()) });
    }
    let mut new_level = before.level;
    if let Some(stage) = p.stage {
        if !(0..=5).contains(&stage) {
            return invalid("Unknown stage.");
        }
        new_level = ladder::level(before.kind, stage);
        let evidence = p.evidence.as_deref().unwrap_or(&before.evidence);
        let example = p.example.as_deref().unwrap_or(&before.example);
        let has_links = p.links.as_ref().map(|l| !l.is_empty()).unwrap_or(!before.links.is_empty());
        if new_level >= ladder::EVIDENCE_REQUIRED_FROM
            && new_level > before.level
            && evidence.trim().is_empty()
            && example.trim().is_empty()
            && !has_links
        {
            return invalid(format!(
                "\"{}\" needs evidence. Add what you built or explained (a note, a link or an example) first.",
                ladder::stage_label(before.kind, stage)
            ));
        }
        f.insert("stage".into(), Value::from(stage));
        if new_level >= 2 && before.next_review_on.is_none() {
            f.insert("next_review_on".into(), Value::from(date_str(add_days(today, 3))));
            f.insert("review_interval_days".into(), Value::from(3));
        }
    }
    store::update(tx, "learning_items", id, f)?;
    if new_level != before.level {
        record_progress(tx, "learning_items", id, before.kind.as_str(), before.level, new_level, today)?;
        if new_level > before.level && new_level >= 4 {
            let (key, verb) = if new_level == 5 { ("L5", "Explained") } else { ("L4", "Did it independently") };
            achievements::award(
                tx,
                &format!("item:{id}:{key}"),
                "independent",
                &format!("{verb}: {}", before.title),
                "Recorded with evidence.",
                today,
            )?;
        }
        if let Some(mid) = &before.milestone_id {
            roadmap::award_if_met(tx, mid, today)?;
        }
    }
    get(tx, id, today)
}

pub fn mark_reviewed(tx: &Transaction, id: &str, confidence: i32, today: NaiveDate) -> AppResult<LearningItem> {
    rating("Confidence", Some(confidence))?;
    let prev: Option<i32> = tx.query_row(
        "SELECT review_interval_days FROM learning_items WHERE id = ?1",
        [id],
        |r| r.get(0),
    )?;
    let interval = revision::item_review_interval(confidence, prev);
    store::update(tx, "learning_items", id, crate::fields! {
        "confidence" => confidence,
        "last_reviewed_on" => date_str(today),
        "next_review_on" => date_str(add_days(today, interval as i64)),
        "review_interval_days" => interval
    })?;
    get(tx, id, today)
}

pub fn create(tx: &Transaction, n: &NewItem, today: NaiveDate) -> AppResult<LearningItem> {
    let title = n.title.trim();
    if title.is_empty() {
        return invalid("Give the item a title.");
    }
    let id = new_id();
    let ord: i32 = tx.query_row(
        "SELECT COALESCE(MAX(ord), 0) + 1 FROM learning_items WHERE kind = ?1",
        [n.kind.as_str()],
        |r| r.get(0),
    )?;
    store::insert(tx, "learning_items", &id, crate::fields! {
        "kind" => n.kind.as_str(),
        "milestone_id" => n.milestone_id,
        "title" => title,
        "summary" => n.summary.clone().unwrap_or_default(),
        "practical_task" => n.practical_task.clone().unwrap_or_default(),
        "ord" => ord,
        "stage" => 0,
        "checklist" => "{}",
        "links" => "[]",
        "evidence" => "", "notes" => "", "mistakes" => "", "example" => ""
    })?;
    get(tx, &id, today)
}

pub fn delete(tx: &Transaction, id: &str) -> AppResult<()> {
    let slug: Option<String> = tx.query_row("SELECT slug FROM learning_items WHERE id = ?1", [id], |r| r.get(0))?;
    if slug.is_some() {
        return invalid("Curriculum items can't be deleted. Leave them at Not started if they don't apply.");
    }
    store::soft_delete(tx, "learning_items", id)
}

pub fn record_progress(
    tx: &Transaction,
    entity: &str,
    entity_id: &str,
    area: &str,
    from: i32,
    to: i32,
    on: NaiveDate,
) -> AppResult<()> {
    store::insert(tx, "progress_events", &new_id(), crate::fields! {
        "occurred_on" => date_str(on), "entity" => entity, "entity_id" => entity_id,
        "area" => area, "from_level" => from, "to_level" => to
    })
}

/// Items with a revision due on or before `day`.
pub fn due_count(conn: &Connection, day: NaiveDate) -> AppResult<i32> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM learning_items WHERE deleted_at IS NULL AND next_review_on <= ?1",
        params![date_str(day)],
        |r| r.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::util::parse_date;

    fn first_item(db: &Db, kind: &str) -> String {
        db.read(|c| {
            Ok(c.query_row("SELECT id FROM learning_items WHERE kind = ?1 ORDER BY ord LIMIT 1", [kind], |r| r.get(0))?)
        })
        .unwrap()
    }

    #[test]
    fn independent_stage_requires_evidence() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-05").unwrap();
        let id = first_item(&db, "lld");
        let p = ItemPatch { stage: Some(4), ..Default::default() };
        let err = db.tx(|tx| update(tx, &id, &p, today)).unwrap_err();
        assert!(matches!(err, AppError::Validation(_)));
        let p = ItemPatch { stage: Some(4), evidence: Some("github.com/me/parking-lot".into()), ..Default::default() };
        let item = db.tx(|tx| update(tx, &id, &p, today)).unwrap();
        assert_eq!(item.level, 4);
        assert_eq!(item.next_review_on.as_deref(), Some("2026-12-08"));
        let (events, achievements): (i64, i64) = db
            .read(|c| {
                Ok((
                    c.query_row("SELECT COUNT(*) FROM progress_events", [], |r| r.get(0))?,
                    c.query_row("SELECT COUNT(*) FROM achievements", [], |r| r.get(0))?,
                ))
            })
            .unwrap();
        assert_eq!((events, achievements), (1, 1));
    }

    #[test]
    fn checklist_rejects_unknown_steps_and_saves_known_ones() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-05").unwrap();
        let id = first_item(&db, "lld");
        let bad = ItemPatch {
            checklist: Some(vec![ChecklistEntry { key: "nope".into(), label: String::new(), done: true }]),
            ..Default::default()
        };
        assert!(db.tx(|tx| update(tx, &id, &bad, today)).is_err());
        let good = ItemPatch {
            checklist: Some(vec![ChecklistEntry { key: "entities".into(), label: String::new(), done: true }]),
            ..Default::default()
        };
        let item = db.tx(|tx| update(tx, &id, &good, today)).unwrap();
        assert!(item.checklist.iter().find(|c| c.key == "entities").unwrap().done);
        assert_eq!(item.checklist.len(), 11);
    }

    #[test]
    fn seed_items_cannot_be_deleted() {
        let db = Db::open_in_memory().unwrap();
        let id = first_item(&db, "java");
        assert!(db.tx(|tx| delete(tx, &id)).is_err());
    }
}
