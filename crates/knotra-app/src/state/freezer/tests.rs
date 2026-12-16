use super::*;
use knotra_vcs::ProjectId;

fn make_ids(n: usize) -> Vec<ProjectId> {
    (0..n).map(|_| ProjectId::new()).collect()
}

#[test]
fn all_selected_by_default() {
    let ids = make_ids(3);
    let mut state = FreezerState::default();
    state.init_selection(&ids);
    assert_eq!(state.selected_ids().len(), 3);
}

#[test]
fn deselect_one() {
    let ids = make_ids(3);
    let mut state = FreezerState::default();
    state.init_selection(&ids);
    state.project_selection.insert(ids[1].clone(), false);
    assert_eq!(state.selected_ids().len(), 2);
    assert_eq!(state.project_selection.get(&ids[1]), Some(&false));
}

#[test]
fn valid_freeze_name_accepted() {
    let state = FreezerState {
        freeze_name: "v1.2.3".to_owned(),
        ..Default::default()
    };
    assert!(state.freeze_name_is_valid());
}

#[test]
fn empty_freeze_name_rejected() {
    let state = FreezerState::default();
    assert!(!state.freeze_name_is_valid());
}

#[test]
fn freeze_name_with_space_rejected() {
    let state = FreezerState {
        freeze_name: "v1 2 3".to_owned(),
        ..Default::default()
    };
    assert!(!state.freeze_name_is_valid());
}

#[test]
fn stale_selection_entries_pruned_on_init() {
    let ids = make_ids(3);
    let mut state = FreezerState::default();
    state.init_selection(&ids);

    // Now "reinitialise" with only the first two projects.
    state.init_selection(&ids[..2]);
    assert_eq!(state.project_selection.len(), 2);
    assert!(!state.project_selection.contains_key(&ids[2]));
}
