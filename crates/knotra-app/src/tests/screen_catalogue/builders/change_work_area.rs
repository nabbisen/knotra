//! RFC-084 §3's "Change work area" rows not already given by
//! `dialog_footer_guard::cases_for_squeeze_check()` (which gives the
//! confirmation with uncommitted changes, "nothing found", and the done
//! result).

use crate::state::context::ContextPhase;
use crate::state::{ActiveModal, AppState};
use crate::tests::screen_catalogue::entry::Entry;
use knotra_vcs::model::operation::{
    ContextSwitchResult, ProjectOperationOutcome, ProjectOperationResult, RecoveryHint,
    RecoverySituation,
};
use knotra_vcs::model::status::{ContextCandidate, ContextList, VcsKind};
use knotra_vcs::{ContextTarget, ProjectId};

fn change_work_area_loading_list() -> AppState {
    let mut state = crate::tests::make_state();
    let project_id = ProjectId::new();
    state.active_modal = ActiveModal::Switch;
    state.context_ops.phase = ContextPhase::LoadingList(project_id);
    state
}

/// `dialog_footer_guard::case_context_switch_browsing_list` already
/// covers "nothing found" (its own candidates are empty) — this is the
/// same phase with real candidates to choose from.
fn change_work_area_list_with_candidates() -> AppState {
    let mut state = crate::tests::make_state();
    let project_id = ProjectId::new();
    state.active_modal = ActiveModal::Switch;
    state.context_ops.phase = ContextPhase::BrowsingList {
        project_id: project_id.clone(),
        list: ContextList {
            project_id,
            vcs_kind: VcsKind::Git,
            candidates: vec![
                ContextCandidate {
                    label: "main".to_owned(),
                    target: ContextTarget::GitLocalBranch {
                        name: "main".to_owned(),
                    },
                    is_current: true,
                },
                ContextCandidate {
                    label: "release/v2".to_owned(),
                    target: ContextTarget::GitLocalBranch {
                        name: "release/v2".to_owned(),
                    },
                    is_current: false,
                },
            ],
            warning: None,
        },
        search: String::new(),
    };
    state
}

/// `dialog_footer_guard::case_change_work_area` already covers the
/// confirmation with uncommitted changes (`is_dirty: true`) — this is the
/// same phase without them.
fn change_work_area_confirm_clean() -> AppState {
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Switch;
    state.context_ops.phase = ContextPhase::ConfirmSwitch {
        project_id: ProjectId::new(),
        project_name: "svc".to_owned(),
        target: ContextTarget::GitLocalBranch {
            name: "release/v2".to_owned(),
        },
        target_label: "release/v2".to_owned(),
        is_dirty: false,
        disabled_reason_key: None,
    };
    state
}

fn change_work_area_switching() -> AppState {
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Switch;
    state.context_ops.phase = ContextPhase::Switching {
        target_label: "release/v2".to_owned(),
    };
    state
}

fn change_work_area_done(success: bool, details_open: bool) -> AppState {
    change_work_area_done_with_hint(
        success,
        details_open,
        (!success).then_some((RecoverySituation::SwitchFailed, Vec::new())),
    )
}

/// `app/context.rs`'s own `handle_context`: a failed switch always ends
/// up with a hint through `shared::apply_recovery_result_rule` — a
/// specific one (`blocked_context_switch_hint`, for a dirty working tree
/// found right before switching) or its generic `SwitchFailed` default,
/// never `None`. Models `app/context.rs`'s own
/// `blocked_context_switch_hint`/`blocked_context_switch_result`.
fn change_work_area_done_with_hint(
    success: bool,
    details_open: bool,
    hint: Option<(RecoverySituation, Vec<String>)>,
) -> AppState {
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Switch;
    state.show_op_details = details_open;
    let project_id = ProjectId::new();
    let outcome = if success {
        ProjectOperationOutcome::Succeeded
    } else {
        ProjectOperationOutcome::Failed
    };
    state.context_ops.phase = ContextPhase::Done(ContextSwitchResult {
        project_id: project_id.clone(),
        project_name: "svc".to_owned(),
        target: "release/v2".to_owned(),
        operation_result: ProjectOperationResult {
            project_id: project_id.clone(),
            project_name: Some("svc".to_owned()),
            outcome,
            success,
            skip_reason: None,
            commands_executed: Vec::new(),
            stdout: String::new(),
            stderr: String::new(),
            exit_code: Some(if success { 0 } else { 1 }),
            error_message: (!success).then(|| "failed".to_owned()),
        },
        recovery_hint: hint.map(|(situation_kind, suggested_commands)| RecoveryHint {
            project_id,
            situation: "SENTINEL-situation-never-drawn".to_owned(),
            situation_kind: Some(situation_kind),
            suggested_commands,
            see_also: None,
        }),
    });
    state
}

pub(in crate::tests::screen_catalogue) fn entries() -> Vec<Entry> {
    vec![
        Entry::new(
            "change-work-area-loading-list",
            change_work_area_loading_list,
        ),
        Entry::new(
            "change-work-area-list-with-candidates",
            change_work_area_list_with_candidates,
        ),
        Entry::new(
            "change-work-area-confirm-clean",
            change_work_area_confirm_clean,
        ),
        Entry::new("change-work-area-switching", change_work_area_switching),
        Entry::new("change-work-area-failed", || {
            change_work_area_done(false, false)
        }),
        Entry::new("change-work-area-failed-details-open", || {
            change_work_area_done(false, true)
        }),
        Entry::new("change-work-area-blocked-by-changes", || {
            change_work_area_done_with_hint(
                false,
                false,
                Some((RecoverySituation::SwitchBlockedByChanges, Vec::new())),
            )
        }),
    ]
}
