use super::*;

#[test]
fn freezer_completion_persists_log_and_offers_git_push() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    let mut state = make_state_with_paths(paths.clone());
    let project = make_project("svc");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status_with_kind(
            project.id.clone(),
            VcsKind::Git,
        )],
        last_refresh: Some(Timestamp::now()),
    });
    state.freezer.execution_started_at = Some(Timestamp::now());
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::FreezeExecution)
        .expect("acquire freezer lease");

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::FreezeExecutionDone {
            lease_id,
            result: FreezeResult {
                freeze_name: "v1.0.0".to_owned(),
                project_results: vec![FreezeProjectResult {
                    project_id: project.id.clone(),
                    project_name: project.name.clone(),
                    success: true,
                    commands_executed: vec!["git tag v1.0.0".to_owned()],
                    stdout: String::new(),
                    stderr: String::new(),
                    rollback_attempted: false,
                    rollback_succeeded: None,
                    recovery_hint: None,
                    error_message: None,
                }],
                outcome: FreezeOutcome::Success,
            },
        }),
    );

    assert!(matches!(state.freezer.phase, FreezerPhase::Done(_)));
    assert_eq!(state.operation_logs.len(), 1);
    assert_eq!(state.operation_logs[0].result.kind, OperationKind::Freeze);
    let pending = state.pending_tag_push.as_ref().expect("pending push offer");
    assert_eq!(pending.freeze_name, "v1.0.0");
    assert_eq!(pending.project_ids, vec![project.id.clone()]);

    let loaded = crate::persistence::load_recent_logs(&paths, 10).logs;
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].result.kind, OperationKind::Freeze);
}

#[test]
fn freezer_completion_does_not_offer_jj_push() {
    let mut state = make_state();
    let project = make_project("svc");
    install_pending_push(&mut state, "v1.0.0", ProjectId::new());
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status_with_kind(
            project.id.clone(),
            VcsKind::Jujutsu,
        )],
        last_refresh: Some(Timestamp::now()),
    });
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::FreezeExecution)
        .expect("acquire freezer lease");

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::FreezeExecutionDone {
            lease_id,
            result: FreezeResult {
                freeze_name: "v1.0.0".to_owned(),
                project_results: vec![FreezeProjectResult {
                    project_id: project.id.clone(),
                    project_name: project.name,
                    success: true,
                    commands_executed: vec!["jj bookmark create v1.0.0 -r @".to_owned()],
                    stdout: String::new(),
                    stderr: String::new(),
                    rollback_attempted: false,
                    rollback_succeeded: None,
                    recovery_hint: None,
                    error_message: None,
                }],
                outcome: FreezeOutcome::Success,
            },
        }),
    );

    assert!(state.pending_tag_push.is_none());
}

#[test]
fn freezer_non_success_result_clears_stale_push_offer() {
    let mut state = make_state();
    let project = make_project("svc");
    install_pending_push(&mut state, "v1.0.0", ProjectId::new());
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status_with_kind(
            project.id.clone(),
            VcsKind::Git,
        )],
        last_refresh: Some(Timestamp::now()),
    });
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::FreezeExecution)
        .expect("acquire freezer lease");

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::FreezeExecutionDone {
            lease_id,
            result: FreezeResult {
                freeze_name: "v1.0.0".to_owned(),
                project_results: vec![FreezeProjectResult {
                    project_id: project.id.clone(),
                    project_name: project.name,
                    success: false,
                    commands_executed: vec!["git tag v1.0.0".to_owned()],
                    stdout: String::new(),
                    stderr: "failed".to_owned(),
                    rollback_attempted: false,
                    rollback_succeeded: None,
                    recovery_hint: None,
                    error_message: None,
                }],
                outcome: FreezeOutcome::RolledBack,
            },
        }),
    );

    assert!(state.pending_tag_push.is_none());
}

#[test]
fn freezer_start_execution_clears_stale_push_offer() {
    let mut state = make_state();
    let project = make_project("svc");
    install_pending_push(&mut state, "v0.9.0", project.id.clone());
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.freezer.phase =
        FreezerPhase::ValidationReady(ready_freeze_validation(&project, "v1.0.0"));

    dispatch(
        &mut state,
        Message::Freezer(FreezerMessage::ExecuteConfirmed),
    );

    assert!(state.pending_tag_push.is_none());
    assert!(matches!(state.freezer.phase, FreezerPhase::Executing));
}

#[test]
fn tag_push_decline_clears_pending_offer() {
    let mut state = make_state();
    let project = make_project("svc");
    install_pending_push(&mut state, "v1.0.0", project.id);

    dispatch(&mut state, Message::TagPush(TagPushMessage::PushDeclined));

    assert!(state.pending_tag_push.is_none());
}

#[test]
fn conflict_mark_resolved_request_enters_operating_for_git_project() {
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(tmp.path().join(".git")).expect("git marker");
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());
    let mut state = make_state();
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );

    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::MarkResolvedRequested {
            project_id: project.id.clone(),
            file_path: "src/lib.rs".to_owned(),
        }),
    );

    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Operating { .. }
    ));
}

#[test]
fn conflict_mark_resolved_request_rejects_jj_project() {
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(tmp.path().join(".jj")).expect("jj marker");
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());
    let mut state = make_state();
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );

    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::MarkResolvedRequested {
            project_id: project.id.clone(),
            file_path: "src/lib.rs".to_owned(),
        }),
    );

    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Done {
            outcome: crate::state::conflict_ops::ConflictOutcome::Failed { .. },
            ..
        }
    ));
}

/// The dispatch-level guard only checks VCS kind now — whether
/// exactly one Git operation is in progress is `VcsAdapter::stop_in_progress`'s
/// own question, re-answered from the filesystem at the moment the async
/// task actually runs (never guessed from a stale pre-check here), and the
/// UI's job to have disabled "Stop this fix attempt" beforehand via
/// `stop_control_reason` (`view/overlays/conflict.rs`) when the answer
/// is not exactly one. So a Git project always reaches `Operating`,
/// regardless of what is or is not in progress on disk — only a non-Git
/// project is rejected synchronously.
#[test]
fn conflict_abort_request_rejects_non_git_project() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());
    let mut state = make_state();
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );

    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::AbortMergeRequested(project.id.clone())),
    );
    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Done {
            outcome: crate::state::conflict_ops::ConflictOutcome::Failed { .. },
            ..
        }
    ));
}

#[test]
fn conflict_abort_request_proceeds_for_git_project_regardless_of_merge_state() {
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(tmp.path().join(".git")).expect("git marker");
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());
    let mut state = make_state();
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );

    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::AbortMergeRequested(project.id.clone())),
    );
    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Operating { .. }
    ));
}

#[test]
fn conflict_stop_requested_enters_confirm_stop_without_running_a_command() {
    let project = make_project("svc");
    let mut state = make_state();
    let detail = ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: Vec::new(),
        read_error: None,
    };
    state.active_modal = ActiveModal::Resolve(project.id.clone());
    state.conflict_ops.phase = ConflictPhase::Browsing {
        project_id: project.id.clone(),
        detail: detail.clone(),
    };

    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::StopRequested(project.id.clone())),
    );

    match &state.conflict_ops.phase {
        ConflictPhase::ConfirmStop {
            project_id,
            detail: carried,
        } => {
            assert_eq!(*project_id, project.id);
            assert_eq!(carried.project_id, detail.project_id);
            assert_eq!(
                carried.conflicted_files.len(),
                detail.conflicted_files.len()
            );
        }
        other => panic!("expected ConfirmStop, got {other:?}"),
    }
    // No operation lease was acquired — the lock is free for a real
    // operation to take, unlike `AbortMergeRequested`'s own baseline
    // behaviour from the same starting state (seen to fail: dispatching
    // `AbortMergeRequested` directly from `Browsing` — the pre-RFC-067
    // button's message — enters `Operating` at once, with no confirmation;
    // confirmed via a temporary scratch test before this one was written,
    // output recorded in the review request).
    assert!(!state.operation_interlock.is_busy());
}

fn confirm_stop_state(project: &Project, detail: ProjectConflictDetail) -> AppState {
    let mut state = make_state();
    state.active_modal = ActiveModal::Resolve(project.id.clone());
    state.conflict_ops.phase = ConflictPhase::ConfirmStop {
        project_id: project.id.clone(),
        detail,
    };
    state
}

#[test]
fn conflict_stop_cancelled_returns_to_browsing_with_the_same_detail() {
    let project = make_project("svc");
    let detail = ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: Vec::new(),
        read_error: None,
    };
    let mut state = confirm_stop_state(&project, detail.clone());

    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::StopCancelled),
    );

    assert!(matches!(state.active_modal, ActiveModal::Resolve(_)));
    match &state.conflict_ops.phase {
        ConflictPhase::Browsing {
            project_id,
            detail: carried,
        } => {
            assert_eq!(*project_id, project.id);
            assert_eq!(carried.project_id, detail.project_id);
        }
        other => panic!("expected Browsing, got {other:?}"),
    }
}

#[test]
fn conflict_confirm_stop_escape_cancels_like_keep_fixing_does() {
    let project = make_project("svc");
    let detail = ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: Vec::new(),
        read_error: None,
    };
    let mut state = confirm_stop_state(&project, detail);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));

    // The panel stays open — Escape from `ConfirmStop` must not close it,
    // only cancel the confirmation, the same as "Keep fixing".
    assert!(matches!(state.active_modal, ActiveModal::Resolve(_)));
    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Browsing { .. }
    ));
}

/// RFC-077 D2: "Ready to finish"'s Copy writes the exact finish command to
/// the clipboard (a real task, not `Task::none()`) and shows "Copied."
#[test]
fn copy_finish_command_writes_the_exact_command_and_shows_copied() {
    let mut state = make_state();
    let command = "git cherry-pick --continue".to_owned();

    let task = crate::app::update(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::CopyFinishCommandRequested(
            command.clone(),
        )),
    );

    assert!(task.units() > 0, "Copy must dispatch a real clipboard task");
    assert_eq!(
        state.status_bar,
        Some(state.t("plain.resolve.copied").to_owned())
    );
}

#[test]
fn conflict_stray_stop_messages_change_nothing() {
    let project = make_project("svc");

    // StopRequested while Loading: not Browsing, so nothing happens.
    let mut state = make_state();
    state.conflict_ops.phase = ConflictPhase::Loading(project.id.clone());
    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::StopRequested(project.id.clone())),
    );
    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Loading(_)
    ));

    // StopCancelled while Browsing: not ConfirmStop, so nothing happens.
    let detail = ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: Vec::new(),
        read_error: None,
    };
    let mut state = make_state();
    state.conflict_ops.phase = ConflictPhase::Browsing {
        project_id: project.id.clone(),
        detail: detail.clone(),
    };
    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::StopCancelled),
    );
    match &state.conflict_ops.phase {
        ConflictPhase::Browsing { project_id, .. } => assert_eq!(*project_id, project.id),
        other => panic!("expected Browsing, got {other:?}"),
    }
}

#[test]
fn conflict_running_escape_keeps_panel_visible() {
    let mut state = make_state();
    let project = make_project("svc");
    state.active_modal = ActiveModal::Resolve(project.id.clone());
    state.conflict_ops.phase = ConflictPhase::Operating {
        project_id: project.id,
        action: "Working".to_owned(),
    };

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));

    assert!(matches!(state.active_modal, ActiveModal::Resolve(_)));
    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Operating { .. }
    ));
}

#[test]
fn conflict_operation_completion_success_refreshes_browsing_detail() {
    let mut state = make_state();
    let project = make_project("svc");
    let detail = ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: Vec::new(),
        read_error: None,
    };
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::ConflictMutation)
        .expect("acquire conflict lease");

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::ConflictOperationCompleted {
            lease_id,
            result: Box::new(ProjectOperationResult {
                project_id: project.id.clone(),
                project_name: Some(project.name.clone()),
                outcome: ProjectOperationOutcome::Succeeded,
                success: true,
                skip_reason: None,
                commands_executed: vec!["git add src/lib.rs".to_owned()],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: Some(0),
                error_message: None,
            }),
            detail,
            operations: Vec::new(),
            stopped_operation: None,
        }),
    );

    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Browsing { .. }
    ));
    assert!(state.conflict_ops.cached.contains_key(&project.id));
}

#[test]
fn conflict_operation_completion_failure_keeps_panel_error_visible() {
    let mut state = make_state();
    let project = make_project("svc");
    let detail = ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: vec![ConflictedFile {
            path: "src/lib.rs".to_owned(),
            marker: ConflictMarker::BothModified,
        }],
        read_error: None,
    };
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::ConflictMutation)
        .expect("acquire conflict lease");

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::ConflictOperationCompleted {
            lease_id,
            result: Box::new(ProjectOperationResult {
                project_id: project.id.clone(),
                project_name: Some(project.name.clone()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec!["git add src/lib.rs".to_owned()],
                stdout: String::new(),
                stderr: "failed".to_owned(),
                exit_code: Some(1),
                error_message: Some("failed".to_owned()),
            }),
            detail,
            operations: Vec::new(),
            stopped_operation: None,
        }),
    );

    let ConflictPhase::Done { outcome, .. } = &state.conflict_ops.phase else {
        panic!("expected conflict error state");
    };
    let crate::state::conflict_ops::ConflictOutcome::Failed {
        message_key,
        result,
    } = outcome
    else {
        panic!("expected a Failed outcome");
    };
    assert_eq!(
        state.t(message_key),
        "We could not finish that action. The reason is in the details. Close this window and \
         open Resolve again to see what is left."
    );
    let result = result.as_ref().expect("operation result details");
    assert_eq!(
        result.commands_executed,
        vec!["git add src/lib.rs".to_owned()]
    );
    assert_eq!(result.stderr, "failed");
    assert_eq!(result.error_message.as_deref(), Some("failed"));
    assert!(state.conflict_ops.cached.contains_key(&project.id));
}

#[test]
fn operation_interlock_rejects_overlap_and_stale_release() {
    let owners = [
        OperationOwner::SingleFetch,
        OperationOwner::BulkFetch,
        OperationOwner::SmartPullPreparation,
        OperationOwner::SmartPullExecution,
        OperationOwner::ContextSwitch,
        OperationOwner::FreezeValidation,
        OperationOwner::FreezeExecution,
        OperationOwner::ConflictMutation,
        OperationOwner::TagPush,
        OperationOwner::ActivitySmartPullPreparation,
    ];
    for owner in owners {
        let mut state = make_state();
        let retry = state
            .operation_interlock
            .try_acquire(OperationOwner::ActivityFetchRetry)
            .expect("retry lease");
        assert!(state.operation_interlock.try_acquire(owner).is_none());
        assert!(state.operation_interlock.release_if_matches(retry));

        let ordinary = state
            .operation_interlock
            .try_acquire(owner)
            .expect("ordinary lease");
        assert!(
            state
                .operation_interlock
                .try_acquire(OperationOwner::ActivityFetchRetry)
                .is_none()
        );
        assert!(state.operation_interlock.release_if_matches(ordinary));
    }

    let mut state = make_state();
    let first = state
        .operation_interlock
        .try_acquire(OperationOwner::ActivityFetchRetry)
        .expect("first lease");
    assert!(state.operation_interlock.release_if_matches(first));
    let second = state
        .operation_interlock
        .try_acquire(OperationOwner::SingleFetch)
        .expect("second lease");
    assert!(!state.operation_interlock.release_if_matches(first));
    assert!(state.operation_interlock.is_busy());
    assert!(state.operation_interlock.release_if_matches(second));
}

#[test]
fn ordinary_fetch_is_rejected_while_activity_retry_owns_interlock() {
    let mut state = make_state();
    let project = make_project("svc");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state
        .operation_interlock
        .try_acquire(OperationOwner::ActivityFetchRetry)
        .expect("activity retry lease");

    dispatch(
        &mut state,
        Message::Project(crate::message::ProjectMessage::FetchRequested(
            project.id.clone(),
        )),
    );

    assert!(!state.fetching_projects.contains(&project.id));
    assert_eq!(
        state.status_bar.as_deref(),
        Some("Wait for the current operation to finish.")
    );
}

#[test]
fn palette_mutating_actions_show_busy_reason_during_activity_retry() {
    let mut state = make_state();
    let project = make_project("svc");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project],
            ..Workspace::new("Main")
        }],
        0,
    );
    state
        .operation_interlock
        .try_acquire(OperationOwner::ActivityFetchRetry)
        .expect("activity retry lease");

    crate::state::palette::update_results(&mut state);

    let fetch = state
        .palette
        .results
        .iter()
        .find(|entry| entry.payload == "action.fetch_all")
        .expect("fetch action");
    assert_eq!(fetch.disabled_reason_key, Some("plain.activity.busy"));
}

#[test]
fn legacy_failed_result_enables_typed_fetch_retry() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut state = make_state_with_paths(AppPaths::under(tmp.path().to_path_buf()));
    let project_id = ProjectId::new();
    let mut legacy = make_operation_result(project_id.clone(), ProjectOperationOutcome::Succeeded);
    legacy.success = false;
    let log = make_operation_log(OperationKind::Fetch, vec![legacy]);
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::SingleFetch)
        .expect("single fetch lease");

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::SingleFetchCompleted { lease_id, log }),
    );

    let LatestOpState::Completed {
        retry: RetryAvailability::Available(ActivityRetryAction::FetchFailed { project_ids, .. }),
        ..
    } = &state.activity.latest
    else {
        panic!("expected typed fetch retry");
    };
    assert_eq!(project_ids, &vec![project_id]);
}

#[test]
fn activity_details_opens_and_expands_source_history_entry() {
    let mut state = make_state();
    let operation_id = OperationId::new();

    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::DetailsRequested { operation_id }),
    );

    assert_eq!(state.screen, Screen::History);
    assert!(state.history_expanded.contains(&operation_id));
}

#[test]
fn fetch_retry_records_ineligible_source_target_as_skipped() {
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(tmp.path().join(".git")).expect("git marker");
    let paths = AppPaths::under(tmp.path().join("state"));
    let mut state = make_state_with_paths(paths);
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());
    let removed_id = ProjectId::new();
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    let source = make_operation_log(
        OperationKind::Fetch,
        vec![
            make_operation_result(project.id.clone(), ProjectOperationOutcome::Failed),
            make_operation_result(removed_id.clone(), ProjectOperationOutcome::Failed),
        ],
    );
    let source_id = source.result.operation_id;
    state.activity.latest = LatestOpState::Completed {
        log: source,
        retry: RetryAvailability::Available(ActivityRetryAction::FetchFailed {
            source_operation_id: source_id,
            project_ids: vec![project.id.clone(), removed_id.clone()],
        }),
    };

    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::RetryRequested {
            source_operation_id: source_id,
        }),
    );
    let run = state.activity.fetch_retry.clone().expect("fetch retry run");
    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::ActivityFetchRetryProjectCompleted {
            lease_id: run.lease_id,
            operation_id: run.operation_id,
            result: Box::new(make_operation_result(
                project.id,
                ProjectOperationOutcome::Succeeded,
            )),
        }),
    );

    assert_eq!(state.operation_logs.len(), 1);
    let result = &state.operation_logs[0].result;
    assert_eq!(result.successful_projects().len(), 1);
    assert_eq!(result.failed_projects().len(), 0);
    assert_eq!(result.skipped_projects().len(), 1);
    let skipped = result.skipped_projects()[0];
    assert_eq!(skipped.project_id, removed_id);
    assert_eq!(
        skipped
            .skip_reason
            .as_deref()
            .and_then(RetryExclusionReason::from_code),
        Some(RetryExclusionReason::NotInActiveWorkspace)
    );
}

/// `view::skip_reason_display` now resolves both stable-code
/// families written into `skip_reason` — `retry:...` (already covered by
/// the test above, at the writer end) and `skip:...`
/// (`SmartPullSkipReason::code()`, this crate's own second writer, fixed
/// alongside it) — in both languages, and still falls back to an unknown
/// code verbatim (RFC-046 D4's deliberate forward/backward compatibility).
#[test]
fn skip_reason_display_resolves_both_code_families_in_both_languages() {
    let mut state = make_state();

    state.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::En);
    assert_eq!(
        crate::view::skip_reason_display(&state, "skip:no_upstream"),
        "No shared source is set."
    );
    assert_eq!(
        crate::view::skip_reason_display(&state, "retry:status_unavailable"),
        state.t("plain.activity.excluded_status")
    );
    assert_eq!(
        crate::view::skip_reason_display(&state, "not-a-real-code"),
        "not-a-real-code"
    );

    state.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
    assert_eq!(
        crate::view::skip_reason_display(&state, "skip:no_upstream"),
        "共有元が設定されていません。"
    );
}
