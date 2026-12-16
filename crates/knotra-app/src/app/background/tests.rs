use super::*;
use knotra_vcs::{Project, Workspace, model::operation::RetryExclusionReason};

/// Task 103: `skipped_retry_result` is the one construction site that
/// starts with only an id and must look the name up —
/// `AppState::find_project_name`, across every workspace, not only the
/// active one. Both outcomes it can reach: found, and genuinely absent
/// (never an empty string either way).
#[test]
fn skipped_retry_result_resolves_the_project_name_or_none() {
    let project = Project::new("dirty-1", "/tmp/dirty-1");
    let mut workspace = Workspace::new("Demo");
    workspace.projects.push(project.clone());
    let mut state = AppState::new(crate::config::AppConfig::default());
    state.all_workspaces = vec![workspace];

    let found = RetryExclusion {
        project_id: project.id.clone(),
        reason: RetryExclusionReason::ProjectPathMissing,
    };
    let result = skipped_retry_result(&state, &found);
    assert_eq!(result.project_name.as_deref(), Some("dirty-1"));

    let missing = RetryExclusion {
        project_id: knotra_vcs::ProjectId::new(),
        reason: RetryExclusionReason::NotInActiveWorkspace,
    };
    let result = skipped_retry_result(&state, &missing);
    assert_eq!(result.project_name, None);
}

/// RFC-081 D9 S2: "the retry builds its plan from fresh state" — a
/// project that was eligible for retry (its earlier failure had
/// nothing to do with a conflict) but whose *freshly read* status now
/// shows one (something else changed it meanwhile) must be excluded,
/// never pulled, by the plan the retry preparation produces. This
/// proves `smart_pull_retry_status_ready`'s own `build_plan` call sees
/// the fresh status (not a stale cached one) and that `build_plan`'s
/// S2 ordering (fixed in this same commit) is what the retry path
/// actually exercises, not only `state::sync`'s unit tests.
#[test]
fn retry_status_ready_excludes_a_project_whose_fresh_status_now_needs_a_choice() {
    use crate::state::{
        ActiveModal, LatestOpState,
        sync::{RetryPreparationId, SmartPullRetryPreparation, SyncPhase},
    };
    use knotra_vcs::model::status::{
        ConflictStatus, ProjectStatus, RemoteStatus, RepositoryIdentity, VcsKind, WorkingTreeStatus,
    };

    let project = Project::new("Alpha", "/tmp/alpha");
    let id = project.id.clone();
    let mut state = AppState::new(crate::config::AppConfig::default());
    let workspace = Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    };
    let workspace_id = workspace.id;
    state.workspace = Some(workspace);
    state.active_modal = ActiveModal::Pull;

    let lease_id = crate::state::OperationLeaseId(9001);
    let request_id = RetryPreparationId(1);
    let source_operation_id = knotra_vcs::OperationId::new();
    state.activity.latest = LatestOpState::Completed {
        log: knotra_vcs::model::operation::OperationLog {
            result: knotra_vcs::model::operation::OperationResult {
                operation_id: source_operation_id,
                kind: OperationKind::Fetch,
                started_at: jiff::Timestamp::now(),
                finished_at: jiff::Timestamp::now(),
                per_project: Vec::new(),
                rollback_attempted: false,
                rollback_succeeded: None,
            },
            recovery_hints: Vec::new(),
        },
        retry: crate::state::RetryAvailability::NotApplicable,
    };
    state.sync.phase = SyncPhase::RetryPreparing;
    state.sync.retry_preparation = Some(SmartPullRetryPreparation {
        id: request_id,
        workspace_id,
        source_operation_id,
        lease_id,
        eligible_ids: vec![id.clone()],
        exclusions: Vec::new(),
    });

    let fresh_status = ProjectStatus {
        project_id: id,
        identity: RepositoryIdentity {
            path: "/tmp/alpha".into(),
            vcs_kind: VcsKind::Git,
        },
        context: None,
        remote: RemoteStatus {
            upstream: Some("origin/main".to_owned()),
            ..RemoteStatus::default()
        },
        working_tree: WorkingTreeStatus::default(),
        conflict: ConflictStatus {
            has_conflict: true,
            conflict_count: Some(1),
            detection_unavailable: false,
        },
        refreshed_at: jiff::Timestamp::now(),
        read_error: None,
    };

    let _ = smart_pull::smart_pull_retry_status_ready(
        &mut state,
        request_id,
        workspace_id,
        lease_id,
        vec![fresh_status],
    );

    let SyncPhase::AwaitingConfirm(plan) = &state.sync.phase else {
        panic!(
            "expected AwaitingConfirm with a real plan, got {:?}",
            state.sync.phase
        );
    };
    assert_eq!(plan.entries.len(), 1);
    assert_eq!(
        plan.entries[0].disposition,
        knotra_vcs::model::operation::SmartPullDisposition::Excluded,
        "a project whose fresh status needs a choice must never be planned to pull"
    );
    assert_eq!(
        plan.entries[0].skip_reason,
        Some(knotra_vcs::model::operation::SmartPullSkipReason::Conflict)
    );
}
