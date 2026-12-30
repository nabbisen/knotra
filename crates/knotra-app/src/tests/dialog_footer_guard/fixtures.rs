use crate::state::{
    ActiveModal, AddProjectDialog, AddProjectStep, AppState, ConfirmRemoveDialog, workspace_mgr,
};
use iced::widget::Id;
use knotra_vcs::{
    ContextTarget, Project, ProjectConflictDetail, ProjectId, Workspace,
    model::operation::{
        FreezeValidation, FreezeValidationEntry, SmartPullDisposition, SmartPullPlan,
        SmartPullPlanEntry,
    },
};

pub(super) struct Case {
    pub(super) name: &'static str,
    pub(super) action_id: Id,
    // RFC-033 Amendment A1 R3: `None` for the one case (`conflict resolve,
    // many files`) whose footer has no Cancel/primary pair at all — Close
    // sits alone there, with `stop_control` (when shown) on the left as
    // its own separate action, not this footer's Cancel.
    pub(super) cancel_id: Option<Id>,
    // RFC-033 Amendment A2 (H1): every `leading` action this case's own
    // footer passes to `dialog_footer` — `vec![]` for a footer with none.
    // Checked by `right_hand_actions_sit_on_the_cards_own_right_edge_at_
    // every_zoom_and_size` below: a leading action's own right edge must
    // lie left of Cancel's (or, when there is no separate Cancel, of
    // `action_id`'s) left edge.
    pub(super) leading_ids: Vec<Id>,
    // RFC-033 Amendment A2 (H1): `true` only for the one case whose
    // own real Primary exists but is always disabled in this exact
    // reachable state (`ui.find` cannot locate a disabled control by
    // its own `Id` — this file's own module doc comment), so
    // `action_id` here names Cancel instead and the right-edge check
    // in `right_hand_actions_sit_on_the_cards_own_right_edge_at_
    // every_zoom_and_size` is skipped for it — only the leading-left-
    // of-Cancel check still runs.
    pub(super) cancel_is_not_the_right_edge: bool,
    pub(super) build: fn() -> AppState,
}

fn case_remove_project() -> AppState {
    let mut state = crate::tests::make_state();
    state.confirm_remove_dialog = Some(ConfirmRemoveDialog {
        project_id: ProjectId::new(),
        project_name: "A long example project name for measurement".to_owned(),
    });
    state
}

fn case_workspace_create() -> AppState {
    let mut state = crate::tests::make_state();
    state.workspace_mgr.create_dialog = Some(workspace_mgr::CreateWorkspaceDialog {
        name: "release-2026".to_owned(),
        error: None,
    });
    state
}

fn case_workspace_delete() -> AppState {
    let mut state = crate::tests::make_state();
    state.all_workspaces = vec![Workspace::new("Main"), Workspace::new("Side")];
    state.workspace_mgr.confirm_delete = Some(workspace_mgr::DeleteWorkspaceDialog {
        workspace_id: state.all_workspaces[1].id,
        workspace_name: "Side".to_owned(),
        project_count: 5,
        error: None,
    });
    state
}

fn case_change_work_area() -> AppState {
    use crate::state::context::ContextPhase;

    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Switch;
    state.context_ops.phase = ContextPhase::ConfirmSwitch {
        project_id: ProjectId::new(),
        project_name: "svc".to_owned(),
        target: ContextTarget::GitLocalBranch {
            name: "release/v2".to_owned(),
        },
        target_label: "release/v2".to_owned(),
        is_dirty: true,
        disabled_reason_key: None,
    };
    state
}

fn case_resolve_many_files() -> AppState {
    use crate::state::conflict_ops::ConflictPhase;
    use knotra_vcs::ConflictMarker;
    use knotra_vcs::ConflictedFile;

    let mut state = crate::tests::make_state();
    let project = Project::new("svc", "/tmp");
    let project_id = project.id.clone();
    state.workspace = Some(Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    });
    state.active_modal = ActiveModal::Resolve(project_id.clone());
    let conflicted_files: Vec<ConflictedFile> = (0..15)
        .map(|i| ConflictedFile {
            path: format!("src/module_{i}/file_{i}.rs"),
            marker: ConflictMarker::BothModified,
        })
        .collect();
    state.conflict_ops.phase = ConflictPhase::Browsing {
        project_id: project_id.clone(),
        detail: ProjectConflictDetail {
            project_id,
            project_name: "svc".to_owned(),
            conflicted_files,
            read_error: None,
        },
    };
    state
}

fn case_save_release_point() -> AppState {
    use crate::state::freezer::FreezerPhase;

    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Tag;
    // All-ready (no `FreezeBlocker`s): `can_save` must stay true so "Save
    // a release point" renders enabled. A disabled control is never a
    // focus target (`snora::design::control`'s own rule), and `Id`-based
    // lookup in this guard goes through the same focus-reachability
    // operation `Simulator` uses for Tab order — confirmed directly: a
    // mixed ready/blocked version of this same state made `ui.find` on
    // the button's own `Id` report `SelectorNotFound`, even though the
    // button is still in the tree and still fully drawn, disabled, with
    // its reason beneath it. A long, fully-ready list is still this
    // dialog's own fullest state for this guard's purpose (many rows,
    // real footer height) without that unrelated gap.
    let entries: Vec<FreezeValidationEntry> = (0..15)
        .map(|i| FreezeValidationEntry {
            project_id: ProjectId::new(),
            project_name: format!("project-{i}"),
            notes: Vec::new(),
            blockers: Vec::new(),
        })
        .collect();
    state.freezer.phase = FreezerPhase::ValidationReady(FreezeValidation {
        freeze_name: "v1.0.0".to_owned(),
        entries,
    });
    state
}

pub(super) fn case_get_latest_safely_plan() -> AppState {
    use crate::state::sync::SyncPhase;

    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Pull;
    // 40 entries — a long body, well past what any reasonable fixed cap
    // would have let through unclipped.
    let entries: Vec<SmartPullPlanEntry> = (0..40)
        .map(|i| SmartPullPlanEntry {
            project_id: ProjectId::new(),
            project_name: format!("project-{i}"),
            is_dirty: false,
            has_conflict: false,
            skip_reason: None,
            disposition: SmartPullDisposition::Pull,
        })
        .collect();
    state.sync.phase = SyncPhase::AwaitingConfirm(SmartPullPlan {
        id: knotra_vcs::OperationId::new(),
        entries,
    });
    state
}

/// RFC-033 Amendment A1 R3: the interlock held by some *other* operation
/// disables "Start getting latest" with `plain.activity.busy` beneath the
/// whole row — this plan's own reasoned, disabled state, the one real
/// shape `a_reasoned_disabled_primarys_label_shares_a_top_edge_with_cancel`
/// below checks directly.
pub(super) fn case_get_latest_safely_plan_busy() -> AppState {
    use crate::state::{OperationOwner, sync::SyncPhase};

    let mut state = case_get_latest_safely_plan();
    state
        .operation_interlock
        .try_acquire(OperationOwner::BulkFetch)
        .expect("a fresh interlock has no active lease yet");
    debug_assert!(matches!(state.sync.phase, SyncPhase::AwaitingConfirm(_)));
    state
}

fn case_add_project_search() -> AppState {
    use crate::state::add_project_search::{FoundRow, SearchOutcome, SearchPhase, SearchState};
    use knotra_vcs::model::status::VcsKind;

    let mut state = crate::tests::make_state();
    let mut search = SearchState::new(std::path::PathBuf::from("/tmp/knotra-demo"), 0);
    let found: Vec<FoundRow> = (0..15)
        .map(|i| FoundRow {
            relative_path: std::path::PathBuf::from(format!("team-{i}/service-{i}")),
            kind: VcsKind::Git,
            name: format!("service-{i}"),
            ticked: true,
        })
        .collect();
    search.phase = SearchPhase::Done(SearchOutcome {
        found,
        ..Default::default()
    });
    state.add_project_dialog = Some(AddProjectDialog {
        step: AddProjectStep::Search(search),
        ..Default::default()
    });
    state
}

// RFC-033 Amendment A2 (H1): one case per remaining `dialog_footer(` call
// site/state — every one `dialog_footer_guard::cases()` did not already
// cover, enumerated in the request. Each is built from the dialog's own
// real fields, not a synthetic stand-in.

/// RFC-084 Amendment A1 §2: a fixed, neutral timestamp, the same literal
/// `screen_catalogue::entry::fixed_time` uses -- `case_changelog_ready`'s
/// own `jiff::Timestamp::now()` drew the real wall-clock time the test
/// happened to run at, not a time a user could ever see twice.
fn fixed_time() -> jiff::Timestamp {
    "2025-06-02T09:15:00Z"
        .parse()
        .expect("a literal timestamp always parses")
}

/// RFC-084 Amendment A1 §2: a real workspace with a few projects, some
/// selected and some not -- the `Changelog` dialog's own footer-guard
/// purpose does not depend on an empty workspace, so this is fixed here
/// rather than carved out into a catalogue-only entry.
fn changelog_workspace_with_selection() -> (Workspace, ProjectId, ProjectId) {
    let chosen = Project::new("knotra-app", "/tmp/knotra-demo/knotra-app");
    let not_chosen = Project::new("knotra-ui", "/tmp/knotra-demo/knotra-ui");
    let chosen_id = chosen.id.clone();
    let not_chosen_id = not_chosen.id.clone();
    let workspace = Workspace {
        projects: vec![chosen, not_chosen],
        ..Workspace::new("Main")
    };
    (workspace, chosen_id, not_chosen_id)
}

fn case_changelog_idle() -> AppState {
    use crate::state::changelog::ChangelogPhase;

    let mut state = crate::tests::make_state();
    let (workspace, chosen_id, not_chosen_id) = changelog_workspace_with_selection();
    state.workspace = Some(workspace);
    state.active_modal = ActiveModal::Changelog;
    state.changelog.phase = ChangelogPhase::Idle;
    state.changelog.since_ref = "abc123".to_owned();
    state.changelog.project_selection.insert(chosen_id, true);
    state
        .changelog
        .project_selection
        .insert(not_chosen_id, false);
    state
}

fn case_changelog_collecting() -> AppState {
    use crate::state::changelog::ChangelogPhase;

    let mut state = crate::tests::make_state();
    let (workspace, chosen_id, not_chosen_id) = changelog_workspace_with_selection();
    state.workspace = Some(workspace);
    state.active_modal = ActiveModal::Changelog;
    state.changelog.phase = ChangelogPhase::Collecting;
    state.changelog.project_selection.insert(chosen_id, true);
    state
        .changelog
        .project_selection
        .insert(not_chosen_id, false);
    state
}

fn case_changelog_ready() -> AppState {
    use crate::state::changelog::ChangelogPhase;
    use knotra_vcs::ChangelogDraft;
    use knotra_vcs::model::changelog::{CommitEntry, ProjectCommits};

    let mut state = crate::tests::make_state();
    let (workspace, chosen_id, not_chosen_id) = changelog_workspace_with_selection();
    state.workspace = Some(workspace);
    state.active_modal = ActiveModal::Changelog;
    state
        .changelog
        .project_selection
        .insert(chosen_id.clone(), true);
    state
        .changelog
        .project_selection
        .insert(not_chosen_id, false);
    state.changelog.phase = ChangelogPhase::Ready(ChangelogDraft {
        release_name: "v1.0.0".to_owned(),
        generated_at: fixed_time(),
        projects: vec![ProjectCommits {
            project_id: chosen_id,
            project_name: "knotra-app".to_owned(),
            since_ref: "abc123".to_owned(),
            entries: vec![CommitEntry {
                hash: "a1b2c3d4".to_owned(),
                subject: "RFC-084, every screen drawn on demand".to_owned(),
                // RFC-089 Amendment A1 §4: an invented name, not the
                // owner's real one.
                author: "Alex".to_owned(),
                date: fixed_time(),
            }],
            error: None,
        }],
    });
    state
}

fn case_add_project_choose_folder() -> AppState {
    let mut state = crate::tests::make_state();
    state.add_project_dialog = Some(AddProjectDialog {
        step: AddProjectStep::ChooseFolder,
        path: "/tmp/knotra-demo/service".to_owned(),
        ..Default::default()
    });
    state
}

fn case_add_project_name_already_in_workspace() -> AppState {
    let mut state = crate::tests::make_state();
    state.add_project_dialog = Some(AddProjectDialog {
        step: AddProjectStep::NameProject,
        path: "/tmp/knotra-demo/service".to_owned(),
        already_in_workspace: true,
        ..Default::default()
    });
    state
}

fn case_add_project_name_project() -> AppState {
    let mut state = crate::tests::make_state();
    state.add_project_dialog = Some(AddProjectDialog {
        step: AddProjectStep::NameProject,
        path: "/tmp/knotra-demo/service".to_owned(),
        name: "service".to_owned(),
        already_in_workspace: false,
        ..Default::default()
    });
    state
}

fn case_add_project_search_running() -> AppState {
    use crate::state::add_project_search::{SearchPhase, SearchState};

    let mut state = crate::tests::make_state();
    let mut search = SearchState::new(std::path::PathBuf::from("/tmp/knotra-demo"), 0);
    search.phase = SearchPhase::Running { found_so_far: 3 };
    state.add_project_dialog = Some(AddProjectDialog {
        step: AddProjectStep::Search(search),
        ..Default::default()
    });
    state
}

fn case_add_project_search_done_empty() -> AppState {
    use crate::state::add_project_search::{SearchOutcome, SearchPhase, SearchState};

    let mut state = crate::tests::make_state();
    let mut search = SearchState::new(std::path::PathBuf::from("/tmp/knotra-demo"), 0);
    search.phase = SearchPhase::Done(SearchOutcome::default());
    state.add_project_dialog = Some(AddProjectDialog {
        step: AddProjectStep::Search(search),
        ..Default::default()
    });
    state
}

fn case_freezer_idle() -> AppState {
    use crate::state::freezer::FreezerPhase;

    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Tag;
    state.freezer.phase = FreezerPhase::Idle;
    state.freezer.freeze_name = "v1.0.0".to_owned();
    state
}

/// `has_unreadable` is `true` here (unlike `case_save_release_point`), so
/// "Show details" is this case's own `leading` action — the one state
/// `case_save_release_point` cannot reach.
fn case_freezer_validation_ready_unreadable() -> AppState {
    use crate::state::freezer::FreezerPhase;
    use knotra_vcs::model::operation::FreezeBlocker;

    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Tag;
    state.freezer.phase = FreezerPhase::ValidationReady(FreezeValidation {
        freeze_name: "v1.0.0".to_owned(),
        entries: vec![FreezeValidationEntry {
            project_id: ProjectId::new(),
            project_name: "project-0".to_owned(),
            notes: Vec::new(),
            blockers: vec![FreezeBlocker::Unreadable {
                reason: "could not open repository".to_owned(),
            }],
        }],
    });
    state
}

fn case_freezer_done() -> AppState {
    use crate::state::freezer::FreezerPhase;
    use knotra_vcs::FreezeOutcome;
    use knotra_vcs::model::operation::FreezeResult;

    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Tag;
    state.freezer.phase = FreezerPhase::Done(FreezeResult {
        freeze_name: "v1.0.0".to_owned(),
        project_results: vec![],
        outcome: FreezeOutcome::Success,
    });
    state
}

/// `state.activity.latest` is a real `Completed`/`Available(ReviewSmartPull)`
/// log, so "Review retry" is enabled and findable by its own `Id` — the
/// fallback shape (no retry message, reasoned instead) is a real state too,
/// but a reasoned, *disabled* Primary cannot be found by `Id` at all (this
/// file's own module doc comment), so it is not what this guard's own
/// `action_id`/`cancel_id` shape can check.
fn case_smart_pull_retry_preparation_failed() -> AppState {
    use crate::state::sync::SyncPhase;
    use crate::state::{ActivityRetryAction, LatestOpState, RetryAvailability};
    use knotra_vcs::model::operation::{
        OperationKind, OperationLog, OperationResult, ProjectOperationOutcome,
        ProjectOperationResult,
    };

    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Pull;
    state.sync.phase = SyncPhase::RetryPreparationFailed;

    let project_id = ProjectId::new();
    let now = jiff::Timestamp::now();
    let source_operation_id = knotra_vcs::OperationId::new();
    state.activity.latest = LatestOpState::Completed {
        log: OperationLog {
            result: OperationResult {
                operation_id: source_operation_id,
                kind: OperationKind::SmartPull,
                started_at: now,
                finished_at: now,
                per_project: vec![ProjectOperationResult {
                    project_id: project_id.clone(),
                    project_name: None,
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: Vec::new(),
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: Some(1),
                    error_message: Some("failed".to_owned()),
                }],
                rollback_attempted: false,
                rollback_succeeded: None,
            },
            recovery_hints: Vec::new(),
        },
        retry: RetryAvailability::Available(ActivityRetryAction::ReviewSmartPull {
            source_operation_id,
            project_ids: vec![project_id],
        }),
    };
    state
}

fn case_smart_pull_done() -> AppState {
    use crate::state::sync::{ProjectOutcome, SyncPhase, SyncResult};
    use knotra_vcs::model::operation::ProjectOperationOutcome;

    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Pull;
    state.sync.phase = SyncPhase::Done(SyncResult {
        per_project: vec![ProjectOutcome {
            project_name: "project-0".to_owned(),
            outcome: ProjectOperationOutcome::Succeeded,
            skip_reason: None,
            commands_executed: Vec::new(),
            stderr: String::new(),
            error_message: None,
            recovery_hint: None,
        }],
    });
    state
}

fn case_conflict_confirm_stop() -> AppState {
    use crate::state::conflict_ops::ConflictPhase;

    let mut state = crate::tests::make_state();
    let project = Project::new("svc", "/tmp/knotra-demo/svc");
    let project_id = project.id.clone();
    let mut workspace = Workspace::new("Main");
    workspace.projects = vec![project];
    state.workspace = Some(workspace);
    state.active_modal = ActiveModal::Resolve(project_id.clone());
    // RFC-089 Amendment A1 §4: `state.workspace` registered above, so
    // `project_name_for` (`view/overlays/conflict.rs`) finds "svc" by id
    // instead of falling back to the raw `ProjectId` it shows for a
    // genuinely unregistered project.
    state.conflict_ops.phase = ConflictPhase::ConfirmStop {
        project_id: project_id.clone(),
        detail: ProjectConflictDetail {
            project_id,
            project_name: "svc".to_owned(),
            conflicted_files: vec![],
            read_error: None,
        },
    };
    state
}

fn case_context_switch_browsing_list() -> AppState {
    use crate::state::context::ContextPhase;
    use knotra_vcs::model::status::ContextList;

    let mut state = crate::tests::make_state();
    let project_id = ProjectId::new();
    state.active_modal = ActiveModal::Switch;
    state.context_ops.phase = ContextPhase::BrowsingList {
        project_id: project_id.clone(),
        list: ContextList {
            project_id,
            vcs_kind: knotra_vcs::model::status::VcsKind::Git,
            candidates: vec![],
            warning: None,
        },
        search: String::new(),
    };
    state
}

fn case_context_switch_done() -> AppState {
    use crate::state::context::ContextPhase;
    use knotra_vcs::model::operation::{
        ContextSwitchResult, ProjectOperationOutcome, ProjectOperationResult,
    };

    let mut state = crate::tests::make_state();
    let project_id = ProjectId::new();
    state.active_modal = ActiveModal::Switch;
    state.context_ops.phase = ContextPhase::Done(ContextSwitchResult {
        project_id: project_id.clone(),
        project_name: "Alpha".to_owned(),
        target: "develop".to_owned(),
        operation_result: ProjectOperationResult {
            project_id,
            project_name: Some("Alpha".to_owned()),
            outcome: ProjectOperationOutcome::Succeeded,
            success: true,
            skip_reason: None,
            commands_executed: Vec::new(),
            stdout: String::new(),
            stderr: String::new(),
            exit_code: Some(0),
            error_message: None,
        },
        recovery_hint: None,
    });
    state
}

pub(super) fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "remove_project (Remove from list)",
            action_id: crate::view::ids::remove_project::remove(),
            cancel_id: Some(crate::view::ids::remove_project::keep()),
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_remove_project,
        },
        Case {
            name: "workspace_manager create (Create workspace)",
            action_id: crate::view::ids::workspace_manager::confirm(),
            cancel_id: Some(crate::view::ids::workspace_manager::cancel()),
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_workspace_create,
        },
        Case {
            name: "workspace_manager delete (Delete)",
            action_id: crate::view::ids::workspace_manager::confirm_delete(),
            cancel_id: Some(crate::view::ids::workspace_manager::delete_cancel()),
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_workspace_delete,
        },
        Case {
            name: "context_switch (Change work area)",
            action_id: crate::view::ids::context_switch::confirm(),
            cancel_id: Some(crate::view::ids::context_switch::cancel()),
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_change_work_area,
        },
        Case {
            name: "conflict resolve, many files (Close)",
            action_id: crate::view::ids::resolve::done_close(),
            cancel_id: None,
            // `case_resolve_many_files`'s own project path (`/tmp`) has
            // neither a `.git` nor a `.jj` marker, so `git_actions_
            // supported` is `false` here and `stop_control` renders as a
            // hidden `Space`, not a real leading action — confirmed
            // directly against `conflict_vcs_kind_for_project`'s own
            // fallback, not assumed.
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_resolve_many_files,
        },
        Case {
            name: "freezer ValidationReady, many entries (Save a release point)",
            action_id: crate::view::ids::freezer::save(),
            cancel_id: Some(crate::view::ids::freezer::cancel()),
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_save_release_point,
        },
        Case {
            name: "smart_pull AwaitingConfirm, Get latest safely's plan (Start getting latest)",
            action_id: crate::view::ids::smart_pull::start(),
            cancel_id: Some(crate::view::ids::smart_pull::cancel()),
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_get_latest_safely_plan,
        },
        Case {
            name: "add_project search, many found rows (Add projects)",
            action_id: crate::view::ids::add_project::search_add(),
            cancel_id: Some(crate::view::ids::add_project::cancel()),
            leading_ids: vec![crate::view::ids::add_project::back()],
            cancel_is_not_the_right_edge: false,
            build: case_add_project_search,
        },
        // ---- RFC-033 Amendment A2 (H1): every remaining call site/state ----
        Case {
            name: "changelog Idle (Generate)",
            action_id: crate::view::ids::changelog::generate(),
            cancel_id: Some(crate::view::ids::changelog::cancel()),
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_changelog_idle,
        },
        Case {
            name: "changelog Collecting (Cancel alone)",
            action_id: crate::view::ids::changelog::cancel(),
            cancel_id: None,
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_changelog_collecting,
        },
        Case {
            name: "changelog Ready (Close alone)",
            action_id: crate::view::ids::changelog::done_close(),
            cancel_id: None,
            leading_ids: vec![crate::view::ids::changelog::copy()],
            cancel_is_not_the_right_edge: false,
            build: case_changelog_ready,
        },
        Case {
            name: "add_project ChooseFolder (Next)",
            action_id: crate::view::ids::add_project::next(),
            cancel_id: Some(crate::view::ids::add_project::cancel()),
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_add_project_choose_folder,
        },
        Case {
            name: "add_project NameProject, already in workspace (Back alone)",
            action_id: crate::view::ids::add_project::back(),
            cancel_id: None,
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_add_project_name_already_in_workspace,
        },
        Case {
            name: "add_project NameProject (Add)",
            action_id: crate::view::ids::add_project::add(),
            cancel_id: Some(crate::view::ids::add_project::back()),
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_add_project_name_project,
        },
        Case {
            name: "add_project search, running (Cancel alone)",
            action_id: crate::view::ids::add_project::cancel(),
            cancel_id: None,
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_add_project_search_running,
        },
        Case {
            name: "add_project search, nothing found (Cancel alone)",
            action_id: crate::view::ids::add_project::cancel(),
            cancel_id: None,
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_add_project_search_done_empty,
        },
        Case {
            name: "freezer Idle (Check readiness)",
            action_id: crate::view::ids::freezer::check_readiness(),
            cancel_id: Some(crate::view::ids::freezer::cancel()),
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_freezer_idle,
        },
        Case {
            // An `Unreadable` entry (the only way `has_unreadable` shows
            // "Show details") always fails `validation.all_ready()`, so
            // `save` is necessarily disabled here and cannot be found by
            // its own `Id` (`ui.find` cannot locate a disabled control —
            // this file's own module doc comment). `cancel_id: None`:
            // Cancel plays this case's one findable right-hand control.
            name: "freezer ValidationReady, unreadable entry (Cancel, with Show details)",
            action_id: crate::view::ids::freezer::cancel(),
            cancel_id: None,
            leading_ids: vec![crate::view::ids::freezer::show_details()],
            cancel_is_not_the_right_edge: true,
            build: case_freezer_validation_ready_unreadable,
        },
        Case {
            // RFC-081 D3: a failed project's reason and its step are
            // always shown now, never gated behind "Show details" —
            // that control was this branch's only use of the flag, so
            // it was removed entirely rather than left as a no-op
            // (`view/overlays/freezer.rs`'s own `FreezerPhase::Done`
            // arm). Close sits alone now.
            name: "freezer Done (Close alone)",
            action_id: crate::view::ids::freezer::done_close(),
            cancel_id: None,
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_freezer_done,
        },
        Case {
            name: "smart_pull RetryPreparationFailed (Review retry)",
            action_id: crate::view::ids::smart_pull::review_retry(),
            cancel_id: Some(crate::view::ids::smart_pull::retry_failed_close()),
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_smart_pull_retry_preparation_failed,
        },
        Case {
            name: "smart_pull Done (Close, with Show details)",
            action_id: crate::view::ids::smart_pull::done_close(),
            cancel_id: None,
            leading_ids: vec![crate::view::ids::smart_pull::show_details()],
            cancel_is_not_the_right_edge: false,
            build: case_smart_pull_done,
        },
        Case {
            name: "conflict resolve, ConfirmStop (Stop and discard edits)",
            action_id: crate::view::ids::resolve::stop(),
            cancel_id: Some(crate::view::ids::resolve::keep_fixing()),
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_conflict_confirm_stop,
        },
        Case {
            name: "context_switch BrowsingList (Cancel alone)",
            action_id: crate::view::ids::context_switch::cancel(),
            cancel_id: None,
            leading_ids: vec![],
            cancel_is_not_the_right_edge: false,
            build: case_context_switch_browsing_list,
        },
        Case {
            name: "context_switch Done (Close, with Show details)",
            action_id: crate::view::ids::context_switch::done_close(),
            cancel_id: None,
            leading_ids: vec![crate::view::ids::context_switch::show_details()],
            cancel_is_not_the_right_edge: false,
            build: case_context_switch_done,
        },
    ]
}

/// RFC-033 Amendment A6, K2: `squeeze_guard.rs`'s own scene list reuses
/// these exact cases rather than keeping a second list of dialogs in
/// sync by hand — each one's name, its own `build`, and every control id
/// this file already names for it (`action_id`, `cancel_id` when it has
/// one, every `leading_ids` entry), deduplicated. `cancel_is_not_the_
/// right_edge` does not matter here — a natural-size-vs-compressed-size
/// comparison cares about which ids exist, not which one of them this
/// file's own right-edge check treats as "the" primary.
pub(crate) type SqueezeCheckCase = (&'static str, fn() -> AppState, Vec<Id>);

pub(crate) fn cases_for_squeeze_check() -> Vec<SqueezeCheckCase> {
    cases()
        .into_iter()
        .map(|case| {
            let mut ids = vec![case.action_id.clone()];
            if let Some(cancel_id) = case.cancel_id.clone()
                && cancel_id != case.action_id
            {
                ids.push(cancel_id);
            }
            for leading_id in case.leading_ids.clone() {
                if !ids.contains(&leading_id) {
                    ids.push(leading_id);
                }
            }
            (case.name, case.build, ids)
        })
        .collect()
}
