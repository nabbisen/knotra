use super::*;
use knotra_vcs::{
    Project, ProjectConflictDetail, Workspace,
    model::status::{ConflictStatus, RemoteStatus, RepositoryIdentity, WorkingTreeStatus},
};

use crate::state::conflict_ops::ConflictPhase;

fn state_with_project() -> (AppState, Project) {
    let project = Project::new("svc", "/tmp");
    let mut state = AppState::new(crate::config::AppConfig::default());
    let mut workspace = Workspace::new("Demo");
    workspace.projects.push(project.clone());
    state.all_workspaces = vec![workspace];
    state.active_workspace_idx = 0;
    state.workspace = state.all_workspaces.first().cloned();
    (state, project)
}

fn status_for(project_id: knotra_vcs::ProjectId) -> knotra_vcs::ProjectStatus {
    knotra_vcs::ProjectStatus {
        project_id,
        identity: RepositoryIdentity {
            path: "/tmp".into(),
            vcs_kind: knotra_vcs::VcsKind::Git,
        },
        context: None,
        remote: RemoteStatus::default(),
        working_tree: WorkingTreeStatus::default(),
        conflict: ConflictStatus::default(),
        refreshed_at: jiff::Timestamp::now(),
        read_error: None,
    }
}

fn detail_for(project: &Project) -> ProjectConflictDetail {
    ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: Vec::new(),
        read_error: None,
    }
}

/// RFC-089 Amendment A3 D10: a project's status being refreshed while
/// Resolve is Browsing it must dispatch a real re-read — the old list
/// stays on screen meanwhile, so the phase itself does not change here.
#[test]
fn refreshing_the_browsed_project_dispatches_a_reread_and_leaves_the_old_list_showing() {
    let (mut state, project) = state_with_project();
    let old_detail = detail_for(&project);
    state.conflict_ops.phase = ConflictPhase::Browsing {
        project_id: project.id.clone(),
        detail: old_detail.clone(),
    };

    let new_status = WorkspaceStatus {
        projects: vec![status_for(project.id.clone())],
        last_refresh: Some(jiff::Timestamp::now()),
    };
    let task = workspace_status_refreshed(&mut state, new_status);

    assert!(
        task.units() > 0,
        "refreshing the browsed project's status must dispatch a conflict re-read"
    );
    match &state.conflict_ops.phase {
        ConflictPhase::Browsing { project_id, detail } => {
            assert_eq!(*project_id, project.id);
            assert_eq!(
                detail.conflicted_files.len(),
                old_detail.conflicted_files.len(),
                "the old list must stay on screen until the re-read answers"
            );
        }
        other => panic!("expected Browsing unchanged, got {other:?}"),
    }
}

/// A status refresh for some *other* project must not disturb the one
/// Resolve is Browsing.
#[test]
fn refreshing_a_different_project_dispatches_no_reread() {
    let (mut state, project) = state_with_project();
    state.conflict_ops.phase = ConflictPhase::Browsing {
        project_id: project.id.clone(),
        detail: detail_for(&project),
    };

    let other_id = knotra_vcs::ProjectId::new();
    let new_status = WorkspaceStatus {
        projects: vec![status_for(other_id)],
        last_refresh: Some(jiff::Timestamp::now()),
    };
    let task = workspace_status_refreshed(&mut state, new_status);

    assert_eq!(
        task.units(),
        0,
        "a status refresh naming a different project must never trigger a conflict re-read"
    );
}

/// With Resolve not Browsing anything (closed, or some other phase), a
/// status refresh never dispatches a conflict re-read.
#[test]
fn a_status_refresh_while_not_browsing_dispatches_no_reread() {
    let (mut state, project) = state_with_project();
    state.conflict_ops.phase = ConflictPhase::Idle;

    let new_status = WorkspaceStatus {
        projects: vec![status_for(project.id.clone())],
        last_refresh: Some(jiff::Timestamp::now()),
    };
    let task = workspace_status_refreshed(&mut state, new_status);

    assert_eq!(task.units(), 0);
}
