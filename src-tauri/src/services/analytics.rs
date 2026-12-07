//! Truthful progress. No single readiness percentage: each area gets a status with the exact rule
//! and the evidence counts behind it.

use chrono::NaiveDate;
use rusqlite::{params, Connection};

use crate::error::AppResult;
use crate::models::*;
use crate::services::{dsa, learning, prefs, today as today_svc};
use crate::util::{add_days, date_str};

pub fn area_label(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Java => "Java",
        ItemKind::Lld => "LLD & machine coding",
        ItemKind::Spring => "Spring Boot",
        ItemKind::Backend => "Backend engineering",
        ItemKind::Capstone => "Capstone",
        ItemKind::Interview => "Interview areas",
    }
}

fn status(ready: bool, building: bool) -> String {
    if ready { "ready" } else if building { "building" } else { "early" }.to_string()
}

pub fn readiness(items: &[LearningItem], problems: &[DsaProblem], patterns: &[PatternStat], backlog: i32) -> Vec<Readiness> {
    let count = |kind: ItemKind, min_level: i32| items.iter().filter(|i| i.kind == kind && i.level >= min_level).count() as i32;
    let total = |kind: ItemKind| items.iter().filter(|i| i.kind == kind).count() as i32;
    let core_patterns = patterns.iter().take(14).filter(|p| p.resolved >= 2).count() as i32;
    let resolved = problems.iter().filter(|p| p.mastery >= 4).count() as i32;
    let explained = problems.iter().filter(|p| p.mastery >= 5).count() as i32;
    let mut out = vec![Readiness {
        area: "DSA (C++)".into(),
        status: status(core_patterns >= 10 && backlog <= 10, core_patterns >= 4),
        headline: format!("{core_patterns} of 14 core patterns have 2+ problems re-solved independently"),
        rule: "Ready: at least 10 of 14 core patterns with 2+ independent re-solves and no more than 10 overdue revisions. Building: at least 4 patterns.".into(),
        evidence: vec![
            format!("{resolved} problems re-solved independently, {explained} explained"),
            format!("{} problems tracked", problems.len()),
            format!("{backlog} revisions due"),
        ],
    }];
    let (lld_impl, lld_expl, lld_total) = (count(ItemKind::Lld, 4), count(ItemKind::Lld, 5), total(ItemKind::Lld));
    out.push(Readiness {
        area: "LLD & machine coding".into(),
        status: status(lld_impl >= 5 && lld_expl >= 3, lld_impl >= 2),
        headline: format!("{lld_impl} of {lld_total} exercises implemented independently"),
        rule: "Ready: 5+ exercises implemented independently and 3+ explained without help. Building: 2+ independent implementations.".into(),
        evidence: vec![format!("{lld_expl} explained independently")],
    });
    let pct = |n: i32, d: i32| if d == 0 { 0.0 } else { n as f64 / d as f64 };
    for (kind, min_level, ready_share, building_share, what) in [
        (ItemKind::Java, 3, 0.8, 0.4, "practised with help or better"),
        (ItemKind::Spring, 4, 0.75, 0.3, "implemented independently"),
        (ItemKind::Backend, 4, 0.7, 0.3, "applied independently"),
        (ItemKind::Capstone, 4, 0.8, 0.3, "implemented and tested"),
        (ItemKind::Interview, 4, 0.8, 0.3, "performed unaided"),
    ] {
        let (n, d) = (count(kind, min_level), total(kind));
        let explained = count(kind, 5);
        out.push(Readiness {
            area: area_label(kind).into(),
            status: status(pct(n, d) >= ready_share, pct(n, d) >= building_share),
            headline: format!("{n} of {d} {what}"),
            rule: format!(
                "Ready: {:.0}% of items {what} (stage evidence required from \"independent\" upward). Building: {:.0}%.",
                ready_share * 100.0,
                building_share * 100.0
            ),
            evidence: vec![format!("{explained} can be explained independently")],
        });
    }
    out
}

pub fn evidence_by_area(items: &[LearningItem]) -> Vec<AreaEvidence> {
    ItemKind::ALL
        .iter()
        .map(|kind| {
            let mut levels = vec![0; 6];
            for i in items.iter().filter(|i| i.kind == *kind) {
                levels[i.level.clamp(0, 5) as usize] += 1;
            }
            AreaEvidence {
                area: kind.as_str().into(),
                label: area_label(*kind).into(),
                total: levels.iter().sum(),
                levels,
            }
        })
        .collect()
}

pub fn compute(conn: &Connection, today: NaiveDate, range_days: i32) -> AppResult<Analytics> {
    let range_days = range_days.clamp(7, 180);
    let from = add_days(today, -(range_days as i64 - 1));
    let minimum = prefs::capacity(conn)?.minimum;
    let days = today_svc::days(conn, from, today, today, minimum)?;
    let past: Vec<&DayStat> = days.iter().filter(|d| !d.is_today).collect();
    let missed = |d: &DayStat| d.capacity_minutes.unwrap_or(0) > 0 && d.minutes == 0;
    let recoveries = days.windows(2).filter(|w| missed(&w[0]) && w[1].minutes > 0).count() as i32;
    let (sessions_completed, sessions_abandoned): (i32, i32) = conn.query_row(
        "SELECT COALESCE(SUM(state = 'completed'), 0), COALESCE(SUM(state = 'abandoned'), 0) FROM study_sessions
         WHERE deleted_at IS NULL AND session_date BETWEEN ?1 AND ?2",
        params![date_str(from), date_str(today)],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let independent_attempts: i32 = conn.query_row(
        "SELECT (SELECT COUNT(*) FROM dsa_attempts WHERE deleted_at IS NULL AND solved = 1 AND hints_used = 0
                   AND solution_viewed = 0 AND attempted_on BETWEEN ?1 AND ?2)
              + (SELECT COUNT(*) FROM progress_events WHERE deleted_at IS NULL AND to_level >= 4 AND to_level > from_level
                   AND entity = 'learning_items' AND occurred_on BETWEEN ?1 AND ?2)",
        params![date_str(from), date_str(today)],
        |r| r.get(0),
    )?;
    let items = learning::all(conn, today)?;
    let ov = dsa::overview(conn, &DsaFilter::default(), today)?;
    let backlog = ov.due_count + learning::due_count(conn, today)?;
    let mut dsa_mastery = vec![0; 6];
    for p in &ov.problems {
        dsa_mastery[p.mastery.clamp(0, 5) as usize] += 1;
    }
    let mut weak_areas: Vec<String> = ov
        .patterns
        .iter()
        .filter(|p| p.weak)
        .map(|p| format!("{} (average mastery {:.1} of 5)", p.pattern, p.avg_mastery))
        .collect();
    let overdue_items = items.iter().filter(|i| i.review_due).count();
    if overdue_items > 0 {
        weak_areas.push(format!("{overdue_items} roadmap items due for revision"));
    }
    let (tracks, track_days) = crate::services::plan_insights::compute(conn, today, from)?;
    Ok(Analytics {
        tracks,
        track_days,
        // Same days on both sides of "studied of planned": everything up to and including today.
        planned_minutes: days.iter().filter(|d| !d.is_future).filter_map(|d| d.capacity_minutes).sum(),
        completed_minutes: days.iter().map(|d| d.minutes).sum(),
        active_days: days.iter().filter(|d| d.minutes > 0).count() as i32,
        missed_days: past.iter().filter(|d| missed(d)).count() as i32,
        recoveries,
        sessions_completed,
        sessions_abandoned,
        independent_attempts,
        evidence: evidence_by_area(&items),
        readiness: readiness(&items, &ov.problems, &ov.patterns, backlog),
        dsa_mastery,
        dsa_patterns: ov.patterns,
        revision_backlog: backlog,
        weak_areas,
        days,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::util::parse_date;

    #[test]
    fn fresh_install_reports_early_everywhere_without_fake_progress() {
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-05").unwrap();
        let a = db.read(|c| compute(c, today, 28)).unwrap();
        assert_eq!(a.days.len(), 28);
        assert_eq!(a.completed_minutes, 0);
        assert!(a.readiness.iter().all(|r| r.status == "early"));
        assert!(a.readiness.iter().all(|r| !r.rule.is_empty()));
        let java = a.evidence.iter().find(|e| e.area == "java").unwrap();
        assert_eq!(java.levels[0], java.total);
    }
}
