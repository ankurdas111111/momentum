use rusqlite::{params, Connection, Transaction};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::db::{kv_get, kv_set, KvTable};
use crate::error::{invalid, AppError, AppResult};
use crate::fields;
use crate::models::*;
use crate::store;
use crate::util::{new_id, parse_hhmm};

fn get<T: DeserializeOwned>(conn: &Connection, key: &str) -> AppResult<T> {
    let raw = kv_get(conn, KvTable::Preferences, key)?
        .ok_or_else(|| AppError::NotFound(format!("preference {key}")))?;
    Ok(serde_json::from_str(&raw)?)
}

fn set<T: Serialize>(conn: &Connection, key: &str, v: &T) -> AppResult<()> {
    kv_set(conn, KvTable::Preferences, key, &serde_json::to_string(v)?)
}

pub fn load(conn: &Connection) -> AppResult<Preferences> {
    Ok(Preferences {
        profile: get(conn, "profile")?,
        capacity: get(conn, "capacity")?,
        default_mode: get(conn, "defaultMode")?,
        reminders: get(conn, "reminders")?,
        theme: get(conn, "theme")?,
        close_to_tray: get(conn, "closeToTray")?,
        celebrations: get_or(conn, "celebrations", true)?,
        // Owner asked for text 2px bigger by default (2026-12-07).
        text_bump: get_or(conn, "textBump", 2)?,
        font: get_or(conn, "font", "system".to_string())?,
        day_end: day_end(conn)?,
        off_day: get_or(conn, "offDay", "sun".to_string())?,
        plan_style: plan_style(conn)?,
        sync: get(conn, "sync")?,
    })
}

/// "HH:MM" when the study day ends; also updates the process-wide day boundary.
pub fn day_end(conn: &Connection) -> AppResult<String> {
    let v: String = get_or(conn, "dayEnd", "05:00".to_string())?;
    if let Some(m) = parse_hhmm(&v).filter(|m| *m <= 6 * 60) {
        crate::util::set_day_end(m as i64);
    }
    Ok(v)
}

fn weekday_of(s: &str) -> Option<chrono::Weekday> {
    s.parse::<chrono::Weekday>().ok()
}

/// "menu" (pick a track when you sit down) or "schedule" (fixed cards per block). Decision 0001: menu by default.
pub fn plan_style(conn: &Connection) -> AppResult<String> {
    get_or(conn, "planStyle", "menu".to_string())
}

pub fn is_menu(conn: &Connection) -> AppResult<bool> {
    Ok(plan_style(conn)? == "menu")
}

/// The weekly day off, if one is set.
pub fn off_weekday(conn: &Connection) -> AppResult<Option<chrono::Weekday>> {
    let v: String = get_or(conn, "offDay", "sun".to_string())?;
    Ok(weekday_of(&v))
}

/// For preferences added after the first release: a missing key means the default.
fn get_or<T: DeserializeOwned>(conn: &Connection, key: &str, default: T) -> AppResult<T> {
    match kv_get(conn, KvTable::Preferences, key)? {
        Some(raw) => Ok(serde_json::from_str(&raw)?),
        None => Ok(default),
    }
}

pub fn save(conn: &Connection, p: &Preferences) -> AppResult<()> {
    validate(p)?;
    set(conn, "profile", &p.profile)?;
    set(conn, "capacity", &p.capacity)?;
    set(conn, "defaultMode", &p.default_mode)?;
    set(conn, "reminders", &p.reminders)?;
    set(conn, "theme", &p.theme)?;
    set(conn, "closeToTray", &p.close_to_tray)?;
    set(conn, "celebrations", &p.celebrations)?;
    set(conn, "textBump", &p.text_bump)?;
    set(conn, "font", &p.font)?;
    set(conn, "dayEnd", &p.day_end)?;
    set(conn, "offDay", &p.off_day)?;
    set(conn, "planStyle", &p.plan_style)?;
    if let Some(m) = parse_hhmm(&p.day_end) {
        crate::util::set_day_end(m as i64);
    }
    let mut sync = p.sync.clone();
    sync.url = sync.url.trim().trim_end_matches('/').to_string();
    sync.publishable_key = sync.publishable_key.trim().to_string();
    set(conn, "sync", &sync)
}

pub fn validate(p: &Preferences) -> AppResult<()> {
    let c = &p.capacity;
    if !(10..=600).contains(&c.reduced) || !(5..=240).contains(&c.minimum) || c.minimum > c.reduced {
        return invalid("A Light day must be 10-600 minutes, the minimum 5-240 and not above a Light day.");
    }
    if !(c.reduced..=720).contains(&c.normal) {
        return invalid("A Steady day must be at least a Light day and at most 720 minutes.");
    }
    if ![-1, 0, 2, 4].contains(&p.text_bump) {
        return invalid("Text size must be Smaller, Default, Large or Larger.");
    }
    if !["system", "rounded", "serif"].contains(&p.font.as_str()) {
        return invalid("Font must be System, Rounded or Serif.");
    }
    if !parse_hhmm(&p.day_end).is_some_and(|m| m <= 6 * 60) {
        return invalid("Your day can end between 00:00 and 06:00.");
    }
    if !["menu", "schedule"].contains(&p.plan_style.as_str()) {
        return invalid("Today can be a menu or a fixed schedule.");
    }
    if !p.off_day.is_empty() && weekday_of(&p.off_day).is_none() {
        return invalid("Choose a weekday or no day off.");
    }
    let r = &p.reminders;
    for (label, t) in [
        ("workday start", &r.workday_start),
        ("workday end", &r.workday_end),
        ("night start", &r.night_start),
        ("night end", &r.night_end),
        ("quiet hours start", &r.quiet_start),
        ("quiet hours end", &r.quiet_end),
    ] {
        if parse_hhmm(t).is_none() {
            return invalid(format!("{label} must be a time like 21:00"));
        }
    }
    if !(30..=480).contains(&r.workday_interval_minutes) {
        return invalid("Workday reminder interval must be 30-480 minutes.");
    }
    if r.workdays.iter().any(|d| !(1..=7).contains(d)) {
        return invalid("Workdays must be 1 (Mon) to 7 (Sun).");
    }
    let url = p.sync.url.trim();
    // Plain http only for exactly localhost / 127.0.0.1 (review 2026-12-08: "http://localhost.evil.com" passed).
    let local_http = ["http://localhost", "http://127.0.0.1"].iter().any(|pre| {
        url.strip_prefix(pre).is_some_and(|rest| rest.is_empty() || rest.starts_with(':') || rest.starts_with('/'))
    });
    if !url.is_empty() && !url.starts_with("https://") && !local_http {
        return invalid("Supabase URL must use https:// (http is allowed only for localhost).");
    }
    Ok(())
}

// ---------- schedule template ----------

pub fn blocks(conn: &Connection) -> AppResult<Vec<ScheduleBlock>> {
    let mut st = conn.prepare(
        "SELECT id, slot, category, title, minutes, ord FROM schedule_blocks
         WHERE deleted_at IS NULL ORDER BY CASE slot WHEN 'workday' THEN 0 ELSE 1 END, ord",
    )?;
    let rows = st.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, slot, category, title, minutes, ord) = row?;
        out.push(ScheduleBlock { id, slot: Slot::parse(&slot)?, category, title, minutes, ord });
    }
    Ok(out)
}

/// Moves an untouched earlier default schedule to the current default. Blocks are matched by slot and
/// category so their ids (and today's tasks) carry over; the rest are removed. Custom schedules are left alone.
pub fn upgrade_default_blocks(tx: &Transaction) -> AppResult<bool> {
    use crate::db::seed::{DEFAULT_BLOCKS, PREVIOUS_DEFAULT_BLOCKS};
    let live = blocks(tx)?;
    let is_old_default = PREVIOUS_DEFAULT_BLOCKS.iter().any(|old| {
        live.len() == old.len()
            && live.iter().zip(old.iter()).all(|(b, (slot, cat, title, min))| {
                b.slot.as_str() == *slot && b.category == *cat && b.title == *title && b.minutes == *min
            })
    });
    if !is_old_default {
        return Ok(false);
    }
    // Same slot and category first (for every block), then an unused block of the slot takes the new
    // category, else a new block is added (the new template can have more blocks than the old one).
    let mut chosen: Vec<Option<String>> = vec![None; DEFAULT_BLOCKS.len()];
    for (i, (slot, cat, _, _)) in DEFAULT_BLOCKS.iter().enumerate() {
        chosen[i] = live
            .iter()
            .find(|b| b.slot.as_str() == *slot && b.category == *cat && !chosen.contains(&Some(b.id.clone())))
            .map(|b| b.id.clone());
    }
    for (i, (slot, _, _, _)) in DEFAULT_BLOCKS.iter().enumerate() {
        if chosen[i].is_none() {
            chosen[i] = live
                .iter()
                .find(|b| b.slot.as_str() == *slot && !chosen.contains(&Some(b.id.clone())))
                .map(|b| b.id.clone());
        }
    }
    let mut kept = Vec::new();
    for (i, ((slot, cat, title, min), id)) in DEFAULT_BLOCKS.iter().zip(chosen).enumerate() {
        let id = match id {
            Some(id) => {
                store::update(tx, "schedule_blocks", &id, fields! {"category" => *cat, "title" => *title, "minutes" => *min, "ord" => i as i32})?;
                id
            }
            None => {
                let id = new_id();
                store::insert(tx, "schedule_blocks", &id, fields! {
                    "slot" => *slot, "category" => *cat, "title" => *title, "minutes" => *min, "ord" => i as i32
                })?;
                id
            }
        };
        kept.push(id);
    }
    for b in live.iter().filter(|b| !kept.contains(&b.id)) {
        store::soft_delete(tx, "schedule_blocks", &b.id)?;
    }
    Ok(true)
}

/// Moves an untouched earlier default day size (Normal 150 min, Low 60, minimum 25) to the current default
/// Normal (2 h). A capacity the user changed is left alone.
pub fn upgrade_default_capacity(tx: &Transaction) -> AppResult<bool> {
    use crate::db::seed::{DEFAULT_NORMAL_MINUTES, PREVIOUS_NORMAL_MINUTES};
    let mut c = capacity(tx)?;
    if !(c.normal == PREVIOUS_NORMAL_MINUTES && c.reduced == 60 && c.minimum == 25) {
        return Ok(false);
    }
    c.normal = DEFAULT_NORMAL_MINUTES;
    set(tx, "capacity", &c)?;
    Ok(true)
}

pub const BLOCK_CATEGORIES: &[&str] =
    &["java", "dsa", "lld", "focus", "alternate", "spring", "backend", "capstone", "interview", "review", "applications"];

pub fn save_block(tx: &Transaction, b: &ScheduleBlockInput) -> AppResult<String> {
    if b.slot == Slot::Any {
        return invalid("A schedule block belongs to the workday or the night.");
    }
    if !BLOCK_CATEGORIES.contains(&b.category.as_str()) {
        return invalid(format!("Unknown block category {}", b.category));
    }
    if !(5..=240).contains(&b.minutes) {
        return invalid("A block is 5-240 minutes.");
    }
    let title = b.title.trim();
    if title.is_empty() {
        return invalid("Give the block a title.");
    }
    match &b.id {
        Some(id) => {
            store::update(tx, "schedule_blocks", id, fields! {
                "slot" => b.slot.as_str(), "category" => b.category, "title" => title, "minutes" => b.minutes
            })?;
            Ok(id.clone())
        }
        None => {
            let id = new_id();
            let ord: i32 = tx.query_row(
                "SELECT COALESCE(MAX(ord), -1) + 1 FROM schedule_blocks WHERE deleted_at IS NULL",
                [],
                |r| r.get(0),
            )?;
            store::insert(tx, "schedule_blocks", &id, fields! {
                "slot" => b.slot.as_str(), "category" => b.category, "title" => title,
                "minutes" => b.minutes, "ord" => ord
            })?;
            Ok(id)
        }
    }
}

pub fn delete_block(tx: &Transaction, id: &str) -> AppResult<()> {
    let remaining: i64 = tx.query_row(
        "SELECT COUNT(*) FROM schedule_blocks WHERE deleted_at IS NULL AND id != ?1",
        params![id],
        |r| r.get(0),
    )?;
    if remaining == 0 {
        return invalid("Keep at least one block in the schedule.");
    }
    store::soft_delete(tx, "schedule_blocks", id)
}

pub fn reorder_blocks(tx: &Transaction, ids: &[String]) -> AppResult<()> {
    for (i, id) in ids.iter().enumerate() {
        store::update(tx, "schedule_blocks", id, fields! {"ord" => i as i32})?;
    }
    Ok(())
}

/// Minutes a mode asks for. Full = the schedule template's total.
pub fn capacity_for(conn: &Connection, mode: StudyMode) -> AppResult<i32> {
    let cap: Capacity = get(conn, "capacity")?;
    Ok(match mode {
        StudyMode::Full => cap.normal,
        StudyMode::Reduced => cap.reduced,
        StudyMode::Minimum => cap.minimum,
    })
}

pub fn capacity(conn: &Connection) -> AppResult<Capacity> {
    get(conn, "capacity")
}

pub fn reminders(conn: &Connection) -> AppResult<ReminderPrefs> {
    get(conn, "reminders")
}

pub fn default_mode(conn: &Connection) -> AppResult<StudyMode> {
    get(conn, "defaultMode")
}

pub fn sync_config(conn: &Connection) -> AppResult<SyncConfig> {
    get(conn, "sync")
}

pub fn close_to_tray(conn: &Connection) -> AppResult<bool> {
    get(conn, "closeToTray")
}

pub fn device_id(conn: &Connection) -> AppResult<String> {
    if let Some(id) = kv_get(conn, KvTable::Meta, "device_id")? {
        return Ok(id);
    }
    let id = uuid::Uuid::new_v4().to_string();
    kv_set(conn, KvTable::Meta, "device_id", &id)?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    #[test]
    fn defaults_load_and_validate() {
        let db = Db::open_in_memory().unwrap();
        let p = db.read(load).unwrap();
        assert_eq!(p.capacity.minimum, 25);
        assert_eq!(p.day_end, "05:00", "the day ends at 5 AM by default");
        assert_eq!((p.text_bump, p.font.as_str()), (2, "system"));
        assert_eq!(db.read(|c| capacity_for(c, StudyMode::Full)).unwrap(), 120);
        assert_eq!(db.read(|c| capacity_for(c, StudyMode::Reduced)).unwrap(), 60);
        db.read(|c| save(c, &p)).unwrap();
    }

    #[test]
    fn rejects_insecure_sync_url_and_bad_times() {
        let db = Db::open_in_memory().unwrap();
        let mut p = db.read(load).unwrap();
        p.sync.url = "http://example.supabase.co".into();
        assert!(db.read(|c| save(c, &p)).is_err());
        p.sync.url = "https://abc.supabase.co/".into();
        p.reminders.night_start = "25:00".into();
        assert!(db.read(|c| save(c, &p)).is_err());
        p.reminders.night_start = "21:00".into();
        p.sync.url = "http://localhost.evil.example".into();
        assert!(db.read(|c| save(c, &p)).is_err(), "look-alike host");
        p.sync.url = "http://127.0.0.1.evil.example/".into();
        assert!(db.read(|c| save(c, &p)).is_err());
        p.sync.url = "http://localhost:54321".into();
        assert!(db.read(|c| save(c, &p)).is_ok(), "a real local Supabase");
    }

    #[test]
    fn an_untouched_old_day_size_becomes_two_hours_and_a_custom_one_stays() {
        let db = Db::open_in_memory().unwrap();
        db.tx(|tx| set(tx, "capacity", &Capacity { reduced: 60, minimum: 25, normal: 150 })).unwrap();
        assert!(db.tx(upgrade_default_capacity).unwrap());
        assert_eq!(db.read(capacity).unwrap().normal, 120);
        db.tx(|tx| set(tx, "capacity", &Capacity { reduced: 60, minimum: 25, normal: 180 })).unwrap();
        assert!(!db.tx(upgrade_default_capacity).unwrap(), "a custom Normal day is left alone");
        assert_eq!(db.read(capacity).unwrap().normal, 180);
    }
}
