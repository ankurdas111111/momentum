//! Evidence ladders. Every tracker maps its own stages onto one shared evidence scale so analytics
//! can separate exposure from understanding, assisted work, independent work and explanation.

use crate::models::{ChecklistDef, ItemKind, LadderInfo, StageInfo};

/// Shared evidence scale (index = level).
pub const LEVELS: &[&str] = &[
    "None",
    "Exposure",
    "Understanding",
    "Assisted implementation",
    "Independent implementation",
    "Independent explanation",
];

/// Level from which a stage requires written evidence (a note, link or example).
pub const EVIDENCE_REQUIRED_FROM: i32 = 4;

const GENERIC: &[(&str, i32)] = &[
    ("Not started", 0),
    ("Exposure", 1),
    ("Understood", 2),
    ("Practised with help", 3),
    ("Implemented independently", 4),
    ("Can explain independently", 5),
];
const LLD: &[(&str, i32)] = &[
    ("Not started", 0),
    ("Read", 1),
    ("Designed with assistance", 2),
    ("Implemented with assistance", 3),
    ("Independently implemented", 4),
    ("Independently explained", 5),
];
const SPRING: &[(&str, i32)] = &[
    ("Not started", 0),
    ("Learning", 1),
    ("Implemented with assistance", 3),
    ("Implemented independently", 4),
    ("Tested", 4),
    ("Can explain in an interview", 5),
];
const CAPSTONE: &[(&str, i32)] = &[
    ("Not started", 0),
    ("Requirements written", 1),
    ("Designed", 2),
    ("Implemented with help", 3),
    ("Implemented and tested", 4),
    ("Can explain in an interview", 5),
];

pub const DSA_MASTERY: &[&str] = &[
    "Not attempted",
    "Attempted independently",
    "Solved with hints",
    "Solution understood",
    "Re-solved independently",
    "Can explain independently",
];

const LLD_CHECKLIST: &[(&str, &str)] = &[
    ("requirements", "Requirements gathering"),
    ("entities", "Entity identification"),
    ("classes", "Class design"),
    ("relationships", "Relationships"),
    ("interfaces", "Interfaces"),
    ("patterns", "Design patterns"),
    ("solid", "SOLID principles"),
    ("edge_cases", "Edge cases"),
    ("implementation", "Implementation"),
    ("testing", "Testing"),
    ("explanation", "Independent explanation"),
];
const CAPSTONE_CHECKLIST: &[(&str, &str)] = &[
    ("requirements", "Requirements"),
    ("design", "Design"),
    ("implementation", "Implementation"),
    ("tests", "Test coverage"),
    ("edge_cases", "Edge cases"),
    ("evidence", "Completion evidence"),
    ("explanation", "Interview explanation"),
];

pub fn stages(kind: ItemKind) -> &'static [(&'static str, i32)] {
    match kind {
        ItemKind::Lld => LLD,
        ItemKind::Spring => SPRING,
        ItemKind::Capstone => CAPSTONE,
        ItemKind::Java | ItemKind::Backend | ItemKind::Interview => GENERIC,
    }
}

pub fn checklist(kind: ItemKind) -> &'static [(&'static str, &'static str)] {
    match kind {
        ItemKind::Lld => LLD_CHECKLIST,
        ItemKind::Capstone => CAPSTONE_CHECKLIST,
        _ => &[],
    }
}

pub fn level(kind: ItemKind, stage: i32) -> i32 {
    stages(kind).get(stage.clamp(0, 5) as usize).map(|s| s.1).unwrap_or(0)
}

pub fn stage_label(kind: ItemKind, stage: i32) -> &'static str {
    stages(kind).get(stage.clamp(0, 5) as usize).map(|s| s.0).unwrap_or("Not started")
}

pub fn all_ladders() -> Vec<LadderInfo> {
    [ItemKind::Java, ItemKind::Lld, ItemKind::Spring, ItemKind::Backend, ItemKind::Capstone, ItemKind::Interview]
        .into_iter()
        .map(|kind| LadderInfo {
            kind,
            stages: stages(kind)
                .iter()
                .enumerate()
                .map(|(i, (label, level))| StageInfo { index: i as i32, label: label.to_string(), level: *level })
                .collect(),
            checklist: checklist(kind)
                .iter()
                .map(|(key, label)| ChecklistDef { key: key.to_string(), label: label.to_string() })
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ladder_has_six_monotonic_stages() {
        for l in all_ladders() {
            assert_eq!(l.stages.len(), 6, "{:?}", l.kind);
            let levels: Vec<i32> = l.stages.iter().map(|s| s.level).collect();
            assert!(levels.windows(2).all(|w| w[0] <= w[1]), "{:?} not monotonic", l.kind);
            assert_eq!(*levels.last().unwrap(), 5);
        }
    }

    #[test]
    fn spring_tested_counts_as_independent() {
        assert_eq!(stage_label(ItemKind::Spring, 4), "Tested");
        assert_eq!(level(ItemKind::Spring, 4), 4);
    }
}
