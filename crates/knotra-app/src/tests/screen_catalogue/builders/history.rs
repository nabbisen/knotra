//! RFC-084 §3's History rows.

use crate::state::{AppState, LoadPhase, Screen};
use crate::tests::screen_catalogue::entry::{Entry, fixed_time};
use knotra_vcs::OperationId;
use knotra_vcs::model::operation::{
    OperationKind, OperationLog, OperationResult, ProjectOperationOutcome, ProjectOperationResult,
    RecoveryHint, RecoverySituation,
};

fn base_state() -> AppState {
    let mut state = crate::tests::make_state();
    state.load_phase = LoadPhase::Ready;
    // Every one of this file's pictures is a History row — without this,
    // `state.screen` stays at its `AppState::default()` value
    // (`Screen::Dashboard`), and all six entries below silently draw the
    // dashboard instead. Caught only by diffing the drawn PNGs against
    // each other (the catalogue's own build-only test cannot see it).
    state.screen = Screen::History;
    state
}

fn history_empty() -> AppState {
    base_state()
}

fn one_log(outcome: ProjectOperationOutcome, project_name: &str) -> OperationLog {
    let now = fixed_time();
    OperationLog {
        result: OperationResult {
            operation_id: OperationId::new(),
            kind: OperationKind::SmartPull,
            started_at: now,
            finished_at: now,
            per_project: vec![ProjectOperationResult {
                project_id: knotra_vcs::ProjectId::new(),
                project_name: Some(project_name.to_owned()),
                outcome: outcome.clone(),
                success: outcome == ProjectOperationOutcome::Succeeded,
                skip_reason: None,
                commands_executed: Vec::new(),
                stdout: String::new(),
                stderr: String::new(),
                exit_code: Some(0),
                error_message: None,
            }],
            rollback_attempted: false,
            rollback_succeeded: None,
        },
        recovery_hints: Vec::new(),
    }
}

fn history_the_list() -> AppState {
    let mut state = base_state();
    state.operation_logs = vec![
        one_log(ProjectOperationOutcome::Succeeded, "project-0"),
        one_log(ProjectOperationOutcome::Failed, "project-1"),
        one_log(ProjectOperationOutcome::Skipped, "project-2"),
    ];
    state
}

/// One entry, expanded, with a failed project whose recovery hint carries
/// a long next-step sentence (long enough to wrap at a real window width,
/// checked only at §4's drawing step) and real executed commands.
///
/// `view/history.rs`'s own "Commands (transparency)" section (around line
/// 632, `text(format!("    $ {cmd}"))`) bakes a literal `$ ` into the drawn
/// *and copied* text — the same defect RFC-080 D3 already fixed for a
/// recovery hint's own `suggested_commands` a few lines above it, just not
/// here. The architect's own whole-app review already names this; this entry
/// only makes it visible in a picture, it does not fix it (this handoff's
/// own "fix nothing you see" rule).
fn history_entry_open_with_failure() -> AppState {
    let mut state = base_state();
    let project_id = knotra_vcs::ProjectId::new();
    let now = fixed_time();
    let operation_id = OperationId::new();
    let log = OperationLog {
        result: OperationResult {
            operation_id,
            kind: OperationKind::SmartPull,
            started_at: now,
            finished_at: now,
            per_project: vec![ProjectOperationResult {
                project_id: project_id.clone(),
                project_name: Some("project-service".to_owned()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![
                    "git fetch origin".to_owned(),
                    "git merge --ff-only".to_owned(),
                ],
                stdout: String::new(),
                stderr: "fatal: not possible to fast-forward, aborting.".to_owned(),
                exit_code: Some(1),
                error_message: Some("fast-forward merge was not possible".to_owned()),
            }],
            rollback_attempted: false,
            rollback_succeeded: None,
        },
        recovery_hints: vec![RecoveryHint {
            project_id,
            situation: "history split".to_owned(),
            situation_kind: Some(RecoverySituation::HistorySplit),
            suggested_commands: vec!["git log --oneline --graph --all".to_owned()],
            see_also: None,
        }],
    };
    state.history_expanded.insert(operation_id);
    state.operation_logs = vec![log];
    state
}

/// `RetryExclusionReason`'s own stable code (`app/background.rs`'s
/// `skipped_retry_result`) is carried in exactly this field, the same way
/// a `SmartPullSkipReason` code already is (`view/history.rs`'s own
/// `skip_reason_display` reads both).
fn history_retry_exclusions() -> AppState {
    use knotra_vcs::model::operation::RetryExclusionReason;

    let mut state = base_state();
    let codes = [
        RetryExclusionReason::NotInActiveWorkspace,
        RetryExclusionReason::ProjectPathMissing,
        RetryExclusionReason::UnsupportedRepository,
        RetryExclusionReason::StatusUnavailable,
    ];
    let now = fixed_time();
    let per_project = codes
        .into_iter()
        .enumerate()
        .map(|(i, reason)| ProjectOperationResult {
            project_id: knotra_vcs::ProjectId::new(),
            project_name: Some(format!("project-{i}")),
            outcome: ProjectOperationOutcome::Skipped,
            success: false,
            skip_reason: Some(reason.code().to_owned()),
            commands_executed: Vec::new(),
            stdout: String::new(),
            stderr: String::new(),
            exit_code: None,
            error_message: None,
        })
        .collect();
    let operation_id = OperationId::new();
    state.operation_logs = vec![OperationLog {
        result: OperationResult {
            operation_id,
            kind: OperationKind::Fetch,
            started_at: now,
            finished_at: now,
            per_project,
            rollback_attempted: false,
            rollback_succeeded: None,
        },
        recovery_hints: Vec::new(),
    }];
    // RFC-084 Amendment A1 §2: closed by default -- the four reasons
    // this entry exists to show are invisible unless expanded, the same
    // way `history-entry-open-with-failure` expands its own entry.
    state.history_expanded.insert(operation_id);
    state
}

fn history_unreadable_count() -> AppState {
    let mut state = history_the_list();
    state.history_unreadable_count = 2;
    state
}

fn history_directory_unreadable() -> AppState {
    let mut state = base_state();
    state.history_directory_unreadable = true;
    state
}

pub(in crate::tests::screen_catalogue) fn entries() -> Vec<Entry> {
    vec![
        Entry::new("history-empty", history_empty),
        Entry::new("history-the-list", history_the_list),
        Entry::new(
            "history-entry-open-with-failure",
            history_entry_open_with_failure,
        ),
        Entry::new("history-retry-exclusions", history_retry_exclusions),
        Entry::new("history-unreadable-count", history_unreadable_count),
        Entry::new("history-directory-unreadable", history_directory_unreadable),
    ]
}
