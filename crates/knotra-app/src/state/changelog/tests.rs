use super::*;
use knotra_vcs::ProjectId;

#[test]
fn not_ready_without_since_ref() {
    let id = ProjectId::new();
    let mut s = ChangelogState::default();
    s.project_selection.insert(id, true);
    assert!(!s.is_ready_to_collect());
}

#[test]
fn ready_with_since_ref_and_selection() {
    let id = ProjectId::new();
    let mut s = ChangelogState::default();
    s.project_selection.insert(id, true);
    s.since_ref = "v1.0.0".to_owned();
    assert!(s.is_ready_to_collect());
}

#[test]
fn not_ready_when_all_deselected() {
    let id = ProjectId::new();
    let mut s = ChangelogState {
        since_ref: "v1.0.0".to_owned(),
        ..Default::default()
    };
    s.project_selection.insert(id, false);
    assert!(!s.is_ready_to_collect());
}

#[test]
fn begin_collection_sets_latest_request_id() {
    let mut s = ChangelogState::default();
    let first = s.begin_collection();
    let second = s.begin_collection();
    assert_ne!(first, second);
    assert_eq!(s.active_request_id, Some(second));
    assert!(matches!(s.phase, ChangelogPhase::Collecting));
}

#[test]
fn invalidate_collection_clears_active_request_id() {
    let mut s = ChangelogState::default();
    s.begin_collection();
    s.invalidate_collection();
    assert_eq!(s.active_request_id, None);
}
