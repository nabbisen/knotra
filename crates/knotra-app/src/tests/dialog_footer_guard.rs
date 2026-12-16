//! Task 143 §3 (Review 347 W2): every dialog's footer action must stay
//! inside the window, at every zoom/window-size `surface()` can actually
//! be asked to fit into — not only the 100%-zoom, 600px-minimum case the
//! removed `BODY_MAX_HEIGHT` constant assumed.
//!
//! Every `surface()` call site, enumerated by
//! `grep -rn "surface(" crates/knotra-app/src/view/*.rs crates/knotra-app/src/view/overlays/*.rs`
//! (twelve real call sites — a thirteenth match is `overlay.rs`'s own
//! function signature, not a caller):
//!
//! ```text
//! view/add_project_modal.rs:570:        surface(
//! view/command_palette.rs:106:            surface(
//! view/overlays/changelog.rs:183:            surface(
//! view/overlays/conflict.rs:181:                surface(
//! view/overlays/conflict.rs:549:            surface(
//! view/overlays/context_switch.rs:389:            surface(
//! view/overlays/freezer.rs:504:            surface(
//! view/overlays/smart_pull.rs:516:            surface(
//! view/remove_project_dialog.rs:76:            surface(
//! view/shortcuts_overlay.rs:200:            surface(
//! view/workspace_manager.rs:153:            surface(
//! view/workspace_manager.rs:238:            surface(
//! ```
//!
//! Three of the twelve have no footer action for this guard to check, for
//! reasons that are facts about their own layout, not gaps here:
//! - `command_palette`/`shortcuts_overlay`: `surface()`'s own `footer`
//!   argument is literally `Space::new()` in every phase — there is no
//!   action in it that could go missing.
//! - `changelog`: Copy/Close live inside `body`, not in `surface()`'s
//!   footer slot (`changelog_modal`'s own comment explains why) — they
//!   already scroll with the body and so can never be clipped by a
//!   footer-height bug the way a real footer action can.
//!
//! The other nine real footer actions, each case below in its own fullest
//! reachable state, are checked across all four zoom/window combinations
//! the task names. `smart_pull`'s case is "Get latest safely's plan" — the
//! task's own named example.
//!
//! RFC-033 Amendment A1 R3 ("a reason never moves or hides a neighbour")
//! adds two things on top of the above:
//! - every `Case` with a Cancel of its own (`cancel_id: Some(_)`) now also
//!   has its Cancel checked for containment, and for sharing a top edge
//!   with the primary action, by
//!   `cancel_and_primary_share_a_top_edge_at_every_zoom_and_size` below.
//! - `ui.find` cannot locate a *disabled* control by its `Id` (the same
//!   focus-reachability gap `case_save_release_point`'s own doc comment
//!   names above), but it can still find a disabled button's own label
//!   by its visible text — so the actual regression case (a reasoned,
//!   disabled primary) is checked by comparing Cancel's and the
//!   primary's own label top edges this way
//!   (`a_reasoned_disabled_primarys_label_shares_a_top_edge_with_cancel`
//!   below).
#![cfg(test)]

use crate::config::AppConfig;
use crate::state::{
    ActiveModal, AddProjectDialog, AddProjectStep, AppState, ConfirmRemoveDialog, workspace_mgr,
};
use iced::widget::Id;
use iced_test::core::{Rectangle, Size};
use knotra_vcs::{
    ContextTarget, Project, ProjectConflictDetail, ProjectId, Workspace,
    model::operation::{
        FreezeValidation, FreezeValidationEntry, SmartPullDisposition, SmartPullPlan,
        SmartPullPlanEntry,
    },
};

struct Case {
    name: &'static str,
    action_id: Id,
    // RFC-033 Amendment A1 R3: `None` for the one case (`conflict resolve,
    // many files`) whose footer has no Cancel/primary pair at all — Close
    // sits alone there, with `stop_control` (when shown) on the left as
    // its own separate action, not this footer's Cancel.
    cancel_id: Option<Id>,
    // RFC-033 Amendment A2 (H1): every `leading` action this case's own
    // footer passes to `dialog_footer` — `vec![]` for a footer with none.
    // Checked by `right_hand_actions_sit_on_the_cards_own_right_edge_at_
    // every_zoom_and_size` below: a leading action's own right edge must
    // lie left of Cancel's (or, when there is no separate Cancel, of
    // `action_id`'s) left edge.
    leading_ids: Vec<Id>,
    // RFC-033 Amendment A2 (H1): `true` only for the one case whose
    // own real Primary exists but is always disabled in this exact
    // reachable state (`ui.find` cannot locate a disabled control by
    // its own `Id` — this file's own module doc comment), so
    // `action_id` here names Cancel instead and the right-edge check
    // in `right_hand_actions_sit_on_the_cards_own_right_edge_at_
    // every_zoom_and_size` is skipped for it — only the leading-left-
    // of-Cancel check still runs.
    cancel_is_not_the_right_edge: bool,
    build: fn() -> AppState,
}

fn case_remove_project() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    state.confirm_remove_dialog = Some(ConfirmRemoveDialog {
        project_id: ProjectId::new(),
        project_name: "A long example project name for measurement".to_owned(),
    });
    state
}

fn case_workspace_create() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    state.workspace_mgr.create_dialog = Some(workspace_mgr::CreateWorkspaceDialog {
        name: "release-2026".to_owned(),
        error: None,
    });
    state
}

fn case_workspace_delete() -> AppState {
    let mut state = AppState::new(AppConfig::default());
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

    let mut state = AppState::new(AppConfig::default());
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

    let mut state = AppState::new(AppConfig::default());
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

    let mut state = AppState::new(AppConfig::default());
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

fn case_get_latest_safely_plan() -> AppState {
    use crate::state::sync::SyncPhase;

    let mut state = AppState::new(AppConfig::default());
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
fn case_get_latest_safely_plan_busy() -> AppState {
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

    let mut state = AppState::new(AppConfig::default());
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

fn case_changelog_idle() -> AppState {
    use crate::state::changelog::ChangelogPhase;

    let mut state = AppState::new(AppConfig::default());
    state.active_modal = ActiveModal::Changelog;
    state.changelog.phase = ChangelogPhase::Idle;
    state.changelog.since_ref = "abc123".to_owned();
    state
        .changelog
        .project_selection
        .insert(ProjectId::new(), true);
    state
}

fn case_changelog_collecting() -> AppState {
    use crate::state::changelog::ChangelogPhase;

    let mut state = AppState::new(AppConfig::default());
    state.active_modal = ActiveModal::Changelog;
    state.changelog.phase = ChangelogPhase::Collecting;
    state
}

fn case_changelog_ready() -> AppState {
    use crate::state::changelog::ChangelogPhase;
    use knotra_vcs::ChangelogDraft;

    let mut state = AppState::new(AppConfig::default());
    state.active_modal = ActiveModal::Changelog;
    state.changelog.phase = ChangelogPhase::Ready(ChangelogDraft {
        release_name: "v1.0.0".to_owned(),
        generated_at: jiff::Timestamp::now(),
        projects: Vec::new(),
    });
    state
}

fn case_add_project_choose_folder() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    state.add_project_dialog = Some(AddProjectDialog {
        step: AddProjectStep::ChooseFolder,
        path: "/tmp/knotra-demo/service".to_owned(),
        ..Default::default()
    });
    state
}

fn case_add_project_name_already_in_workspace() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    state.add_project_dialog = Some(AddProjectDialog {
        step: AddProjectStep::NameProject,
        path: "/tmp/knotra-demo/service".to_owned(),
        already_in_workspace: true,
        ..Default::default()
    });
    state
}

fn case_add_project_name_project() -> AppState {
    let mut state = AppState::new(AppConfig::default());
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

    let mut state = AppState::new(AppConfig::default());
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

    let mut state = AppState::new(AppConfig::default());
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

    let mut state = AppState::new(AppConfig::default());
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

    let mut state = AppState::new(AppConfig::default());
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

    let mut state = AppState::new(AppConfig::default());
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

    let mut state = AppState::new(AppConfig::default());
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

    let mut state = AppState::new(AppConfig::default());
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

    let mut state = AppState::new(AppConfig::default());
    let project_id = ProjectId::new();
    state.active_modal = ActiveModal::Resolve(project_id.clone());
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

    let mut state = AppState::new(AppConfig::default());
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

    let mut state = AppState::new(AppConfig::default());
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

fn cases() -> Vec<Case> {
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

/// The four zoom/window combinations Task 143 §3 names, and the footer
/// action's own bounds must lie wholly inside the window in every one of
/// them — not merely its intersection with the window, which `bounds()`
/// would still report as finite even for a control pushed mostly off the
/// bottom edge.
///
/// RFC-033 Amendment A1 R3 adds the locale axis (en/ja — a wider Japanese
/// label is this guard's own way of pushing closer to the edge) and
/// Cancel, wherever a case has one, to what is checked for containment.
#[test]
fn every_dialogs_footer_action_stays_inside_the_window_at_every_zoom_and_size() {
    let mut failures: Vec<String> = Vec::new();

    for case in cases() {
        for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            for &zoom in &[100.0_f32, 150.0_f32] {
                for &(physical_w, physical_h) in &[(800.0_f32, 600.0_f32), (1280.0_f32, 720.0_f32)]
                {
                    let mut state = (case.build)();
                    state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
                    let logical = crate::tests::headless::logical_size_at_zoom(
                        Size::new(physical_w, physical_h),
                        zoom,
                    );
                    state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
                    state.window_width = logical.width;
                    state.window_height = logical.height;

                    let context = format!(
                        "{}: locale={locale:?} zoom={zoom}% physical={physical_w}x{physical_h} \
                         logical={logical:?}",
                        case.name
                    );

                    let mut ui =
                        crate::tests::headless::simulator(crate::view::app_view(&state), logical);
                    let mut check = |label: &str, id: Id, failures: &mut Vec<String>| {
                        match ui.find(id) {
                            Ok(target) => {
                                let b = target.bounds();
                                // Task 145 §2 (F2): a degenerate zero-size
                                // bounds (the Dialog host's own centering
                                // reported exactly this, `height: 0.0`,
                                // for the old pre-fix shape in one real
                                // configuration) must fail here, not pass
                                // the "fits" check below vacuously —
                                // asserted first and separately so its own
                                // failure message names the real defect,
                                // not a coordinate mismatch.
                                let non_degenerate = b.width > 0.0 && b.height > 0.0;
                                if !non_degenerate {
                                    failures.push(format!(
                                        "{context}: {label} bounds {b:?} are degenerate \
                                         (zero width or height)"
                                    ));
                                    return;
                                }
                                let fits = b.x >= -0.5
                                    && b.y >= -0.5
                                    && b.x + b.width <= logical.width + 0.5
                                    && b.y + b.height <= logical.height + 0.5;
                                if !fits {
                                    failures.push(format!(
                                        "{context}: {label} bounds {b:?} do not lie wholly \
                                         inside the window"
                                    ));
                                }
                            }
                            Err(e) => {
                                failures.push(format!("{context}: {label} id not found: {e}"))
                            }
                        }
                    };
                    check("action", case.action_id.clone(), &mut failures);
                    if let Some(cancel_id) = case.cancel_id.clone() {
                        check("cancel", cancel_id, &mut failures);
                    }
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} of the matrix's own cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// RFC-033 Amendment A1 R3, restated by Amendment A3 §2: Cancel and the
/// one primary action in a footer sit together on the right, Cancel
/// first. They share their top edge within 1px — unless `right`'s own
/// `.wrap()` puts them on two separate lines at the dialog's own
/// narrowest real width (A3's second bullet, legitimate there), in which
/// case Cancel is on the upper line and Primary strictly on the lower
/// one, checked here across the same locale/zoom/size matrix above.
#[test]
fn cancel_and_primary_share_a_top_edge_at_every_zoom_and_size() {
    let mut failures: Vec<String> = Vec::new();

    for case in cases() {
        let Some(cancel_id) = case.cancel_id.clone() else {
            continue;
        };
        for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            for &zoom in &[100.0_f32, 150.0_f32] {
                for &(physical_w, physical_h) in &[(800.0_f32, 600.0_f32), (1280.0_f32, 720.0_f32)]
                {
                    let mut state = (case.build)();
                    state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
                    let logical = crate::tests::headless::logical_size_at_zoom(
                        Size::new(physical_w, physical_h),
                        zoom,
                    );
                    state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
                    state.window_width = logical.width;
                    state.window_height = logical.height;

                    let context = format!(
                        "{}: locale={locale:?} zoom={zoom}% physical={physical_w}x{physical_h} \
                         logical={logical:?}",
                        case.name
                    );

                    let mut ui =
                        crate::tests::headless::simulator(crate::view::app_view(&state), logical);
                    let primary = ui.find(case.action_id.clone());
                    let cancel = ui.find(cancel_id.clone());
                    match (primary, cancel) {
                        (Ok(primary), Ok(cancel)) => {
                            let (py, cy) = (primary.bounds().y, cancel.bounds().y);
                            // Within 1px: same line, nothing further to
                            // check here. Otherwise: wrapped onto two
                            // lines (A3's second bullet), so Cancel must
                            // be the upper one.
                            if (py - cy).abs() > 1.0 && cy >= py {
                                failures.push(format!(
                                    "{context}: wrapped onto two lines, Cancel (top={cy}) must \
                                     be on the upper line and Primary (top={py}) on the lower"
                                ));
                            }
                        }
                        (primary, cancel) => failures.push(format!(
                            "{context}: could not find both controls (primary={primary:?}, \
                             cancel={cancel:?})"
                        )),
                    }
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} of the matrix's own cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// RFC-033 Amendment A1 R3's own regression shape, checked directly:
/// `ui.find` cannot locate a *disabled* control by its own `Id` (see the
/// module doc comment, and `case_save_release_point`'s), but it can still
/// find a disabled button's own label by its visible text — confirmed
/// directly before writing this test (a throwaway probe against a
/// disabled Create button returned real, non-degenerate bounds by text,
/// where the `Id` lookup does not). Comparing Cancel's and the primary's
/// own *label* top edges
/// this way is what the pre-fix `reasoned_control_maybe`-wrapped-around-
/// one-button shape (`task-142/a/06`-`a/09`) actually broke: a reasoned
/// primary became a taller column than Cancel, and the row's own
/// `Alignment::Center` then centred Cancel's label lower than the
/// primary's.
///
/// `smart_pull`'s "Start getting latest" is this test's own case, not
/// `workspace_manager`'s "Create workspace" — that label is also this
/// dialog's own title (`workspace.create.title` shares the exact string
/// with `workspace.create.confirm`, in both locales), and text search
/// matches the title first, so it cannot stand in for the button here.
#[test]
fn a_reasoned_disabled_primarys_label_shares_a_top_edge_with_cancel() {
    // Label keys, not literal strings, so this reads the same catalog
    // value the view itself does in each locale.
    let name = "smart_pull AwaitingConfirm, busy";
    let cancel_key = "action.cancel";
    let primary_key = "plain.get_latest.start";

    let mut failures: Vec<String> = Vec::new();

    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        for &zoom in &[100.0_f32, 150.0_f32] {
            for &(physical_w, physical_h) in &[(800.0_f32, 600.0_f32), (1280.0_f32, 720.0_f32)] {
                let mut state = case_get_latest_safely_plan_busy();
                state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
                let logical = crate::tests::headless::logical_size_at_zoom(
                    Size::new(physical_w, physical_h),
                    zoom,
                );
                state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
                state.window_width = logical.width;
                state.window_height = logical.height;

                let context = format!(
                    "{name}: locale={locale:?} zoom={zoom}% physical={physical_w}x{physical_h} \
                         logical={logical:?}"
                );

                let cancel_label = state.t(cancel_key).to_owned();
                let primary_label = state.t(primary_key).to_owned();
                let mut ui =
                    crate::tests::headless::simulator(crate::view::app_view(&state), logical);
                let cancel = ui.find(cancel_label.as_str());
                let primary = ui.find(primary_label.as_str());
                match (cancel, primary) {
                    (Ok(cancel), Ok(primary)) => {
                        let (cy, py) = (cancel.bounds().y, primary.bounds().y);
                        if (cy - py).abs() > 1.0 {
                            failures.push(format!(
                                "{context}: cancel label top={cy} primary label top={py} \
                                     differ by more than 1px"
                            ));
                        }
                    }
                    (cancel, primary) => failures.push(format!(
                        "{context}: could not find both labels (cancel={cancel:?}, \
                             primary={primary:?})"
                    )),
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} of the matrix's own cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Task 143 §3's own named case, standing alone, at the one combination
/// Review 347 W2 actually reports: "Get latest safely's plan" at 150%
/// zoom in an 800×600 window.
///
/// **Task 145 §2 (F2):** before this task, this test (and the matrix test
/// above) passed against both the fix and a reverted pre-fix `overlay.rs`,
/// because neither checked for a degenerate zero-size result — the Dialog
/// host's own centering measured this exact button at `height: 0.0` in this
/// exact configuration during the original investigation, and a zero-height
/// box at any position still satisfies "inside the window" vacuously. Both
/// tests now assert non-degenerate bounds (`width > 0.0 && height > 0.0`)
/// before the "inside the window" check, so that failure mode fails here
/// directly. Confirmed in a temporary, reverted-and-restored `overlay.rs`
/// edit (never `git stash`/`reset` in this shared checkout): with the old
/// `BODY_MAX_HEIGHT`/no-outer-bound shape restored, this test now fails on
/// the non-degenerate assertion rather than passing; with this task's fix,
/// it passes on real, non-zero bounds. See the review request for both
/// transcripts.
#[test]
fn get_latest_safely_plan_start_button_stays_inside_the_window_at_150_percent_800x600() {
    let mut state = case_get_latest_safely_plan();
    let logical = crate::tests::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);
    state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
    state.window_width = logical.width;
    state.window_height = logical.height;

    let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
    let bounds = ui
        .find(crate::view::ids::smart_pull::start())
        .expect("the button must still exist in the tree")
        .bounds();
    // Task 145 §2 (F2): non-degenerate first, so a `height: 0.0` result (as
    // this exact case produced pre-fix, per the doc comment above) fails
    // here rather than passing the "inside the window" check vacuously.
    assert!(
        bounds.width > 0.0 && bounds.height > 0.0,
        "\"Start getting latest\" must have real, non-degenerate bounds at \
         150% zoom in an 800x600 window (logical {logical:?}), bounds={bounds:?}"
    );
    assert!(
        bounds.y >= -0.5
            && bounds.x >= -0.5
            && bounds.y + bounds.height <= logical.height + 0.5
            && bounds.x + bounds.width <= logical.width + 0.5,
        "\"Start getting latest\" must lie wholly inside the window at 150% \
         zoom in an 800x600 window (logical {logical:?}), bounds={bounds:?}"
    );
}

/// RFC-033 Amendment A2, H1: `[Cancel] [Primary]` really sits on the
/// right of every real dialog's own card — not just a synthetic
/// `knotra-ui` surface (Review 360 H1 found every real dialog's Cancel
/// flush against the card's *left* padding instead, while the one
/// `knotra-ui` unit test checking this kept passing anyway, by the
/// accident of its own chosen widths rather than any real right-alignment
/// — see `overlay.rs`'s own `dialog_footer` doc comment for the
/// mechanism).
///
/// Every case in [`cases()`] — `dialog_footer_guard`'s original eight
/// plus one for every other `dialog_footer(` call site/state the request
/// enumerates — is checked at 100% and 150% zoom, in both languages, at
/// 800×600 and 1280×720, with a reason line wherever a case's own fields
/// put one there and without wherever they do not (the matrix's existing
/// zoom/locale/size axes already cover both, since several cases carry a
/// reason and several do not).
///
/// RFC-033 Amendment A3: the rule is "`[Cancel] [Primary]` sit together on
/// the right" — not "both lie in the right half of the card", A2's own
/// stand-in, which fails whenever the pair is wider than half a 320px
/// Small card ("Keep" + "Remove from list", "Keep fixing" + "Stop and
/// discard edits") even though those dialogs are flush right, correctly.
/// A3 replaces that check with the rule itself:
///
/// - When Cancel and Primary share a line (top edges within 1px): Primary's
///   right edge sits within 1px of the card's own right edge (measured by
///   [`knotra_ui::widget::overlay::surface_card_id`]; `sized`'s own content
///   carries no padding of its own — confirmed directly, not assumed, by
///   every passing case below sitting flush with it; `raised_card`'s token
///   padding is outside `CARD_ID`'s own bounds, not inside); Cancel's right
///   edge lies left of Primary's left edge with the gap between them equal
///   to the footer's own spacing (within 1px — nothing else sits between
///   them); both lie wholly inside the card.
/// - When they wrap onto two lines (the narrowest real widths): Cancel is
///   on the upper line and Primary on the lower; each one's own right edge
///   sits within 1px of the card's own right edge.
/// - A case with no separate Cancel (`cancel_id: None` — Cancel/Close sits
///   alone, `action_id` names it): that one control's right edge sits
///   within 1px of the card's own right edge.
///
/// Every `leading_ids` entry lies wholly left of whichever control plays
/// Cancel's role here on that control's own line, or on a line above it.
#[test]
fn right_hand_actions_sit_on_the_cards_own_right_edge_at_every_zoom_and_size() {
    const EDGE_TOLERANCE: f32 = 1.0;
    // `dialog_footer`'s own `right = row![cancel].spacing(8)` (overlay.rs).
    const FOOTER_SPACING: f32 = 8.0;

    let mut failures: Vec<String> = Vec::new();

    fn wholly_inside(label: &str, inner: Rectangle, outer: Rectangle, tol: f32) -> Option<String> {
        if inner.x + tol < outer.x
            || inner.y + tol < outer.y
            || inner.x + inner.width > outer.x + outer.width + tol
            || inner.y + inner.height > outer.y + outer.height + tol
        {
            Some(format!(
                "{label}'s bounds ({inner:?}) must lie wholly inside the card's own bounds \
                 ({outer:?})"
            ))
        } else {
            None
        }
    }

    for case in cases() {
        for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            for &zoom in &[100.0_f32, 150.0_f32] {
                for &(physical_w, physical_h) in &[(800.0_f32, 600.0_f32), (1280.0_f32, 720.0_f32)]
                {
                    let mut state = (case.build)();
                    state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
                    let logical = crate::tests::headless::logical_size_at_zoom(
                        Size::new(physical_w, physical_h),
                        zoom,
                    );
                    state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
                    state.window_width = logical.width;
                    state.window_height = logical.height;

                    let context = format!(
                        "{}: locale={locale:?} zoom={zoom}% physical={physical_w}x{physical_h} \
                         logical={logical:?}",
                        case.name
                    );

                    let mut ui =
                        crate::tests::headless::simulator(crate::view::app_view(&state), logical);

                    let Ok(card) = ui.find(knotra_ui::widget::overlay::surface_card_id()) else {
                        failures.push(format!("{context}: the card itself was not found"));
                        continue;
                    };
                    let card_bounds = card.bounds();
                    // `sized`'s own content carries no padding of its own
                    // (confirmed directly by probe, not assumed — see this
                    // function's own doc comment), so inner right equals
                    // the card's own right edge exactly.
                    let inner_right_edge = card_bounds.x + card_bounds.width;

                    let Ok(action) = ui.find(case.action_id.clone()) else {
                        failures.push(format!("{context}: action_id not found"));
                        continue;
                    };
                    let action_bounds = action.bounds();

                    // The control that plays Cancel's role here: a real,
                    // separate Cancel/Close when there is one, else
                    // `action_id` itself (Cancel/Close sits alone).
                    let (cancel_bounds, primary_bounds) = match case.cancel_id.clone() {
                        Some(cancel_id) => {
                            let Ok(cancel) = ui.find(cancel_id) else {
                                failures.push(format!("{context}: cancel_id not found"));
                                continue;
                            };
                            (cancel.bounds(), Some(action_bounds))
                        }
                        None => (action_bounds, None),
                    };

                    // `right`'s own `.wrap()` (`dialog_footer`'s own doc
                    // comment) can put Cancel and Primary on two different
                    // lines at the dialog's own narrowest real width — the
                    // same-row ordering/midpoint checks below assume one
                    // row, so they apply only when both share a top edge
                    // (same test `cancel_and_primary_share_a_top_edge_at_
                    // every_zoom_and_size` above already uses); wrapped
                    // onto separate lines, each one's own right edge is
                    // checked against the card's right edge independently
                    // instead — `right`'s `align_x(Right)` own guarantee
                    // "flush against the right edge on every line it
                    // wraps to".
                    if let Some(primary_bounds) = primary_bounds
                        && (cancel_bounds.y - primary_bounds.y).abs() <= EDGE_TOLERANCE
                    {
                        // Same line (RFC-033 Amendment A3 §2, first bullet).
                        let primary_right_edge = primary_bounds.x + primary_bounds.width;
                        if (primary_right_edge - inner_right_edge).abs() > EDGE_TOLERANCE {
                            failures.push(format!(
                                "{context}: Primary's right edge ({primary_right_edge}) must sit \
                                 within {EDGE_TOLERANCE}px of the card's own right edge \
                                 ({inner_right_edge}), card={card_bounds:?} \
                                 primary={primary_bounds:?}"
                            ));
                        }
                        let cancel_right_edge = cancel_bounds.x + cancel_bounds.width;
                        let gap = primary_bounds.x - cancel_right_edge;
                        if (gap - FOOTER_SPACING).abs() > EDGE_TOLERANCE {
                            failures.push(format!(
                                "{context}: the gap between Cancel's right edge \
                                 ({cancel_right_edge}) and Primary's left edge ({}) must equal \
                                 the footer's own spacing ({FOOTER_SPACING}px, within \
                                 {EDGE_TOLERANCE}px) — found {gap}px, cancel={cancel_bounds:?} \
                                 primary={primary_bounds:?}",
                                primary_bounds.x
                            ));
                        }
                        if let Some(msg) =
                            wholly_inside("Cancel", cancel_bounds, card_bounds, EDGE_TOLERANCE)
                        {
                            failures.push(format!("{context}: {msg}"));
                        }
                        if let Some(msg) =
                            wholly_inside("Primary", primary_bounds, card_bounds, EDGE_TOLERANCE)
                        {
                            failures.push(format!("{context}: {msg}"));
                        }
                    } else if let Some(primary_bounds) = primary_bounds {
                        // Wrapped onto two lines (RFC-033 Amendment A3 §2,
                        // second bullet): Cancel upper, Primary lower, each
                        // flush with the card's own right edge.
                        if cancel_bounds.y + EDGE_TOLERANCE >= primary_bounds.y {
                            failures.push(format!(
                                "{context}: wrapped onto two lines, Cancel must be on the upper \
                                 line and Primary on the lower, cancel={cancel_bounds:?} \
                                 primary={primary_bounds:?}"
                            ));
                        }
                        let cancel_right_edge = cancel_bounds.x + cancel_bounds.width;
                        let primary_right_edge = primary_bounds.x + primary_bounds.width;
                        if (cancel_right_edge - inner_right_edge).abs() > EDGE_TOLERANCE {
                            failures.push(format!(
                                "{context}: wrapped onto its own line, Cancel's right edge \
                                 ({cancel_right_edge}) must still sit within {EDGE_TOLERANCE}px \
                                 of the card's own right edge ({inner_right_edge}), \
                                 card={card_bounds:?} cancel={cancel_bounds:?}"
                            ));
                        }
                        if (primary_right_edge - inner_right_edge).abs() > EDGE_TOLERANCE {
                            failures.push(format!(
                                "{context}: wrapped onto its own line, Primary's right edge \
                                 ({primary_right_edge}) must still sit within {EDGE_TOLERANCE}px \
                                 of the card's own right edge ({inner_right_edge}), \
                                 card={card_bounds:?} primary={primary_bounds:?}"
                            ));
                        }
                    } else if !case.cancel_is_not_the_right_edge {
                        let edge = cancel_bounds.x + cancel_bounds.width;
                        if (edge - inner_right_edge).abs() > EDGE_TOLERANCE {
                            failures.push(format!(
                                "{context}: the one control's right edge ({edge}) must sit \
                                 within {EDGE_TOLERANCE}px of the card's own right edge \
                                 ({inner_right_edge}), card={card_bounds:?} \
                                 control={cancel_bounds:?}"
                            ));
                        }
                    }

                    for leading_id in &case.leading_ids {
                        let Ok(leading) = ui.find(leading_id.clone()) else {
                            failures.push(format!("{context}: a leading_ids entry was not found"));
                            continue;
                        };
                        let leading_bounds = leading.bounds();
                        // RFC-033 Amendment A3 §2, fourth bullet: wholly
                        // left of Cancel on Cancel's own line, or on a
                        // line above it.
                        let same_line =
                            (leading_bounds.y - cancel_bounds.y).abs() <= EDGE_TOLERANCE;
                        if same_line {
                            if leading_bounds.x + leading_bounds.width
                                > cancel_bounds.x + EDGE_TOLERANCE
                            {
                                failures.push(format!(
                                    "{context}: a leading action's right edge ({}) must lie left \
                                     of Cancel's left edge ({}) on Cancel's own line, \
                                     leading={leading_bounds:?} cancel={cancel_bounds:?}",
                                    leading_bounds.x + leading_bounds.width,
                                    cancel_bounds.x
                                ));
                            }
                        } else if leading_bounds.y + leading_bounds.height
                            > cancel_bounds.y + EDGE_TOLERANCE
                        {
                            failures.push(format!(
                                "{context}: a leading action not on Cancel's own line must sit \
                                 on a line above it, leading={leading_bounds:?} \
                                 cancel={cancel_bounds:?}"
                            ));
                        }
                    }
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} of the matrix's own cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
