use crate::config::AppConfig;
use crate::state::{
    AppState, conflict_ops::ConflictPhase, context::ContextPhase, freezer::FreezerPhase,
    sync::SyncPhase,
};
use crate::view::ids;
use knotra_vcs::model::conflict::{ConflictMarker, ConflictedFile, ProjectConflictDetail};
use knotra_vcs::model::operation::{
    FreezeValidation, FreezeValidationEntry, SmartPullDisposition, SmartPullPlan,
    SmartPullPlanEntry,
};
use knotra_vcs::model::status::{ContextCandidate, ContextList, ContextTarget, VcsKind};
use knotra_vcs::{OperationId, Project, ProjectId, Workspace};

fn base_state() -> AppState {
    AppState::new(AppConfig::default())
}

fn one_project_state() -> (AppState, ProjectId) {
    let mut state = base_state();
    let project = Project::new("Alpha", "/tmp");
    let id = project.id.clone();
    state.workspace = Some(Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    });
    (state, id)
}

/// RFC-077: `conflict_vcs_kind_for_project` prefers `workspace_status`
/// over the on-disk fallback `one_project_state` alone would hit (no
/// real repository at `/tmp`) — set directly, so these tests can ask
/// for `VcsKind::Git` without a real `.git` on disk.
fn one_project_state_with_vcs_kind(vcs_kind: VcsKind) -> (AppState, ProjectId) {
    let (mut state, project_id) = one_project_state();
    state.workspace_status = Some(knotra_vcs::WorkspaceStatus {
        projects: vec![knotra_vcs::ProjectStatus {
            project_id: project_id.clone(),
            identity: knotra_vcs::model::status::RepositoryIdentity {
                path: "/tmp".into(),
                vcs_kind,
            },
            context: None,
            remote: knotra_vcs::model::status::RemoteStatus::default(),
            working_tree: knotra_vcs::model::status::WorkingTreeStatus::default(),
            conflict: knotra_vcs::model::status::ConflictStatus::default(),
            refreshed_at: jiff::Timestamp::now(),
            read_error: None,
        }],
        last_refresh: None,
    });
    (state, project_id)
}

// ---- Get latest safely (smart_pull) --------------------------------

#[test]
fn smart_pull_entry_idle_is_none() {
    let state = base_state();
    assert_eq!(crate::view::overlays::smart_pull_entry_id(&state), None);
}

/// RFC-075 handoff "Get latest opens with focus" §2 (K2): the entry is
/// Cancel, always, while the plan is shown — not the first dirty entry's
/// own disposition toggle (that toggle starts out already-selected and
/// disabled, so focus could never actually reach it). `ExecuteRequested`
/// ("Start getting latest") is never the entry either, for the same
/// reason this rule exists: a control that starts a change is never the
/// entry.
#[test]
fn smart_pull_entry_awaiting_confirm_with_a_choice_is_cancel_never_the_toggle_or_start() {
    let mut state = base_state();
    let dirty = Project::new("Dirty", "/tmp");
    let dirty_id = dirty.id.clone();
    let clean = Project::new("Clean", "/tmp");
    state.sync.phase = SyncPhase::AwaitingConfirm(SmartPullPlan {
        id: OperationId::new(),
        entries: vec![
            SmartPullPlanEntry {
                project_id: clean.id.clone(),
                project_name: clean.name.clone(),
                is_dirty: false,
                has_conflict: false,
                skip_reason: None,
                disposition: SmartPullDisposition::Pull,
            },
            SmartPullPlanEntry {
                project_id: dirty_id.clone(),
                project_name: dirty.name.clone(),
                is_dirty: true,
                has_conflict: false,
                skip_reason: None,
                disposition: SmartPullDisposition::FetchOnly,
            },
        ],
    });

    let entry = crate::view::overlays::smart_pull_entry_id(&state);
    assert_eq!(
        entry,
        Some(ids::smart_pull::cancel()),
        "the entry must be Cancel while the plan is shown, even with a real choice in it — \
         never Dirty's own (already-selected, disabled) toggle"
    );
    assert_ne!(
        entry,
        Some(ids::smart_pull::check_only(&dirty_id)),
        "the first dirty entry's own toggle must never be the entry"
    );
    assert_ne!(
        entry,
        Some(ids::smart_pull::start()),
        "\"Start getting latest\" starts a change and must never be the entry"
    );
}

#[test]
fn smart_pull_entry_awaiting_confirm_with_no_dirty_entries_is_cancel() {
    let mut state = base_state();
    let clean = Project::new("Clean", "/tmp");
    state.sync.phase = SyncPhase::AwaitingConfirm(SmartPullPlan {
        id: OperationId::new(),
        entries: vec![SmartPullPlanEntry {
            project_id: clean.id.clone(),
            project_name: clean.name,
            is_dirty: false,
            has_conflict: false,
            skip_reason: None,
            disposition: SmartPullDisposition::Pull,
        }],
    });
    assert_eq!(
        crate::view::overlays::smart_pull_entry_id(&state),
        Some(ids::smart_pull::cancel())
    );
}

#[test]
fn smart_pull_entry_done_is_close() {
    let mut state = base_state();
    state.sync.phase = SyncPhase::Done(crate::state::sync::SyncResult {
        per_project: Vec::new(),
    });
    assert_eq!(
        crate::view::overlays::smart_pull_entry_id(&state),
        Some(ids::smart_pull::done_close())
    );
}

// ---- Save release point (freezer) -----------------------------------

#[test]
fn freezer_entry_idle_is_the_name_field() {
    let state = base_state();
    assert_eq!(
        crate::view::overlays::freezer_entry_id(&state),
        Some(ids::freezer::release_name())
    );
}

/// Row 4: `ExecuteConfirmed` ("Save release point") is never the
/// entry.
#[test]
fn freezer_entry_validation_ready_never_save() {
    let mut state = base_state();
    state.freezer.phase = FreezerPhase::ValidationReady(FreezeValidation {
        freeze_name: "v1".to_owned(),
        entries: vec![FreezeValidationEntry {
            project_id: ProjectId::new(),
            project_name: "Alpha".to_owned(),
            notes: Vec::new(),
            blockers: Vec::new(),
        }],
    });
    let entry = crate::view::overlays::freezer_entry_id(&state);
    assert_eq!(entry, Some(ids::freezer::cancel()));
    assert_ne!(entry, Some(ids::freezer::save()));
}

#[test]
fn freezer_entry_done_is_close() {
    let mut state = base_state();
    state.freezer.phase = FreezerPhase::Done(knotra_vcs::FreezeResult {
        outcome: knotra_vcs::model::operation::FreezeOutcome::Success,
        freeze_name: "v1".to_owned(),
        project_results: Vec::new(),
    });
    assert_eq!(
        crate::view::overlays::freezer_entry_id(&state),
        Some(ids::freezer::done_close())
    );
}

// ---- Change work area (context_switch) ------------------------------

#[test]
fn context_switch_entry_browsing_list_is_the_search_field() {
    let mut state = base_state();
    state.active_modal = crate::state::ActiveModal::Switch;
    state.context_ops.phase = ContextPhase::BrowsingList {
        project_id: ProjectId::new(),
        list: ContextList::default(),
        search: String::new(),
    };
    assert_eq!(
        crate::view::overlays::context_switch_entry_id(&state),
        Some(ids::context_switch::target())
    );
}

/// Row 4: `SwitchConfirmed` ("Change work area" in the confirmation
/// footer) is never the entry — Cancel is.
#[test]
fn context_switch_entry_confirm_switch_never_confirm() {
    let mut state = base_state();
    state.active_modal = crate::state::ActiveModal::Switch;
    state.context_ops.phase = ContextPhase::ConfirmSwitch {
        project_id: ProjectId::new(),
        project_name: "Alpha".to_owned(),
        target: ContextTarget::GitLocalBranch {
            name: "main".to_owned(),
        },
        target_label: "main".to_owned(),
        is_dirty: false,
        disabled_reason_key: None,
    };
    let entry = crate::view::overlays::context_switch_entry_id(&state);
    assert_eq!(entry, Some(ids::context_switch::cancel()));
    assert_ne!(entry, Some(ids::context_switch::confirm()));
}

#[test]
fn context_switch_candidate_fixture_is_well_formed() {
    // Sanity check for the fixture other tests in this module build —
    // `ContextList`/`ContextCandidate` construction, exercised once
    // here rather than repeated unchecked in every test that needs a
    // candidate.
    let list = ContextList {
        project_id: ProjectId::new(),
        vcs_kind: VcsKind::Git,
        candidates: vec![ContextCandidate {
            label: "main".to_owned(),
            target: ContextTarget::GitLocalBranch {
                name: "main".to_owned(),
            },
            is_current: true,
        }],
        warning: None,
    };
    assert_eq!(list.candidates.len(), 1);
}

// ---- Generate notes (changelog) --------------------------------------

#[test]
fn changelog_entry_idle_is_the_since_field() {
    let state = base_state();
    assert_eq!(
        crate::view::overlays::changelog_entry_id(&state),
        Some(ids::changelog::since())
    );
}

#[test]
fn changelog_entry_ready_is_copy() {
    use crate::state::changelog::ChangelogPhase;
    use knotra_vcs::ChangelogDraft;

    let mut state = base_state();
    state.changelog.phase = ChangelogPhase::Ready(ChangelogDraft {
        release_name: "v1".to_owned(),
        generated_at: jiff::Timestamp::now(),
        projects: Vec::new(),
    });
    assert_eq!(
        crate::view::overlays::changelog_entry_id(&state),
        Some(ids::changelog::copy())
    );
}

// ---- Resolve (conflict) ----------------------------------------------

/// Row 4: `AbortMergeRequested` ("Stop and discard edits") is never the
/// entry — "Keep fixing" is.
#[test]
fn resolve_entry_confirm_stop_never_stop() {
    let (mut state, project_id) = one_project_state();
    state.conflict_ops.phase = ConflictPhase::ConfirmStop {
        project_id: project_id.clone(),
        detail: ProjectConflictDetail {
            project_id: project_id.clone(),
            project_name: "Alpha".to_owned(),
            conflicted_files: Vec::new(),
            read_error: None,
        },
    };
    let entry = crate::view::overlays::conflict_entry_id(&state, &project_id);
    assert_eq!(entry, Some(ids::resolve::keep_fixing()));
    assert_ne!(entry, Some(ids::resolve::stop()));
}

#[test]
fn resolve_entry_browsing_with_files_and_no_tools_configured_is_mark_done() {
    let (mut state, project_id) = one_project_state();
    state.conflict_ops.phase = ConflictPhase::Browsing {
        project_id: project_id.clone(),
        detail: ProjectConflictDetail {
            project_id: project_id.clone(),
            project_name: "Alpha".to_owned(),
            conflicted_files: vec![ConflictedFile {
                path: "src/lib.rs".to_owned(),
                marker: ConflictMarker::BothModified,
            }],
            read_error: None,
        },
    };
    // Git is inferred from the project's own on-disk `.git` marker in
    // production; this harness has no real repository, so
    // `conflict_vcs_kind_for_project` falls through to its own
    // no-evidence `None` arm — confirmed by the next assertion
    // choosing `done_close` instead, documented as the "no evidence"
    // case rather than silently assumed to be Git.
    let entry = crate::view::overlays::conflict_entry_id(&state, &project_id);
    assert_eq!(
        entry,
        Some(ids::resolve::done_close()),
        "with no VCS evidence on disk and neither tool configured, the file list has no \
         reachable control at all, so the entry falls back to Close"
    );
}

fn ready_to_finish_state(
    operations: Vec<knotra_vcs::OperationInProgress>,
) -> (AppState, ProjectId) {
    let (mut state, project_id) = one_project_state_with_vcs_kind(VcsKind::Git);
    state.conflict_ops.phase = ConflictPhase::Browsing {
        project_id: project_id.clone(),
        detail: ProjectConflictDetail {
            project_id: project_id.clone(),
            project_name: "Alpha".to_owned(),
            conflicted_files: Vec::new(),
            read_error: None,
        },
    };
    state
        .conflict_ops
        .operations
        .insert(project_id.clone(), operations);
    (state, project_id)
}

/// RFC-077 D1/D3 (the regression this handoff's
/// Commit 4 exists to fix): nothing left to choose, one operation in
/// progress — `resolve_panel` draws Copy, not Stop (which is styled
/// danger and, before this handoff, was this entry).
#[test]
fn resolve_entry_ready_to_finish_is_copy_never_stop() {
    let (state, project_id) = ready_to_finish_state(vec![knotra_vcs::OperationInProgress::new(
        knotra_vcs::GitOperation::Rebase,
        knotra_vcs::OperationStage::AtStep,
    )]);
    let entry = crate::view::overlays::conflict_entry_id(&state, &project_id);
    assert_eq!(entry, Some(ids::resolve::copy_command()));
    assert_ne!(entry, Some(ids::resolve::stop_this_fix()));
}

/// RFC-077 Amendment A1: between its steps, the command is still
/// shown (Stop is disabled, not hidden) — the entry is still Copy.
#[test]
fn resolve_entry_ready_to_finish_between_steps_is_copy_never_stop() {
    let (state, project_id) = ready_to_finish_state(vec![knotra_vcs::OperationInProgress::new(
        knotra_vcs::GitOperation::CherryPick,
        knotra_vcs::OperationStage::BetweenSteps,
    )]);
    let entry = crate::view::overlays::conflict_entry_id(&state, &project_id);
    assert_eq!(entry, Some(ids::resolve::copy_command()));
    assert_ne!(entry, Some(ids::resolve::stop_this_fix()));
}

/// More than one operation: `resolve_panel` draws no command, so
/// there is no Copy to focus either — Close, still never Stop.
#[test]
fn resolve_entry_ready_to_finish_with_multiple_operations_is_close_never_stop() {
    let (state, project_id) = ready_to_finish_state(vec![
        knotra_vcs::OperationInProgress::new(
            knotra_vcs::GitOperation::Rebase,
            knotra_vcs::OperationStage::AtStep,
        ),
        knotra_vcs::OperationInProgress::new(
            knotra_vcs::GitOperation::CherryPick,
            knotra_vcs::OperationStage::AtStep,
        ),
    ]);
    let entry = crate::view::overlays::conflict_entry_id(&state, &project_id);
    assert_eq!(entry, Some(ids::resolve::done_close()));
    assert_ne!(entry, Some(ids::resolve::stop_this_fix()));
}

// ---- Remove project ---------------------------------------------------

/// Row 4: `RemoveProjectConfirmed` ("Remove from list") is never the
/// entry — "Keep" is.
#[test]
fn remove_project_entry_is_keep_never_remove() {
    let (mut state, project_id) = one_project_state();
    state.confirm_remove_dialog = Some(crate::state::ConfirmRemoveDialog {
        project_id,
        project_name: "Alpha".to_owned(),
    });
    let entry = crate::view::remove_project_dialog::entry_id(&state);
    assert_eq!(entry, Some(ids::remove_project::keep()));
    assert_ne!(entry, Some(ids::remove_project::remove()));
}

#[test]
fn remove_project_entry_is_none_when_closed() {
    let state = base_state();
    assert_eq!(crate::view::remove_project_dialog::entry_id(&state), None);
}

// ---- Workspace create/rename/delete -----------------------------------

#[test]
fn workspace_create_entry_is_the_name_field() {
    let mut state = base_state();
    state.workspace_mgr.create_dialog = Some(crate::state::workspace_mgr::CreateWorkspaceDialog {
        name: String::new(),
        error: None,
    });
    assert_eq!(
        crate::view::workspace_manager::entry_id(&state),
        Some(ids::workspace_manager::name())
    );
}

/// Row 4: `DeleteWorkspaceConfirmed` ("Confirm delete") is never the
/// entry — "Cancel" is: a destructive dialog never defaults onto its own
/// destructive action.
#[test]
fn workspace_delete_entry_is_cancel_never_confirm() {
    let mut state = base_state();
    state.workspace_mgr.confirm_delete = Some(crate::state::workspace_mgr::DeleteWorkspaceDialog {
        workspace_id: knotra_vcs::model::workspace::WorkspaceId::new(),
        workspace_name: "Main".to_owned(),
        project_count: 0,
        error: None,
    });
    let entry = crate::view::workspace_manager::entry_id(&state);
    assert_eq!(entry, Some(ids::workspace_manager::delete_cancel()));
    assert_ne!(entry, Some(ids::workspace_manager::confirm_delete()));
}

// ---- The shortcuts sheet, the command palette, the workspace menu ----

#[test]
fn shortcuts_sheet_entry_is_always_close() {
    assert_eq!(
        crate::view::shortcuts_overlay::entry_id(),
        ids::shortcuts::close()
    );
}

#[test]
fn palette_entry_is_the_query_field_only_while_open() {
    let mut state = base_state();
    assert_eq!(crate::view::command_palette::entry_id(&state), None);
    state.palette.open = true;
    assert_eq!(
        crate::view::command_palette::entry_id(&state),
        Some(ids::palette::query())
    );
}

#[test]
fn switcher_menu_entry_is_the_first_non_active_workspace_row() {
    let mut state = base_state();
    let main = Workspace::new("Main");
    let second = Workspace::new("Second");
    let second_id = second.id;
    state.all_workspaces = vec![main, second];
    state.active_workspace_idx = 0;
    state.workspace_mgr.switcher_open = true;

    assert_eq!(
        crate::view::shell::switcher_menu_entry_id(&state),
        Some(ids::switcher::row(&second_id)),
        "the active workspace's own row (index 0, \"Main\") is disabled \
         (switching to it would start no change), so the entry must be \
         the next workspace's row"
    );
}

// ---- RFC-077 handoff §4: one test, every dialog -------

/// RFC-077 handoff §4: a hand-maintained grep table and three
/// Resolve-only tests would be true the day they were read,
/// with nothing keeping them true. This test enumerates every
/// [`crate::state::layer::Layer`] variant through `app::entry_id`
/// itself (`app/focus_ops.rs`, re-exported for this one test under
/// `#[cfg(test)]`) — the exact function `app::update` calls after
/// every message — so a thirteenth `Layer` variant is a compile error
/// in `entry_id`'s own exhaustive match before this test could ever
/// silently skip it, and this can never drift from what the real app
/// actually focuses the way a second, hand-copied match could.
///
/// "Danger" comes from [`crate::tests::danger_control_ids_guard::danger_ids`],
/// itself checked against every real `danger_control`/
/// `danger_control_maybe`/`style::danger` construction site in `view/`
/// by that module's own scanning test — so a newly-styled control can
/// no more go unnoticed here than a new `Layer` variant can.
///
/// `Resolve` is opened in each of its own four states (RFC-077
/// D1/A1) — the one variant whose entry depends on more than its own
/// presence: files left (Git, no tools configured — Mark done),
/// Ready to finish with one operation (Copy), between that
/// operation's own steps (Copy, Stop disabled), and more than one
/// operation (Close). Every other variant is opened in the one state
/// each already has.
#[test]
fn no_dialog_ever_opens_with_focus_on_a_danger_control() {
    use crate::state::layer::Layer;

    let danger = crate::tests::danger_control_ids_guard::danger_ids();

    let mut cases: Vec<(&'static str, AppState, Layer)> = Vec::new();

    let mut s = base_state();
    s.add_project_dialog = Some(crate::state::AddProjectDialog::default());
    cases.push(("AddProject", s, Layer::AddProject));

    let mut s = base_state();
    s.workspace_mgr.create_dialog = Some(crate::state::workspace_mgr::CreateWorkspaceDialog {
        name: String::new(),
        error: None,
    });
    cases.push(("WorkspaceCreate", s, Layer::WorkspaceCreate));

    let mut s = base_state();
    s.workspace_mgr.rename_dialog = Some(crate::state::workspace_mgr::RenameWorkspaceDialog {
        workspace_id: knotra_vcs::model::workspace::WorkspaceId::new(),
        new_name: "x".to_owned(),
        error: None,
    });
    cases.push(("WorkspaceRename", s, Layer::WorkspaceRename));

    let mut s = base_state();
    s.workspace_mgr.confirm_delete = Some(crate::state::workspace_mgr::DeleteWorkspaceDialog {
        workspace_id: knotra_vcs::model::workspace::WorkspaceId::new(),
        workspace_name: "Main".to_owned(),
        project_count: 0,
        error: None,
    });
    cases.push(("WorkspaceDelete", s, Layer::WorkspaceDelete));

    let mut s = base_state();
    s.confirm_remove_dialog = Some(crate::state::ConfirmRemoveDialog {
        project_id: ProjectId::new(),
        project_name: "Alpha".to_owned(),
    });
    cases.push(("RemoveProject", s, Layer::RemoveProject));

    let mut s = base_state();
    s.workspace_mgr.switcher_open = true;
    cases.push(("WorkspaceMenu", s, Layer::WorkspaceMenu));

    let mut s = base_state();
    s.palette.open = true;
    cases.push(("Palette", s, Layer::Palette));

    cases.push(("ShortcutsSheet", base_state(), Layer::ShortcutsSheet));

    let mut s = base_state();
    s.active_modal = crate::state::ActiveModal::Pull;
    cases.push(("GetLatest", s, Layer::GetLatest));

    let mut s = base_state();
    s.active_modal = crate::state::ActiveModal::Tag;
    cases.push(("SaveReleasePoint", s, Layer::SaveReleasePoint));

    let mut s = base_state();
    s.active_modal = crate::state::ActiveModal::Changelog;
    cases.push(("GenerateNotes", s, Layer::GenerateNotes));

    let mut s = base_state();
    s.active_modal = crate::state::ActiveModal::Switch;
    cases.push(("ChangeWorkArea", s, Layer::ChangeWorkArea));

    // Resolve: files left (Git, no editor/merge tool configured).
    let (mut s, project_id) = one_project_state_with_vcs_kind(VcsKind::Git);
    s.conflict_ops.phase = ConflictPhase::Browsing {
        project_id: project_id.clone(),
        detail: ProjectConflictDetail {
            project_id: project_id.clone(),
            project_name: "Alpha".to_owned(),
            conflicted_files: vec![ConflictedFile {
                path: "src/lib.rs".to_owned(),
                marker: ConflictMarker::BothModified,
            }],
            read_error: None,
        },
    };
    s.active_modal = crate::state::ActiveModal::Resolve(project_id.clone());
    cases.push(("Resolve/files-left", s, Layer::Resolve(project_id)));

    // Resolve: Ready to finish, exactly one operation, at its step.
    let (mut s, project_id) = ready_to_finish_state(vec![knotra_vcs::OperationInProgress::new(
        knotra_vcs::GitOperation::Rebase,
        knotra_vcs::OperationStage::AtStep,
    )]);
    s.active_modal = crate::state::ActiveModal::Resolve(project_id.clone());
    cases.push((
        "Resolve/ready-to-finish-one-operation",
        s,
        Layer::Resolve(project_id),
    ));

    // Resolve: Ready to finish, between that operation's own steps
    // (RFC-077 Amendment A1).
    let (mut s, project_id) = ready_to_finish_state(vec![knotra_vcs::OperationInProgress::new(
        knotra_vcs::GitOperation::CherryPick,
        knotra_vcs::OperationStage::BetweenSteps,
    )]);
    s.active_modal = crate::state::ActiveModal::Resolve(project_id.clone());
    cases.push(("Resolve/between-steps", s, Layer::Resolve(project_id)));

    // Resolve: more than one operation in progress.
    let (mut s, project_id) = ready_to_finish_state(vec![
        knotra_vcs::OperationInProgress::new(
            knotra_vcs::GitOperation::Rebase,
            knotra_vcs::OperationStage::AtStep,
        ),
        knotra_vcs::OperationInProgress::new(
            knotra_vcs::GitOperation::CherryPick,
            knotra_vcs::OperationStage::AtStep,
        ),
    ]);
    s.active_modal = crate::state::ActiveModal::Resolve(project_id.clone());
    cases.push(("Resolve/multiple-operations", s, Layer::Resolve(project_id)));

    for (label, state, layer) in cases {
        let entry = crate::app::entry_id(&state, &layer);
        assert!(
            !entry.as_ref().is_some_and(|id| danger.contains(id)),
            "{label}'s own entry, {entry:?}, is a danger-styled control"
        );
    }
}
