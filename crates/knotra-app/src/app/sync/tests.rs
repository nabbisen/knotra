use super::*;
use crate::config::AppConfig;
use knotra_vcs::{Project, Workspace};

fn state_with_workspace(names: &[&str]) -> (AppState, Vec<knotra_vcs::ProjectId>) {
    let mut state = AppState::new(AppConfig::default());
    let projects: Vec<Project> = names.iter().map(|n| Project::new(*n, "/tmp")).collect();
    let ids: Vec<_> = projects.iter().map(|p| p.id.clone()).collect();
    state.workspace = Some(Workspace {
        projects,
        ..Workspace::new("Test")
    });
    (state, ids)
}

/// RFC-046 D2: a project absent from the active workspace produces
/// `NotInActiveWorkspace`'s code — and does so even when it is
/// (artificially, here) also present in `missing_projects`, proving
/// workspace membership is genuinely tested first rather than merely
/// happening to run first because the two conditions never coincide in
/// practice.
#[test]
fn a_project_absent_from_the_workspace_produces_not_in_active_workspace() {
    let (mut state, _ids) = state_with_workspace(&["alpha"]);
    let ghost_id = knotra_vcs::ProjectId::new();
    state.missing_projects.insert(ghost_id.clone());

    let _ = start_bulk_fetch(&mut state, vec![ghost_id], Vec::new());

    let SyncPhase::Done(result) = &state.sync.phase else {
        panic!("expected a synchronous Done phase with no fetchable projects");
    };
    assert_eq!(result.per_project.len(), 1);
    assert_eq!(
        result.per_project[0].skip_reason.as_deref(),
        Some(RetryExclusionReason::NotInActiveWorkspace.code())
    );
}

/// RFC-046 D2: a project present in the workspace but with a missing
/// folder produces `ProjectPathMissing`'s code.
#[test]
fn a_project_with_a_missing_folder_produces_project_path_missing() {
    let (mut state, ids) = state_with_workspace(&["alpha"]);
    state.missing_projects.insert(ids[0].clone());

    let _ = start_bulk_fetch(&mut state, ids.clone(), Vec::new());

    let SyncPhase::Done(result) = &state.sync.phase else {
        panic!("expected a synchronous Done phase with no fetchable projects");
    };
    assert_eq!(result.per_project.len(), 1);
    assert_eq!(
        result.per_project[0].skip_reason.as_deref(),
        Some(RetryExclusionReason::ProjectPathMissing.code())
    );
}

fn fetch_result(success: bool) -> ProjectOperationResult {
    ProjectOperationResult {
        project_id: knotra_vcs::ProjectId::new(),
        project_name: Some("sample".to_owned()),
        outcome: ProjectOperationOutcome::from_success(success),
        success,
        skip_reason: None,
        commands_executed: vec!["git fetch --prune".to_owned()],
        stdout: String::new(),
        stderr: if success {
            String::new()
        } else {
            "fatal: could not read from remote repository".to_owned()
        },
        exit_code: Some(if success { 0 } else { 1 }),
        error_message: None,
    }
}

/// RFC-081 D2: the fetch-only path's own failure carries a step —
/// Get latest safely never reaches a merge here, so it is the
/// generic `fetch_failed` default.
#[test]
fn a_failed_fetch_carries_a_fetch_failed_step() {
    let (result, hint) = fetch_only_result(fetch_result(false));
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    let hint = hint.expect("a failed fetch must carry a step");
    assert_eq!(hint.situation_kind, Some(RecoverySituation::FetchFailed));
}

/// A successful fetch carries no step at all.
#[test]
fn a_successful_fetch_carries_no_step() {
    let (result, hint) = fetch_only_result(fetch_result(true));
    assert_eq!(result.outcome, ProjectOperationOutcome::Succeeded);
    assert!(hint.is_none());
}

/// RFC-081 Amendment A2 §2: every shape `smart_pull`'s own early
/// returns and `knotra-vcs`'s live-reproduced gaps build with no hint
/// at all — proved reachable, in a real temporary repository, by
/// `knotra-vcs/tests/git_integration.rs`'s own
/// `smart_pull_reports_failed_with_no_hint_when_*` tests — still
/// ends up with a step shown under the row here, once
/// `apply_recovery_result_rule`'s fallback runs. The task-join shape
/// is the one exception that cannot be driven live at all (there is
/// no way to make a real `tokio::task::JoinHandle` fail from a test
/// without reaching into the runtime itself), so it is constructed
/// directly instead, exactly as `smart_pull`'s own "task join error"
/// early return would.
#[test]
fn every_get_latest_shape_with_no_hint_still_shows_a_step_under_the_row_in_both_languages() {
    let scenarios: [(&str, ProjectOperationResult); 3] = [
        (
            "unreadable working tree",
            ProjectOperationResult {
                project_id: knotra_vcs::ProjectId::new(),
                project_name: Some("billing-service".to_owned()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: Some(
                    "could not read working tree: backend error: open git index".to_owned(),
                ),
            },
        ),
        (
            "git stash push itself failed",
            ProjectOperationResult {
                project_id: knotra_vcs::ProjectId::new(),
                project_name: Some("billing-service".to_owned()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec!["git stash push -m knotra-smart-pull".to_owned()],
                stdout: String::new(),
                stderr: "error: insufficient permission for adding an object to \
                          repository database .git/objects\n"
                    .to_owned(),
                exit_code: Some(128),
                error_message: Some("exit code 128".to_owned()),
            },
        ),
        (
            "task join error (cannot be driven live)",
            ProjectOperationResult {
                project_id: knotra_vcs::ProjectId::new(),
                project_name: Some("billing-service".to_owned()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: Some("task join error: task panicked".to_owned()),
            },
        ),
    ];

    for (description, result) in scenarios {
        for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            let (result, hint) = shared::apply_recovery_result_rule(
                result.clone(),
                None,
                RecoverySituation::GetLatestFailed,
            );
            let hint = hint.unwrap_or_else(|| {
                panic!(
                    "({description}) the fallback must give this Failed, hint-less result a step"
                )
            });

            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            state.show_op_details = false;
            state.sync.phase = SyncPhase::Done(SyncResult {
                per_project: vec![ProjectOutcome {
                    project_name: result.project_name.clone().unwrap_or_default(),
                    outcome: result.outcome,
                    skip_reason: result.skip_reason,
                    commands_executed: result.commands_executed,
                    stderr: result.stderr,
                    error_message: result.error_message,
                    recovery_hint: Some(hint),
                }],
            });

            let size = iced_test::core::Size::new(1100.0, 900.0);
            let mut ui =
                crate::tests::headless::simulator(crate::view::overlays::pull_modal(&state), size);
            assert!(
                ui.find(state.t("plain.recovery.get_latest_failed")).is_ok(),
                "({description}, {locale:?}) must still show the generic get_latest_failed \
                 step under its own row"
            );
        }
    }
}
