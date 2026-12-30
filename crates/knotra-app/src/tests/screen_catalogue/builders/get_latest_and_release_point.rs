//! RFC-084 §3's "Get latest" (Sync Center) and "Save a release point" (Freezer)
//! rows not already given by `dialog_footer_guard::cases_for_squeeze_check()`.

use crate::state::sync::{ProjectOutcome, SyncPhase, SyncResult};
use crate::state::{ActiveModal, AppState, OperationOwner};
use crate::tests::screen_catalogue::entry::{Entry, fixed_time};
use knotra_vcs::model::operation::{
    FreezeBlocker, FreezeOutcome, FreezeResult, FreezeValidation, FreezeValidationEntry,
    ProjectOperationOutcome, ProjectOperationResult, RecoveryHint, RecoverySituation,
    SmartPullDisposition, SmartPullPlan, SmartPullPlanEntry, SmartPullProgress,
    SmartPullSkipReason,
};
use knotra_vcs::{OperationId, ProjectId};

fn get_latest_plan_with_skip_reasons() -> AppState {
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Pull;
    let reasons = [
        SmartPullSkipReason::Deselected,
        SmartPullSkipReason::NoUpstream,
        SmartPullSkipReason::Conflict,
        SmartPullSkipReason::MissingStatus,
        SmartPullSkipReason::ProjectNotFound,
    ];
    let entries = reasons
        .into_iter()
        .enumerate()
        .map(|(i, reason)| SmartPullPlanEntry {
            project_id: ProjectId::new(),
            project_name: format!("project-{i}"),
            is_dirty: false,
            has_conflict: reason == SmartPullSkipReason::Conflict,
            skip_reason: Some(reason),
            disposition: SmartPullDisposition::Excluded,
        })
        .collect();
    state.sync.phase = SyncPhase::AwaitingConfirm(SmartPullPlan {
        id: OperationId::new(),
        entries,
    });
    state
}

fn sync_planning() -> AppState {
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Pull;
    state.sync.phase = SyncPhase::Planning;
    state
}

fn sync_retry_preparing() -> AppState {
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Pull;
    state.sync.phase = SyncPhase::RetryPreparing;
    state
}

fn sync_fetch_running() -> AppState {
    let mut state = crate::tests::make_state();
    // Without this, `top_layer` never shows the Get Latest overlay at all
    // (it reads `state.active_modal`, not `state.sync.phase`), and this
    // entry silently drew the plain dashboard — found only by diffing
    // rendered PNGs, the same class of miss `history.rs`'s `base_state`
    // had for `state.screen`.
    state.active_modal = ActiveModal::Pull;
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::BulkFetch)
        .expect("a fresh interlock has no active lease yet");
    state.sync.phase = SyncPhase::FetchRunning {
        operation_id: OperationId::new(),
        lease_id,
        started_at: fixed_time(),
        total: 5,
        done: 2,
        completed: Vec::new(),
        operation_results: Vec::new(),
    };
    state
}

/// RFC-084 Amendment A1 §2: "0 of 0 done" (an empty plan) replaced with
/// a believable one -- one project already done, two still waiting --
/// so the picture shows what `PullRunning`'s own view actually draws for
/// a plan under way: a progress count that is not "0 of 0", a done row
/// and waiting rows.
fn sync_pull_running() -> AppState {
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Pull;
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::SmartPullExecution)
        .expect("a fresh interlock has no active lease yet");
    let done_project_id = ProjectId::new();
    let entries = vec![
        SmartPullPlanEntry {
            project_id: done_project_id.clone(),
            project_name: "project-0".to_owned(),
            is_dirty: false,
            has_conflict: false,
            skip_reason: None,
            disposition: SmartPullDisposition::Pull,
        },
        SmartPullPlanEntry {
            project_id: ProjectId::new(),
            project_name: "project-1".to_owned(),
            is_dirty: false,
            has_conflict: false,
            skip_reason: None,
            disposition: SmartPullDisposition::Pull,
        },
        SmartPullPlanEntry {
            project_id: ProjectId::new(),
            project_name: "project-2".to_owned(),
            is_dirty: false,
            has_conflict: false,
            skip_reason: None,
            disposition: SmartPullDisposition::Pull,
        },
    ];
    let completed = vec![SmartPullProgress {
        project_id: done_project_id.clone(),
        project_name: "project-0".to_owned(),
        result: ProjectOperationResult {
            project_id: done_project_id,
            project_name: Some("project-0".to_owned()),
            outcome: ProjectOperationOutcome::Succeeded,
            success: true,
            skip_reason: None,
            commands_executed: vec!["git pull --ff-only".to_owned()],
            stdout: String::new(),
            stderr: String::new(),
            exit_code: Some(0),
            error_message: None,
        },
        recovery_hint: None,
    }];
    state.sync.phase = SyncPhase::PullRunning {
        plan: SmartPullPlan {
            id: OperationId::new(),
            entries,
        },
        lease_id,
        started_at: fixed_time(),
        completed,
    };
    state
}

/// RFC-084 Amendment A1 §2: a `Failed`/`Skipped` project here carries the
/// same fields `app/background/smart_pull.rs`'s own completion handling
/// gives a real one -- a step (`recovery_hint`, shown always), a reason
/// (`error_message`, under Show details) and the commands that ran
/// (`commands_executed`, under Show details) for `Failed`; a real code
/// (`skip_reason`) for `Skipped`. `Succeeded` carries none of these,
/// same as production.
fn sync_done(outcomes: &[ProjectOperationOutcome], details_open: bool) -> AppState {
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Pull;
    state.show_op_details = details_open;
    let per_project = outcomes
        .iter()
        .enumerate()
        .map(|(i, outcome)| match outcome {
            ProjectOperationOutcome::Failed => ProjectOutcome {
                project_name: format!("project-{i}"),
                outcome: outcome.clone(),
                skip_reason: None,
                commands_executed: vec!["git fetch origin".to_owned()],
                stderr: String::new(),
                error_message: Some("checking the shared source for updates failed".to_owned()),
                recovery_hint: Some(RecoveryHint {
                    project_id: ProjectId::new(),
                    situation: "SENTINEL-situation-never-drawn".to_owned(),
                    situation_kind: Some(RecoverySituation::GetLatestFailed),
                    suggested_commands: vec!["git fetch origin".to_owned()],
                    see_also: None,
                }),
            },
            ProjectOperationOutcome::Skipped => ProjectOutcome {
                project_name: format!("project-{i}"),
                outcome: outcome.clone(),
                skip_reason: Some(SmartPullSkipReason::Conflict.code().to_owned()),
                commands_executed: Vec::new(),
                stderr: String::new(),
                error_message: None,
                recovery_hint: None,
            },
            ProjectOperationOutcome::Succeeded => ProjectOutcome {
                project_name: format!("project-{i}"),
                outcome: outcome.clone(),
                skip_reason: None,
                commands_executed: Vec::new(),
                stderr: String::new(),
                error_message: None,
                recovery_hint: None,
            },
        })
        .collect();
    state.sync.phase = SyncPhase::Done(SyncResult { per_project });
    state
}

/// One of the ten `RecoverySituation` hand-listed variants this catalogue
/// actually pictures, by one real path — `SyncResult`'s own
/// `ProjectOutcome.recovery_hint` (`app/sync.rs`'s own completion
/// handling), the same way `history-entry-open-with-failure` pictures
/// `HistorySplit` through a different window.
/// One real path for each of five `RecoverySituation` variants Get latest
/// safely's own result row can carry — `app/sync.rs`'s own
/// `apply_recovery_result_rule` (the generic `GetLatestFailed` default)
/// and `knotra-vcs`'s `git.rs`/`jj.rs` `smart_pull` (the rest), each
/// passed through to `ProjectOutcome.recovery_hint` unchanged, the same
/// way `history-entry-open-with-failure` pictures `HistorySplit` through
/// a different window.
fn get_latest_done_with_situation(
    situation_kind: RecoverySituation,
    suggested_commands: Vec<String>,
) -> AppState {
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Pull;
    state.sync.phase = SyncPhase::Done(SyncResult {
        per_project: vec![ProjectOutcome {
            project_name: "project-0".to_owned(),
            outcome: ProjectOperationOutcome::Failed,
            skip_reason: None,
            commands_executed: Vec::new(),
            stderr: String::new(),
            error_message: Some("checking the shared source for updates failed".to_owned()),
            recovery_hint: Some(RecoveryHint {
                project_id: ProjectId::new(),
                situation: "SENTINEL-situation-never-drawn".to_owned(),
                situation_kind: Some(situation_kind),
                suggested_commands,
                see_also: None,
            }),
        }],
    });
    state
}

fn release_point_validating() -> AppState {
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Tag;
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::FreezeValidation)
        .expect("a fresh interlock has no active lease yet");
    state.freezer.phase = crate::state::freezer::FreezerPhase::Validating { lease_id };
    state
}

fn release_point_executing() -> AppState {
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Tag;
    state.freezer.phase = crate::state::freezer::FreezerPhase::Executing;
    state
}

fn release_point_every_blocker() -> AppState {
    let blockers = [
        FreezeBlocker::UnresolvedConflict,
        FreezeBlocker::ReadyToFinish,
        FreezeBlocker::UncommittedChanges,
        FreezeBlocker::NameInUse,
    ];
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Tag;
    let entries = blockers
        .into_iter()
        .enumerate()
        .map(|(i, blocker)| FreezeValidationEntry {
            project_id: ProjectId::new(),
            project_name: format!("project-{i}"),
            notes: Vec::new(),
            blockers: vec![blocker],
        })
        .collect();
    state.freezer.phase = crate::state::freezer::FreezerPhase::ValidationReady(FreezeValidation {
        freeze_name: "v1.0.0".to_owned(),
        entries,
    });
    state
}

/// `TopologyPhase` is never itself drawn (no `view` code reads it) — only
/// its effect, `freezer.impact_warnings`/`topology_checked`, computed from
/// a `Ready` graph the same way `app/background/freeze.rs` itself does
/// (`TopologyState::warnings_for`), rather than written by hand here.
fn release_point_with_impact_warnings() -> AppState {
    use knotra_vcs::ImpactWarning;
    use knotra_vcs::model::topology::{DependencyEdge, DependencyGraph};

    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Tag;
    state.topology.phase = crate::state::topology::TopologyPhase::Ready(DependencyGraph {
        edges: vec![DependencyEdge {
            from_project_id: ProjectId::new(),
            from_project_name: "service-api".to_owned(),
            to_project_name: "shared-lib".to_owned(),
            version_req: "^1.2".to_owned(),
            is_path_dep: true,
        }],
    });
    let entries = vec![FreezeValidationEntry {
        project_id: ProjectId::new(),
        project_name: "shared-lib".to_owned(),
        notes: Vec::new(),
        blockers: Vec::new(),
    }];
    let validation = FreezeValidation {
        freeze_name: "v1.0.0".to_owned(),
        entries,
    };
    let (impact_warnings, topology_checked): (Vec<ImpactWarning>, bool) =
        state.topology.warnings_for(&validation);
    state.freezer.impact_warnings = impact_warnings;
    state.freezer.topology_checked = topology_checked;
    state.freezer.phase = crate::state::freezer::FreezerPhase::ValidationReady(validation);
    state
}

fn release_point_done_with_outcome(outcome: FreezeOutcome) -> AppState {
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Tag;
    state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
        freeze_name: "v1.0.0".to_owned(),
        project_results: vec![],
        outcome,
    });
    state
}

/// One real path for each of the two `RecoverySituation` variants a
/// release point's own result row can carry — modelled on
/// `view/overlays/freezer/tests.rs`'s own `rollback_with_recovery_hint`
/// and `rollback_failed_state` fixtures.
fn release_point_done_with_hint(
    outcome: FreezeOutcome,
    situation_kind: RecoverySituation,
    suggested_commands: Vec<String>,
) -> AppState {
    use knotra_vcs::model::operation::FreezeProjectResult;

    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Tag;
    let project_id = ProjectId::new();
    let mut project_results = vec![FreezeProjectResult {
        project_id: project_id.clone(),
        project_name: "billing-service".to_owned(),
        success: false,
        commands_executed: Vec::new(),
        stdout: String::new(),
        stderr: "fatal: could not create tag\n".to_owned(),
        rollback_attempted: outcome == FreezeOutcome::RollbackFailed,
        rollback_succeeded: (outcome == FreezeOutcome::RollbackFailed).then_some(false),
        recovery_hint: Some(RecoveryHint {
            project_id,
            situation: "SENTINEL-situation-never-drawn".to_owned(),
            situation_kind: Some(situation_kind),
            suggested_commands,
            see_also: None,
        }),
        error_message: None,
    }];
    // RFC-084 Amendment A1 §2: an atomic freeze's own rollback is never
    // only the failed project -- every project this freeze had already
    // saved gets undone with it. `RolledBack` means that undo succeeded,
    // so this second project shows exactly that: saved, then undone.
    if outcome == FreezeOutcome::RolledBack {
        project_results.push(FreezeProjectResult {
            project_id: ProjectId::new(),
            project_name: "web-frontend".to_owned(),
            success: true,
            commands_executed: vec!["git tag v1.0.0".to_owned()],
            stdout: String::new(),
            stderr: String::new(),
            rollback_attempted: true,
            rollback_succeeded: Some(true),
            recovery_hint: None,
            error_message: None,
        });
    }
    state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
        freeze_name: "v1.0.0".to_owned(),
        project_results,
        outcome,
    });
    state
}

/// RFC-084 Amendment A1 §3: the field states "enter a name" before
/// anything has been typed -- `case_freezer_idle`'s own name is already
/// valid, so this state is otherwise missing from the catalogue.
fn release_point_idle_empty_name() -> AppState {
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Tag;
    state.freezer.phase = crate::state::freezer::FreezerPhase::Idle;
    state.freezer.freeze_name = String::new();
    state
}

/// RFC-084 Amendment A1 §3: a name that was typed but breaks a rule
/// (`release_point_name_problem`'s `InvalidCharacter`) gets its own
/// "fix the name" reason, distinct from an empty field's.
fn release_point_idle_disallowed_name() -> AppState {
    let mut state = crate::tests::make_state();
    state.active_modal = ActiveModal::Tag;
    state.freezer.phase = crate::state::freezer::FreezerPhase::Idle;
    state.freezer.freeze_name = "v1.0.0!".to_owned();
    state
}

/// RFC-084 Amendment A1 §3: the release point's own result with
/// "Show details" open, so the failed project's commands and stderr are
/// visible, not only its always-shown step and reason.
fn release_point_done_details_open() -> AppState {
    let mut state = release_point_done_with_hint(
        FreezeOutcome::RollbackFailed,
        RecoverySituation::ReleasePointNotRemoved,
        vec!["git tag -d v1.0.0".to_owned()],
    );
    state.show_op_details = true;
    state
}

pub(in crate::tests::screen_catalogue) fn entries() -> Vec<Entry> {
    use ProjectOperationOutcome::{Failed, Skipped, Succeeded};

    vec![
        Entry::new(
            "get-latest-plan-with-skip-reasons",
            get_latest_plan_with_skip_reasons,
        ),
        Entry::new("get-latest-planning", sync_planning),
        Entry::new("get-latest-retry-preparing", sync_retry_preparing),
        Entry::new("get-latest-fetch-running", sync_fetch_running),
        Entry::new("get-latest-pull-running", sync_pull_running),
        Entry::new("get-latest-done-all-succeeded", || {
            sync_done(&[Succeeded, Succeeded], false)
        }),
        Entry::new("get-latest-done-some-failed", || {
            sync_done(&[Succeeded, Failed, Succeeded], false)
        }),
        Entry::new("get-latest-done-some-skipped", || {
            sync_done(&[Succeeded, Skipped, Failed], false)
        }),
        Entry::new("get-latest-done-details-open", || {
            sync_done(&[Succeeded, Failed], true)
        }),
        Entry::new("get-latest-done-fetch-failed", || {
            get_latest_done_with_situation(
                RecoverySituation::FetchFailed,
                vec!["git fetch origin".to_owned()],
            )
        }),
        Entry::new("get-latest-done-work-not-restored", || {
            get_latest_done_with_situation(RecoverySituation::WorkNotRestored, Vec::new())
        }),
        Entry::new("get-latest-done-work-not-found", || {
            get_latest_done_with_situation(
                RecoverySituation::WorkNotFound,
                vec!["git stash list".to_owned()],
            )
        }),
        Entry::new("get-latest-done-generic-failure", || {
            get_latest_done_with_situation(RecoverySituation::GetLatestFailed, Vec::new())
        }),
        Entry::new("get-latest-done-choice-needed-after-update", || {
            get_latest_done_with_situation(
                RecoverySituation::ChoiceNeededAfterUpdate,
                vec!["jj status".to_owned(), "jj resolve".to_owned()],
            )
        }),
        Entry::new(
            "release-point-idle-empty-name",
            release_point_idle_empty_name,
        ),
        Entry::new(
            "release-point-idle-disallowed-name",
            release_point_idle_disallowed_name,
        ),
        Entry::new("release-point-validating", release_point_validating),
        Entry::new("release-point-executing", release_point_executing),
        Entry::new("release-point-every-blocker", release_point_every_blocker),
        Entry::new(
            "release-point-with-impact-warnings",
            release_point_with_impact_warnings,
        ),
        Entry::new("release-point-done-rolled-back", || {
            release_point_done_with_hint(
                FreezeOutcome::RolledBack,
                RecoverySituation::ReleasePointNotSaved,
                Vec::new(),
            )
        }),
        Entry::new("release-point-done-rollback-failed", || {
            release_point_done_with_hint(
                FreezeOutcome::RollbackFailed,
                RecoverySituation::ReleasePointNotRemoved,
                vec!["git tag -d v1.0.0".to_owned()],
            )
        }),
        Entry::new("release-point-done-nothing-done", || {
            release_point_done_with_outcome(FreezeOutcome::NothingDone)
        }),
        Entry::new(
            "release-point-done-details-open",
            release_point_done_details_open,
        ),
    ]
}
