//! RFC-084 §3's detail-panel and Resolve rows.

use crate::state::conflict_ops::ConflictPhase;
use crate::state::detail_panel::RecentCommitsPhase;
use crate::state::{ActiveModal, AppState, LoadPhase, Screen};
use crate::tests::screen_catalogue::entry::{Entry, fixed_time};
use knotra_vcs::model::status::VcsKind;

fn detail_panel_project(name: &str) -> (AppState, knotra_vcs::ProjectId) {
    use knotra_vcs::Workspace;

    let mut state = crate::tests::make_state();
    let project = crate::tests::make_project(name);
    let project_id = project.id.clone();
    let mut workspace = Workspace::new("Main");
    workspace.projects = vec![project];
    crate::tests::install_workspaces(&mut state, vec![workspace], 0);
    state.load_phase = LoadPhase::Ready;
    state.detail_panel.open_project_id = Some(project_id.clone());
    (state, project_id)
}

fn detail_panel_healthy() -> AppState {
    use knotra_vcs::{CommitEntry, RecentCommits, WorkspaceStatus};

    let (mut state, project_id) = detail_panel_project("Healthy");
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![crate::tests::make_project_status(
            project_id.clone(),
            Some("origin/main"),
        )],
        last_refresh: Some(fixed_time()),
    });
    state.detail_panel.commits_phase = RecentCommitsPhase::Loaded {
        project_id: project_id.clone(),
        commits: RecentCommits {
            project_id,
            entries: vec![CommitEntry {
                hash: "abc1234".to_owned(),
                subject: "Add the release checklist".to_owned(),
                author: "Maintainer".to_owned(),
                date: fixed_time(),
            }],
            error: None,
        },
    };
    state
}

fn detail_panel_in_trouble() -> AppState {
    use knotra_vcs::WorkspaceStatus;

    let (mut state, project_id) = detail_panel_project("In trouble");
    let mut status = crate::tests::make_project_status(project_id.clone(), Some("origin/main"));
    status.conflict.has_conflict = true;
    status.conflict.conflict_count = Some(2);
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![status],
        last_refresh: Some(fixed_time()),
    });
    state
}

fn detail_panel_loading_commits() -> AppState {
    let (mut state, project_id) = detail_panel_project("Loading");
    state.detail_panel.commits_phase = RecentCommitsPhase::Loading(project_id);
    state
}

fn detail_panel_open_over_history() -> AppState {
    let mut state = detail_panel_healthy();
    state.screen = Screen::History;
    state
}

fn detail_panel_open_over_settings() -> AppState {
    let mut state = detail_panel_healthy();
    state.screen = Screen::Settings;
    state
}

fn resolve_browsing_with_kind(vcs_kind: VcsKind, name: &'static str) -> AppState {
    use knotra_vcs::{
        ConflictMarker, ConflictedFile, Project, ProjectConflictDetail, Workspace, WorkspaceStatus,
    };

    let mut state = crate::tests::make_state();
    let project = Project::new(name, "/tmp/knotra-demo/svc");
    let project_id = project.id.clone();
    let mut workspace = Workspace::new("Main");
    workspace.projects = vec![project];
    state.workspace = Some(workspace);
    let mut status = crate::tests::make_project_status_with_kind(project_id.clone(), vcs_kind);
    status.conflict.has_conflict = true;
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![status],
        last_refresh: Some(fixed_time()),
    });
    state.active_modal = ActiveModal::Resolve(project_id.clone());
    state.conflict_ops.phase = ConflictPhase::Browsing {
        project_id: project_id.clone(),
        detail: ProjectConflictDetail {
            project_id,
            project_name: name.to_owned(),
            conflicted_files: vec![ConflictedFile {
                path: "src/lib.rs".to_owned(),
                marker: ConflictMarker::BothModified,
            }],
            read_error: None,
        },
    };
    state
}

fn resolve_browsing_git() -> AppState {
    resolve_browsing_with_kind(VcsKind::Git, "svc")
}

fn resolve_browsing_jujutsu() -> AppState {
    resolve_browsing_with_kind(VcsKind::Jujutsu, "svc")
}

fn resolve_loading() -> AppState {
    let mut state = crate::tests::make_state();
    let project_id = knotra_vcs::ProjectId::new();
    state.active_modal = ActiveModal::Resolve(project_id.clone());
    state.conflict_ops.phase = ConflictPhase::Loading(project_id);
    state
}

fn resolve_operating() -> AppState {
    let mut state = crate::tests::make_state();
    let project_id = knotra_vcs::ProjectId::new();
    state.active_modal = ActiveModal::Resolve(project_id.clone());
    state.conflict_ops.phase = ConflictPhase::Operating {
        project_id,
        action: "Marking resolved".to_owned(),
    };
    state
}

fn resolve_done_stopped(op: knotra_vcs::GitOperation) -> AppState {
    use crate::state::conflict_ops::ConflictOutcome;

    let mut state = crate::tests::make_state();
    let project_id = knotra_vcs::ProjectId::new();
    state.active_modal = ActiveModal::Resolve(project_id.clone());
    state.conflict_ops.phase = ConflictPhase::Done {
        project_id,
        outcome: ConflictOutcome::Stopped(op),
    };
    state
}

fn resolve_done_failed() -> AppState {
    use crate::state::conflict_ops::ConflictOutcome;

    let mut state = crate::tests::make_state();
    let project_id = knotra_vcs::ProjectId::new();
    state.active_modal = ActiveModal::Resolve(project_id.clone());
    state.conflict_ops.phase = ConflictPhase::Done {
        project_id,
        outcome: ConflictOutcome::Failed {
            message_key: "plain.resolve.failed",
            result: None,
        },
    };
    state
}

pub(in crate::tests::screen_catalogue) fn entries() -> Vec<Entry> {
    vec![
        Entry::new("detail-panel-healthy", detail_panel_healthy),
        Entry::new("detail-panel-in-trouble", detail_panel_in_trouble),
        Entry::new("detail-panel-loading-commits", detail_panel_loading_commits),
        Entry::new(
            "detail-panel-open-over-history",
            detail_panel_open_over_history,
        ),
        Entry::new(
            "detail-panel-open-over-settings",
            detail_panel_open_over_settings,
        ),
        Entry::new("resolve-browsing-git", resolve_browsing_git),
        Entry::new("resolve-browsing-jujutsu", resolve_browsing_jujutsu),
        Entry::new("resolve-loading", resolve_loading),
        Entry::new("resolve-operating", resolve_operating),
        Entry::new("resolve-done-stopped-merge", || {
            resolve_done_stopped(knotra_vcs::GitOperation::Merge)
        }),
        Entry::new("resolve-done-stopped-cherry-pick", || {
            resolve_done_stopped(knotra_vcs::GitOperation::CherryPick)
        }),
        Entry::new("resolve-done-stopped-revert", || {
            resolve_done_stopped(knotra_vcs::GitOperation::Revert)
        }),
        Entry::new("resolve-done-stopped-rebase", || {
            resolve_done_stopped(knotra_vcs::GitOperation::Rebase)
        }),
        Entry::new("resolve-done-stopped-am", || {
            resolve_done_stopped(knotra_vcs::GitOperation::Am)
        }),
        Entry::new("resolve-done-failed", resolve_done_failed),
    ]
}
