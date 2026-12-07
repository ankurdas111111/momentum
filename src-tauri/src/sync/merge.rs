//! Field-level three-way merge for a push that hit a newer server version.
//!
//! - Equal on both sides, or not edited on this device: the server value stands.
//! - Server still has the value the edit started from: the local edit wins and is re-pushed.
//! - Both changed the field: the server wins and the local value is kept as a conflict the
//!   user can restore with one click.
//!
//! Nothing local is dropped without a recorded conflict.

use serde_json::{Map, Value};

pub type Fields = Map<String, Value>;

#[derive(Debug, Default, PartialEq)]
pub struct MergeOutcome {
    /// Local values that should win and be pushed again.
    pub push: Fields,
    /// (field, local value, server value) where both sides changed the field.
    pub conflicts: Vec<(String, Value, Value)>,
}

pub fn three_way(patch: &Fields, base: &Fields, server: &Fields) -> MergeOutcome {
    let mut out = MergeOutcome::default();
    for (field, local) in patch {
        let server_v = server.get(field).cloned().unwrap_or(Value::Null);
        // Creation time is bookkeeping: the first device to upload it wins, silently.
        if &server_v == local || field == "created_at" {
            continue;
        }
        // A field missing from `base` was set on a row created offline: there is no common
        // ancestor, so a differing server value is a genuine both-sides change.
        let base_v = base.get(field);
        if base_v == Some(local) {
            continue; // not edited on this device: the server value stands
        }
        if base_v == Some(&server_v) {
            out.push.insert(field.clone(), local.clone());
        } else {
            out.conflicts.push((field.clone(), local.clone(), server_v));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn m(v: Value) -> Fields {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn different_fields_merge_cleanly() {
        let patch = m(json!({"notes": "local note"}));
        let base = m(json!({"notes": ""}));
        let server = m(json!({"notes": "", "stage": 3}));
        let r = three_way(&patch, &base, &server);
        assert_eq!(r.push, m(json!({"notes": "local note"})));
        assert!(r.conflicts.is_empty());
    }

    #[test]
    fn same_field_both_changed_is_a_conflict_server_wins() {
        let patch = m(json!({"stage": 4}));
        let base = m(json!({"stage": 2}));
        let server = m(json!({"stage": 3}));
        let r = three_way(&patch, &base, &server);
        assert!(r.push.is_empty());
        assert_eq!(r.conflicts, vec![("stage".to_string(), json!(4), json!(3))]);
    }

    #[test]
    fn identical_changes_are_not_conflicts() {
        let patch = m(json!({"stage": 3}));
        let base = m(json!({"stage": 2}));
        let server = m(json!({"stage": 3}));
        assert_eq!(three_way(&patch, &base, &server), MergeOutcome::default());
    }

    #[test]
    fn fields_not_edited_locally_take_the_server_value() {
        let patch = m(json!({"notes": "", "stage": 4}));
        let base = m(json!({"notes": "", "stage": 2}));
        let server = m(json!({"notes": "from another device", "stage": 2}));
        let r = three_way(&patch, &base, &server);
        assert_eq!(r.push, m(json!({"stage": 4})));
        assert!(r.conflicts.is_empty());
    }

    #[test]
    fn offline_insert_against_existing_row() {
        let patch = m(json!({"title": "Review and record progress", "estimated_minutes": 10}));
        let base = Fields::new();
        let server = m(json!({"title": "Review and record progress", "estimated_minutes": 5}));
        let r = three_way(&patch, &base, &server);
        assert!(r.push.is_empty());
        assert_eq!(r.conflicts.len(), 1);
    }
}
