//! RFC-084 §3's detail-panel and Resolve rows.
//!
//! RFC-089 Amendment A1 §4: `detail-panel-open-over-history` and
//! `detail-panel-open-over-settings` are gone — D9's own
//! `go_to_screen` now closes the details panel on every real screen
//! change, so a details panel open over History or Settings is a state
//! no user can reach any more, not one this catalogue draws.

use crate::state::conflict_ops::ConflictPhase;
use crate::state::detail_panel::RecentCommitsPhase;
use crate::state::{ActiveModal, AppState, LoadPhase};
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

fn resolve_browsing_with_kind(
    vcs_kind: VcsKind,
    name: &'static str,
    file_count: usize,
) -> AppState {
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
    let conflicted_files: Vec<ConflictedFile> = if file_count == 1 {
        vec![ConflictedFile {
            path: "src/lib.rs".to_owned(),
            marker: ConflictMarker::BothModified,
        }]
    } else {
        (0..file_count)
            .map(|i| ConflictedFile {
                path: format!("src/module_{i}/file_{i}.rs"),
                marker: ConflictMarker::BothModified,
            })
            .collect()
    };
    state.conflict_ops.phase = ConflictPhase::Browsing {
        project_id: project_id.clone(),
        detail: ProjectConflictDetail {
            project_id,
            project_name: name.to_owned(),
            conflicted_files,
            read_error: None,
        },
    };
    state
}

fn resolve_browsing_git() -> AppState {
    resolve_browsing_with_kind(VcsKind::Git, "svc", 1)
}

/// RFC-090 §4/D4: a second file with a space in its name — the shown
/// "Or run this in a terminal:" command (`knotra_vcs::jj_resolve_file_command`,
/// RFC-089 Amendment A4 §2: renamed from "Finish with:", D13) quotes the
/// whole `root-file:"<path>"` argument whenever the path itself needs it,
/// exactly as a space does; this fixture draws that quoted form instead of
/// only the single-word path every other Resolve fixture uses.
fn resolve_browsing_jujutsu() -> AppState {
    let mut state = resolve_browsing_with_kind(VcsKind::Jujutsu, "svc", 1);
    if let ConflictPhase::Browsing { detail, .. } = &mut state.conflict_ops.phase {
        detail.conflicted_files.push(knotra_vcs::ConflictedFile {
            path: "src/module with space/file.rs".to_owned(),
            marker: knotra_vcs::ConflictMarker::BothModified,
        });
    }
    state
}

/// RFC-089 Amendment A3 D11: the read itself failed — the one state
/// `resolve_browsing_with_kind` never draws, since it always hands back
/// a real `conflicted_files` list.
fn resolve_browsing_read_error_with_kind(vcs_kind: VcsKind, read_error: &str) -> AppState {
    let mut state = resolve_browsing_with_kind(vcs_kind, "svc", 1);
    if let ConflictPhase::Browsing { detail, .. } = &mut state.conflict_ops.phase {
        detail.conflicted_files.clear();
        detail.read_error = Some(read_error.to_owned());
    }
    state
}

fn resolve_browsing_read_error_git() -> AppState {
    resolve_browsing_read_error_with_kind(
        VcsKind::Git,
        "error: unable to read index file\nfatal: index file corrupt",
    )
}

/// RFC-089 Amendment A3 D13: Jujutsu's own extra line ("Resolve needs
/// Jujutsu 0.36 or later.") sits last, after jj's own message here.
fn resolve_browsing_read_error_jujutsu() -> AppState {
    resolve_browsing_read_error_with_kind(
        VcsKind::Jujutsu,
        "Error: Failed to parse template: Keyword \"conflicted_files\" doesn't exist",
    )
}

/// RFC-089 Amendment A3 §1: a Git project's own list, not only Jujutsu's
/// (`resolve-browsing-jujutsu` already drew a non-ASCII path), showing a
/// real Japanese file name exactly as `-z`/NUL-parsing now gives it --
/// never git's own escaped-octal quoting.
fn resolve_browsing_git_japanese_name() -> AppState {
    let mut state = resolve_browsing_with_kind(VcsKind::Git, "svc", 1);
    if let ConflictPhase::Browsing { detail, .. } = &mut state.conflict_ops.phase {
        detail.conflicted_files.push(knotra_vcs::ConflictedFile {
            path: "資料/設計.md".to_owned(),
            marker: knotra_vcs::ConflictMarker::BothModified,
        });
    }
    state
}

/// RFC-084 Amendment A1 §3: nothing left to choose (no conflicted files)
/// with one Git operation still in progress -- `resolve_panel`'s own
/// "Ready to finish" condition (`view/overlays/conflict.rs`), distinct
/// from `resolve-browsing-git`'s unresolved file list.
fn resolve_ready_to_finish() -> AppState {
    let mut state = resolve_browsing_with_kind(VcsKind::Git, "svc", 0);
    let project_id = match &state.active_modal {
        ActiveModal::Resolve(id) => id.clone(),
        other => panic!("resolve_browsing_with_kind set {other:?}, not Resolve"),
    };
    state.conflict_ops.operations.insert(
        project_id,
        vec![knotra_vcs::OperationInProgress::new(
            knotra_vcs::GitOperation::Rebase,
            knotra_vcs::OperationStage::AtStep,
        )],
    );
    state
}

/// RFC-084 Amendment A1 §2: replaces the catalogue's own use of
/// `dialog_footer_guard`'s "conflict resolve, many files (Close)" case,
/// whose project deliberately has neither a `.git` nor a `.jj` marker
/// (that guard's own purpose: the footer with no project kind detected)
/// -- kept there unchanged, filtered out of this catalogue instead
/// ([`crate::tests::screen_catalogue::entry::from_dialog_footer_guard`]),
/// and replaced with this real Git project so the picture shows what a
/// user actually sees: "available for Git projects only" under none of
/// the files.
fn resolve_browsing_many_files_git() -> AppState {
    resolve_browsing_with_kind(VcsKind::Git, "svc", 15)
}

/// RFC-084 Amendment A1 §2: a real, named project in a real workspace --
/// without one, `view/overlays/conflict.rs`'s own `project_name_for`
/// falls back to the bare `ProjectId`'s own `Display` (a raw
/// identifier), which is what every Resolve picture below showed before
/// this fix.
fn resolve_project(name: &str) -> (AppState, knotra_vcs::ProjectId) {
    use knotra_vcs::Workspace;

    let mut state = crate::tests::make_state();
    let project = crate::tests::make_project(name);
    let project_id = project.id.clone();
    let mut workspace = Workspace::new("Main");
    workspace.projects = vec![project];
    crate::tests::install_workspaces(&mut state, vec![workspace], 0);
    (state, project_id)
}

fn resolve_loading() -> AppState {
    let (mut state, project_id) = resolve_project("svc");
    state.active_modal = ActiveModal::Resolve(project_id.clone());
    state.conflict_ops.phase = ConflictPhase::Loading(project_id);
    state
}

fn resolve_operating() -> AppState {
    let (mut state, project_id) = resolve_project("svc");
    state.active_modal = ActiveModal::Resolve(project_id.clone());
    state.conflict_ops.phase = ConflictPhase::Operating {
        project_id,
        action: state.t("plain.resolve.marking").to_owned(),
    };
    state
}

fn resolve_done_stopped(op: knotra_vcs::GitOperation) -> AppState {
    use crate::state::conflict_ops::ConflictOutcome;

    let (mut state, project_id) = resolve_project("svc");
    state.active_modal = ActiveModal::Resolve(project_id.clone());
    state.conflict_ops.phase = ConflictPhase::Done {
        project_id,
        outcome: ConflictOutcome::Stopped(op),
    };
    state
}

fn resolve_done_failed() -> AppState {
    use crate::state::conflict_ops::ConflictOutcome;

    let (mut state, project_id) = resolve_project("svc");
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
        Entry::new("resolve-browsing-git", resolve_browsing_git),
        Entry::new("resolve-browsing-jujutsu", resolve_browsing_jujutsu),
        Entry::new(
            "resolve-browsing-many-files-git",
            resolve_browsing_many_files_git,
        ),
        Entry::new(
            "resolve-browsing-read-error-git",
            resolve_browsing_read_error_git,
        ),
        Entry::new(
            "resolve-browsing-read-error-jujutsu",
            resolve_browsing_read_error_jujutsu,
        ),
        Entry::new(
            "resolve-browsing-git-japanese-name",
            resolve_browsing_git_japanese_name,
        ),
        Entry::new("resolve-ready-to-finish", resolve_ready_to_finish),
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
