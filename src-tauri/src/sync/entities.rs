//! Which tables sync and which of their columns travel. Anything not listed is a local-only cache
//! (for example dsa_problems.mastery, recomputed from attempts on every device).

pub struct EntitySpec {
    pub name: &'static str,
    pub fields: &'static [&'static str],
}

pub const ENTITIES: &[EntitySpec] = &[
    EntitySpec {
        name: "learning_items",
        fields: &[
            "kind", "milestone_id", "slug", "title", "summary", "practical_task", "ord", "stage",
            "understanding", "confidence", "checklist", "evidence", "notes", "mistakes", "example",
            "links", "related_item_id", "next_review_on", "review_interval_days", "last_reviewed_on",
            "created_at",
        ],
    },
    EntitySpec {
        name: "dsa_problems",
        fields: &["title", "url", "platform", "pattern", "difficulty", "key_insight", "notes", "created_at"],
    },
    EntitySpec {
        name: "dsa_attempts",
        fields: &[
            "problem_id", "attempted_on", "minutes", "solved", "hints_used", "solution_viewed",
            "explained", "confidence", "mistakes", "insight", "created_at",
        ],
    },
    EntitySpec {
        name: "schedule_blocks",
        fields: &["slot", "category", "title", "minutes", "ord", "created_at"],
    },
    EntitySpec {
        name: "daily_plans",
        fields: &["plan_date", "mode", "capacity_minutes", "note", "created_at"],
    },
    EntitySpec {
        name: "tasks",
        fields: &[
            "title", "description", "category", "estimated_minutes", "priority", "milestone_id",
            "learning_item_id", "dsa_problem_id", "plan_date", "slot", "ord", "status", "source",
            "evidence", "manual_minutes", "completed_at", "created_at",
        ],
    },
    EntitySpec {
        name: "study_sessions",
        fields: &[
            "task_id", "device_id", "session_date", "state", "planned_minutes",
            "accumulated_seconds", "resumed_at", "started_at", "ended_at", "created_at",
        ],
    },
    EntitySpec {
        name: "progress_events",
        fields: &["occurred_on", "entity", "entity_id", "area", "from_level", "to_level", "created_at"],
    },
    EntitySpec {
        name: "achievements",
        fields: &["kind", "title", "detail", "earned_on", "created_at"],
    },
    EntitySpec {
        name: "weekly_reviews",
        fields: &["week_start", "went_well", "was_hard", "next_focus", "created_at"],
    },
];

pub fn spec(name: &str) -> Option<&'static EntitySpec> {
    ENTITIES.iter().find(|e| e.name == name)
}
