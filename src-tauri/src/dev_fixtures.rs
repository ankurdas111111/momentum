//! Writes realistic UI fixtures (real service output over a sample week of study) to
//! src/dev/fixtures.json, for reviewing the webview in a browser with mocked IPC.
//! Run: `MOMENTUM_WRITE_FIXTURES=1 cargo test --lib dev_fixtures`.

#[cfg(test)]
mod tests {
    use chrono::{Duration, Local, TimeZone, Utc};
    use serde_json::json;

    use crate::db::Db;
    use crate::models::*;
    use crate::services::*;
    use crate::util::{add_days, date_str, parse_date};

    #[test]
    fn dev_fixtures() {
        if std::env::var("MOMENTUM_WRITE_FIXTURES").is_err() {
            return;
        }
        let db = Db::open_in_memory().unwrap();
        let today = parse_date("2026-12-09").unwrap(); // a Wednesday
        let dev = "device-1";

        // The bundled sample plan: committed, public, and enough tracks for Analytics and My plan. (A personal
        // plan file is local only, so compiling it in broke CI and copied private text into the fixtures.)
        db.tx(|tx| plan_steps::import(tx, plan_steps::SAMPLE_CSV, add_days(today, -12)).map(|_| ())).unwrap();

        // Two weeks of history: most days studied, a two-day gap, then a comeback.
        for back in (1..=12).rev() {
            let day = add_days(today, -back);
            if back == 6 || back == 5 {
                db.tx(|tx| planner::ensure_plan(tx, day, None).map(|_| ())).unwrap();
                continue;
            }
            db.tx(|tx| planner::ensure_today(tx, day).map(|_| ())).unwrap();
            let list = db.read(|c| tasks::for_date(c, day)).unwrap();
            for (i, t) in list.iter().enumerate().take(if back % 3 == 0 { 2 } else { 4 }) {
                let start = Utc.from_utc_datetime(&day.and_hms_opt(15, 0, 0).unwrap()) + Duration::minutes(i as i64 * 60);
                db.tx(|tx| sessions::start(tx, dev, &t.id, day, start).map(|_| ())).unwrap();
                db.tx(|tx| {
                    tasks::complete(
                        tx,
                        dev,
                        &CompleteTaskInput {
                            task_id: t.id.clone(),
                            evidence: format!("Worked through: {}", t.title),
                            manual_minutes: 0,
                            // Plan steps: DSA moves on every third day, Java every other day.
                            topic_outcome: t.plan_step_id.as_ref().map(|_| if (t.category == TaskCategory::Dsa && back % 3 != 0) || (t.category == TaskCategory::Java && back % 2 == 1) { TopicOutcome::Continue } else { TopicOutcome::MoveOn }),
                            dsa_position: None,
                            start_next: None,
                        },
                        day,
                        start + Duration::minutes(t.estimated_minutes as i64),
                    )
                    .map(|_| ())
                })
                .unwrap();
            }
        }

        // DSA problems with attempt histories.
        let problems = [
            ("Two Sum", "Hashing", Difficulty::Easy, vec![(10, true, 0, false, false, 4), (4, true, 0, false, true, 5)]),
            ("Longest Substring Without Repeating Characters", "Sliding window", Difficulty::Medium, vec![(9, false, 0, false, false, 2), (7, true, 1, false, false, 3)]),
            ("Merge Intervals", "Intervals", Difficulty::Medium, vec![(8, true, 0, false, false, 4)]),
            ("Course Schedule", "Graphs", Difficulty::Medium, vec![(6, false, 0, true, false, 2)]),
            ("Coin Change", "Dynamic programming", Difficulty::Medium, vec![(11, false, 0, true, false, 2), (3, false, 2, false, false, 2)]),
            ("Binary Search", "Binary search", Difficulty::Easy, vec![(12, true, 0, false, false, 5), (2, true, 0, false, false, 5)]),
            ("Kth Largest Element", "Heaps", Difficulty::Medium, vec![]),
        ];
        let mut first_problem = String::new();
        for (title, pattern, diff, attempts) in problems {
            let p = db
                .tx(|tx| dsa::create(tx, &NewProblem { title: title.into(), url: Some("https://leetcode.com/problems/example".into()), platform: Some("LeetCode".into()), pattern: pattern.into(), difficulty: diff, notes: None }, today))
                .unwrap();
            if first_problem.is_empty() {
                first_problem = p.id.clone();
            }
            for (back, solved, hints, viewed, explained, conf) in attempts {
                let a = NewAttempt {
                    problem_id: p.id.clone(),
                    attempted_on: Some(date_str(add_days(today, -back))),
                    minutes: 35,
                    solved,
                    hints_used: hints,
                    solution_viewed: viewed,
                    explained,
                    confidence: conf,
                    mistakes: (!solved).then(|| "Missed the edge case with duplicates".to_string()),
                    insight: Some("Track what you have seen with a map".into()),
                };
                db.tx(|tx| dsa::log_attempt(tx, &a, today).map(|_| ())).unwrap();
            }
        }

        // Learning progress with evidence.
        let mut java_item = String::new();
        for (kind, stage, n) in [(ItemKind::Java, 4, 6), (ItemKind::Java, 2, 9), (ItemKind::Lld, 3, 1), (ItemKind::Spring, 1, 2), (ItemKind::Capstone, 2, 2)] {
            let items = db.read(|c| learning::list(c, &[kind], today)).unwrap();
            for it in items.iter().filter(|i| i.stage == 0).take(n) {
                if java_item.is_empty() && it.kind == ItemKind::Java {
                    java_item = it.id.clone();
                }
                let patch = ItemPatch {
                    stage: Some(stage),
                    understanding: Some(3 + stage % 2),
                    confidence: Some(3),
                    evidence: Some("Wrote it from memory; tests in my practice repo".into()),
                    ..Default::default()
                };
                db.tx(|tx| learning::update(tx, &it.id, &patch, add_days(today, -3)).map(|_| ())).unwrap();
            }
        }

        let now = Local.from_local_datetime(&today.and_hms_opt(21, 20, 0).unwrap()).unwrap();
        let view = db.tx(|tx| today::view(tx, dev, now)).unwrap();
        // Put the next task in focus so the focus bar shows.
        if let Some(next) = view.next_task_id.clone() {
            db.tx(|tx| sessions::start(tx, dev, &next, today, now.with_timezone(&Utc) - Duration::minutes(14)).map(|_| ())).unwrap();
        }
        let view = db.tx(|tx| today::view(tx, dev, now)).unwrap();

        let out = json!({
            "get_today": view,
            "get_roadmap": db.read(|c| roadmap::view(c, today)).unwrap(),
            "items": {
                "java": db.read(|c| learning::list(c, &[ItemKind::Java], today)).unwrap(),
                "lld": db.read(|c| learning::list(c, &[ItemKind::Lld], today)).unwrap(),
                "spring": db.read(|c| learning::list(c, &[ItemKind::Spring], today)).unwrap(),
                "capstone": db.read(|c| learning::list(c, &[ItemKind::Capstone], today)).unwrap(),
                "backend": db.read(|c| learning::list(c, &[ItemKind::Backend], today)).unwrap(),
                "interview": db.read(|c| learning::list(c, &[ItemKind::Interview], today)).unwrap(),
            },
            "get_item": db.read(|c| learning::get(c, &java_item, today)).unwrap(),
            "get_ladders": ladder::all_ladders(),
            "get_dsa": db.read(|c| dsa::overview(c, &DsaFilter::default(), today)).unwrap(),
            "list_attempts": db.read(|c| dsa::attempts(c, &first_problem)).unwrap(),
            "get_analytics": db.read(|c| analytics::compute(c, today, 28)).unwrap(),
            "get_week_review": db.read(|c| review::compute(c, today, today)).unwrap(),
        "get_readiness": db.read(|c| crate::services::readiness::view(c, today)).unwrap(),
            "list_achievements": db.read(|c| achievements::list(c, 50)).unwrap(),
            "get_preferences": db.read(prefs::load).unwrap(),
            "list_blocks": db.read(prefs::blocks).unwrap(),
            "list_carryover": db.read(|c| tasks::carryover(c, today)).unwrap(),
            // Last on purpose: importing the sample plan here leaves the fixtures above unchanged.
            // Same plan everywhere (audit 2026-12-07: Progress used the sample CSV, so numbers disagreed with Analytics).
            "get_progress": db.read(|c| crate::services::progress::compute(c, today)).unwrap(),
            "get_my_plan": db.read(crate::services::plan_steps::view).unwrap(),
        });
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/dev/fixtures.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, serde_json::to_string_pretty(&out).unwrap()).unwrap();
    }
}
