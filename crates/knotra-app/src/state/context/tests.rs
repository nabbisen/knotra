use super::*;
use knotra_vcs::{ContextCandidate, ContextList, ContextTarget, ProjectId, VcsKind};

fn make_list(candidates: Vec<(&str, &str, bool)>) -> ContextList {
    ContextList {
        project_id: ProjectId::new(),
        vcs_kind: VcsKind::Git,
        candidates: candidates
            .into_iter()
            .map(|(label, target, is_current)| ContextCandidate {
                label: label.to_owned(),
                target: ContextTarget::GitLocalBranch {
                    name: target.to_owned(),
                },
                is_current,
            })
            .collect(),
        warning: None,
    }
}

#[test]
fn filter_candidates_empty_search_returns_all() {
    let list = make_list(vec![
        ("main", "main", true),
        ("feature", "feature", false),
        ("hotfix", "hotfix", false),
    ]);
    let id = list.project_id.clone();
    let state = ContextOpsState {
        phase: ContextPhase::BrowsingList {
            project_id: id,
            list,
            search: String::new(),
        },
        ..Default::default()
    };
    assert_eq!(state.filtered_candidates().len(), 3);
}

#[test]
fn filter_candidates_by_search_text() {
    let list = make_list(vec![
        ("main", "main", true),
        ("feature/x", "feature/x", false),
        ("feature/y", "feature/y", false),
    ]);
    let id = list.project_id.clone();
    let state = ContextOpsState {
        phase: ContextPhase::BrowsingList {
            project_id: id,
            list,
            search: "feature".to_owned(),
        },
        ..Default::default()
    };
    assert_eq!(state.filtered_candidates().len(), 2);
}

#[test]
fn filter_candidates_case_insensitive() {
    let list = make_list(vec![("Main", "Main", true), ("Feature", "Feature", false)]);
    let id = list.project_id.clone();
    let state = ContextOpsState {
        phase: ContextPhase::BrowsingList {
            project_id: id,
            list,
            search: "main".to_owned(),
        },
        ..Default::default()
    };
    assert_eq!(state.filtered_candidates().len(), 1);
}

#[test]
fn idle_phase_returns_no_candidates() {
    let state = ContextOpsState::default();
    assert!(state.filtered_candidates().is_empty());
}
