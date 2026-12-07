//! Dependency-aware roadmap. A milestone is met when every item in it reaches the milestone's
//! target evidence level; it is "locked" (recommended later, never blocked) until its
//! dependencies are met.

use std::collections::HashMap;

use chrono::NaiveDate;
use rusqlite::{Connection, Transaction};

use crate::error::AppResult;
use crate::models::*;
use crate::services::{achievements, learning};

struct MilestoneRow {
    id: String,
    phase_id: String,
    phase_title: String,
    title: String,
    summary: String,
    target_level: i32,
}

fn milestone_rows(conn: &Connection) -> AppResult<Vec<MilestoneRow>> {
    let mut st = conn.prepare(
        "SELECT m.id, m.phase_id, p.title, m.title, m.summary, m.target_level
         FROM milestones m JOIN phases p ON p.id = m.phase_id ORDER BY p.ord, m.ord",
    )?;
    let rows = st.query_map([], |r| {
        Ok(MilestoneRow {
            id: r.get(0)?,
            phase_id: r.get(1)?,
            phase_title: r.get(2)?,
            title: r.get(3)?,
            summary: r.get(4)?,
            target_level: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn deps(conn: &Connection) -> AppResult<HashMap<String, Vec<String>>> {
    let mut st = conn.prepare("SELECT milestone_id, depends_on_id FROM milestone_deps")?;
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (m, d) = row?;
        out.entry(m).or_default().push(d);
    }
    Ok(out)
}

/// Milestones in roadmap order, items grouped by milestone id, phase id of each milestone.
pub type RoadmapState = (Vec<MilestoneProgress>, HashMap<String, Vec<LearningItem>>, Vec<String>);

/// Progress for every milestone, in roadmap order, plus the items grouped by milestone.
pub fn progress_all(conn: &Connection, today: NaiveDate) -> AppResult<RoadmapState> {
    let rows = milestone_rows(conn)?;
    let deps = deps(conn)?;
    let mut by_ms: HashMap<String, Vec<LearningItem>> = HashMap::new();
    for item in learning::all(conn, today)? {
        if let Some(m) = &item.milestone_id {
            by_ms.entry(m.clone()).or_default().push(item);
        }
    }
    let mut met: HashMap<String, bool> = HashMap::new();
    let mut base: Vec<(MilestoneProgress, &MilestoneRow)> = Vec::new();
    for row in &rows {
        let items = by_ms.get(&row.id).map(|v| v.as_slice()).unwrap_or(&[]);
        let items_met = items.iter().filter(|i| i.level >= row.target_level).count() as i32;
        let is_met = !items.is_empty() && items_met == items.len() as i32;
        met.insert(row.id.clone(), is_met);
        let started = items.iter().any(|i| i.level > 0);
        base.push((
            MilestoneProgress {
                id: row.id.clone(),
                title: row.title.clone(),
                summary: row.summary.clone(),
                phase_title: row.phase_title.clone(),
                target_level: row.target_level,
                items_total: items.len() as i32,
                items_met,
                status: if is_met {
                    MilestoneStatus::Met
                } else if started {
                    MilestoneStatus::InProgress
                } else {
                    MilestoneStatus::Available
                },
                depends_on: Vec::new(),
            },
            row,
        ));
    }
    let titles: HashMap<String, String> = rows.iter().map(|r| (r.id.clone(), r.title.clone())).collect();
    let phase_ids = rows.iter().map(|r| r.phase_id.clone()).collect();
    let out = base
        .into_iter()
        .map(|(mut p, row)| {
            let d = deps.get(&row.id).cloned().unwrap_or_default();
            p.depends_on = d.iter().filter_map(|x| titles.get(x).cloned()).collect();
            let blocked = d.iter().any(|x| !met.get(x).copied().unwrap_or(false));
            if blocked && p.status == MilestoneStatus::Available {
                p.status = MilestoneStatus::Locked;
            }
            p
        })
        .collect();
    Ok((out, by_ms, phase_ids))
}

/// The milestone to work on now: first in roadmap order that is in progress or available.
pub fn current(conn: &Connection, today: NaiveDate) -> AppResult<Option<MilestoneProgress>> {
    let (all, _, _) = progress_all(conn, today)?;
    Ok(all
        .iter()
        .find(|m| m.status == MilestoneStatus::InProgress)
        .or_else(|| all.iter().find(|m| m.status == MilestoneStatus::Available))
        .cloned())
}

pub fn view(conn: &Connection, today: NaiveDate) -> AppResult<Vec<PhaseView>> {
    let (progress, mut items, ms_phase) = progress_all(conn, today)?;
    let current_id = current(conn, today)?.map(|m| m.id);
    let mut st = conn.prepare("SELECT id, title, summary, ord FROM phases ORDER BY ord")?;
    let phases: Vec<(String, String, String, i32)> = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    Ok(phases
        .into_iter()
        .map(|(id, title, summary, ord)| {
            let milestones: Vec<MilestoneView> = progress
                .iter()
                .zip(ms_phase.iter())
                .filter(|(_, pid)| **pid == id)
                .map(|(p, _)| MilestoneView { progress: p.clone(), items: items.remove(&p.id).unwrap_or_default() })
                .collect();
            let is_current = milestones.iter().any(|m| Some(&m.progress.id) == current_id.as_ref());
            PhaseView { id, title, summary, ord, is_current, milestones }
        })
        .collect())
}

pub fn award_if_met(tx: &Transaction, milestone_id: &str, today: NaiveDate) -> AppResult<()> {
    let (all, _, _) = progress_all(tx, today)?;
    if let Some(m) = all.iter().find(|m| m.id == milestone_id && m.status == MilestoneStatus::Met) {
        achievements::award(
            tx,
            &format!("milestone:{}", m.id),
            "milestone",
            &format!("Milestone reached: {}", m.title),
            &format!("All {} items at the target evidence level.", m.items_total),
            today,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::util::parse_date;

    #[test]
    fn dependencies_lock_until_met() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-05").unwrap();
        let (all, _, _) = db.read(|c| progress_all(c, today)).unwrap();
        let first = &all[0];
        assert_eq!(first.status, MilestoneStatus::Available);
        let core = all.iter().find(|m| m.title.starts_with("Collections")).unwrap();
        assert_eq!(core.status, MilestoneStatus::Locked);
        assert_eq!(db.read(|c| current(c, today)).unwrap().unwrap().id, first.id);
    }
}
