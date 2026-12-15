//! Helpers called by handlers belonging to two or more different message
//! domains (RFC-040 D1/D3). This is the only criterion for landing a
//! function here — not "feels generic" or "sounds reusable". A helper used
//! by exactly one domain stays with that domain's own module, even if moved
//! later, so this file does not become app.rs's problem reproduced under a
//! better name.

use iced::Task;
use knotra_vcs::{
    VcsAdapter,
    model::operation::{
        ProjectOperationOutcome, ProjectOperationResult, RecoveryHint, RecoverySituation,
    },
};

use crate::{
    config::{ConfigRead, keep_unreadable_copy, save_config},
    message::{BackgroundMessage, Message},
    state::{
        AppState, OperationLeaseId, OperationOwner, freezer::FreezerPhase, sync::SyncPhase,
        topology::TopologyPhase,
    },
};

/// RFC-081 D1: the one place the result and the step meet, for all
/// three operations this RFC covers (Get latest safely, Save release
/// point, Change work area) — a project that carries a [`RecoveryHint`]
/// is always `Failed`, never `Succeeded`, no matter what the underlying
/// command's own exit code said (the rollback-undo-failed case is
/// exactly this: the tag *was* created, `success` stays `true`, but
/// undoing it failed, so the project must still read as Failed).
///
/// S5: this only ever raises `outcome` to `Failed` — it never lowers a
/// `Failed` back down, and it never touches `success`, which keeps
/// meaning "did the underlying command exit 0" for anything that reads
/// it directly. Every reader of the result that matters for *what
/// happens next* (retry eligibility, rollback, skip/pull/fail counts)
/// already goes through `outcome`/`effective_outcome()`, not a separate
/// decision of its own — so this changes what is shown and recorded,
/// never what runs next.
///
/// RFC-081 Amendment A2 §2 (Review 385 F1): a `RecoveryHint` is built
/// only at the specific failure sites that know what went wrong — a
/// failure neither this function nor any call site anticipated (an
/// unreadable working tree, `git stash push` itself failing, the
/// project's folder having vanished, a `spawn_blocking` task-join error)
/// reaches here `Failed` with no hint at all, and the old construction-
/// site guard (`recovery_hint_guard.rs`) cannot see a hint that was
/// never built in the first place. So this is also every Get latest
/// safely and Change work area path's *last* chance, not just the
/// *first*: a result whose [`ProjectOperationResult::effective_outcome`]
/// is `Failed` and that still has no hint by the time it gets here gets
/// `generic_situation` instead — the operation's own "no more specific
/// case" default, the same default every already-classified failure site
/// in `knotra-vcs` already falls back to for the shapes it does
/// recognise. `generic_situation` is never consulted for a `Succeeded` or
/// `Skipped` result (Amendment A2's own exemption for Skipped rows: this
/// only ever looks at `effective_outcome`, which a `Skipped` row never
/// reads as `Failed`).
pub(super) fn apply_recovery_result_rule(
    mut result: ProjectOperationResult,
    hint: Option<RecoveryHint>,
    generic_situation: RecoverySituation,
) -> (ProjectOperationResult, Option<RecoveryHint>) {
    if hint.is_some() {
        result.outcome = ProjectOperationOutcome::Failed;
        return (result, hint);
    }
    if result.effective_outcome() != ProjectOperationOutcome::Failed {
        return (result, None);
    }
    let hint = RecoveryHint {
        project_id: result.project_id.clone(),
        situation: "this failure has no more specific step of its own".to_owned(),
        situation_kind: Some(generic_situation),
        suggested_commands: vec![],
        see_also: None,
    };
    (result, Some(hint))
}

pub(super) fn find_project(
    state: &AppState,
    id: &knotra_vcs::ProjectId,
) -> Option<knotra_vcs::Project> {
    state
        .workspace
        .as_ref()
        .and_then(|ws| ws.projects.iter().find(|p| &p.id == id).cloned())
}

pub(super) fn acquire_operation(
    state: &mut AppState,
    owner: OperationOwner,
) -> Option<OperationLeaseId> {
    let lease = state.operation_interlock.try_acquire(owner);
    if lease.is_none() {
        state.status_bar = Some(state.t("plain.activity.busy").to_owned());
    }
    lease
}

/// Called from `ProjectMessage::StatusRefreshRequested` (a row's own
/// Refresh) and from `conflict_operation_completed` (after a successful
/// Mark done or Stop, RFC-077 D1 / Review 349 F2) — both re-read exactly
/// one project's status the same way, so both share this one `Task`
/// constructor rather than each building its own (Review 350 F4).
pub(super) fn refresh_single_project_status_task(
    state: &AppState,
    id: &knotra_vcs::ProjectId,
) -> Task<Message> {
    let Some(project) = find_project(state, id) else {
        return Task::none();
    };
    Task::perform(
        async move { VcsAdapter::read_project_status(&project).await },
        |s| {
            Message::Background(BackgroundMessage::WorkspaceStatusRefreshed(
                knotra_vcs::WorkspaceStatus {
                    projects: vec![s],
                    last_refresh: Some(jiff::Timestamp::now()),
                },
            ))
        },
    )
}

/// Called from `init`, `handle_tick`, `handle_workspace`, `handle_background`,
/// and `handle_fs_watch_tick` (RFC-040 Stage 3 sweep) — every context that can
/// legitimately trigger a fresh workspace-status read shares this one `Task`
/// constructor rather than each building its own.
pub(super) fn refresh_workspace_task(state: &AppState) -> Task<Message> {
    let workspace = match &state.workspace {
        Some(ws) => ws.clone(),
        None => return Task::none(),
    };
    let max = state.config.max_concurrent_reads;
    Task::perform(
        async move { VcsAdapter::read_workspace_status(&workspace, max).await },
        |s| Message::Background(BackgroundMessage::WorkspaceStatusRefreshed(s)),
    )
}

/// RFC-044 D4: dependency topology is scanned automatically, not on a
/// manual button — called from `init` (workspace load) and every
/// `handle_workspace` arm that changes the active project set (add/remove/
/// undo a project, switch/create/delete a workspace). Local `Cargo.toml`
/// reads only, no network.
pub(super) fn scan_topology_task(state: &mut AppState) -> Task<Message> {
    let projects: Vec<_> = state
        .workspace
        .as_ref()
        .map(|ws| ws.projects.clone())
        .unwrap_or_default();
    state.topology.phase = TopologyPhase::Scanning;
    Task::perform(
        async move { VcsAdapter::scan_topology(&projects).await },
        |graph| Message::Background(BackgroundMessage::TopologyScanned(graph)),
    )
}

/// Called from `handle_freezer` and `focus_ops::close_topmost_layer`. Single
/// handler-domain by call count alone, but `focus_ops` (not a handler) must
/// not depend on a handler module (RFC-040 risk table), so this lands here
/// rather than in `freezer.rs`.
pub(super) fn cancel_freezer_validation(state: &mut AppState) {
    if let FreezerPhase::Validating { lease_id } = state.freezer.phase {
        state.operation_interlock.release_if_matches(lease_id);
        state.freezer.phase = FreezerPhase::Idle;
    }
}

/// Called from `handle_sync`, `handle_workspace`, and
/// `focus_ops::close_topmost_layer` — shared on domain count alone (sync +
/// workspace), independent of the `focus_ops` boundary concern that also
/// applies to it.
pub(super) fn clear_sync_retry_context(state: &mut AppState) {
    invalidate_retry_preparation(state);
    state.sync.retry_exclusions.clear();
}

/// Called from `clear_sync_retry_context` (above, same file) and
/// `start_activity_smart_pull_review` (`activity` domain). Moved here with
/// `clear_sync_retry_context` rather than left in `activity.rs`: if it
/// stayed, `shared.rs` would need to import from a handler module to call it
/// from `clear_sync_retry_context`, inverting the dependency direction the
/// RFC establishes (handlers depend on `shared`, not the reverse).
pub(super) fn invalidate_retry_preparation(state: &mut AppState) {
    if let Some(preparation) = state.sync.retry_preparation.take() {
        state
            .operation_interlock
            .release_if_matches(preparation.lease_id);
        if matches!(state.sync.phase, SyncPhase::RetryPreparing) {
            state.sync.phase = SyncPhase::Idle;
        }
    }
}

/// RFC-079 D2: the one function every setting- and workspace-changing path
/// calls to persist `state.config` — folds together the two separate
/// `persist_config` functions `workspace.rs` and `misc.rs` each used to
/// keep of their own (RFC-040 Stage 4 left them unmerged; this RFC gives
/// them a reason to merge: the write path cannot differ by *caller*, only
/// by what `load_config` found this session, so a second copy of the gate
/// below would drift from this one).
///
/// D2's write gate, read from `state.config_read`:
/// - `AllRead`: writes normally, as this always has.
/// - `PartlyFellBack`: keeps one byte-for-byte copy of `config.toml` under
///   `config.toml.unreadable[-N]` the first time this episode writes
///   (never again, once [`AppState::config_kept_copy_path`] is `Some`),
///   then writes normally. If keeping that copy fails, this write (and
///   every later one, via [`AppState::config_session_only`]) is skipped —
///   the file is never written without that copy existing first.
/// - `Unreadable`: never writes at all; `state.config` only changes in
///   memory until the user picks Read again or Use default settings
///   (`app/startup_banner.rs`, RFC-079 Commit 3).
pub(super) fn persist_config(state: &mut AppState) {
    match &state.config_read {
        ConfigRead::Unreadable(_) => return,
        ConfigRead::PartlyFellBack(_) => {
            if state.config_session_only {
                return;
            }
            if state.config_kept_copy_path.is_none() {
                match keep_unreadable_copy(&state.paths.config_file) {
                    Ok(path) => state.config_kept_copy_path = Some(path),
                    Err(error) => {
                        tracing::warn!("failed to keep a copy of config.toml: {error}");
                        state.config_session_only = true;
                        return;
                    }
                }
            }
        }
        ConfigRead::AllRead => {}
    }
    write_config_now(state);
}

/// The actual write, once the D2 gate above has decided it may happen.
/// RFC-079 Commit 3's "Use default settings" action calls this same
/// function directly (`app/startup_banner.rs`), after keeping its own
/// copy first and setting `config_read` to `AllRead` — deliberately not
/// through [`persist_config`]'s gate a second time, since by then there
/// is nothing left for that gate to decide.
pub(super) fn write_config_now(state: &mut AppState) {
    match save_config(&state.config, &state.paths) {
        Ok(()) => state.settings_save_msg = None,
        Err(error) => {
            tracing::warn!("failed to persist settings: {error}");
            let msg = format!("{} {error}", state.t("settings.save_error"));
            state.settings_save_msg = Some(msg.clone());
            state.status_bar = Some(msg);
        }
    }
}

// RFC-079 D2: `persist_config`'s write gate, exercised directly (not
// through any handler) against a real `tempfile::TempDir`, asserting on
// raw bytes on disk — not just the in-memory `AppConfig` a mock could get
// away with returning unchanged.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AppConfig, AppPaths, ConfigRead, load_config};

    fn state_with_read(read: ConfigRead, tmp: &std::path::Path) -> AppState {
        let mut state =
            AppState::new_with_paths(AppConfig::default(), AppPaths::under(tmp.to_path_buf()));
        state.config_read = read;
        state
    }

    fn write_config_file(paths: &AppPaths, bytes: &[u8]) {
        std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
        std::fs::write(&paths.config_file, bytes).expect("write config.toml");
    }

    #[test]
    fn persist_config_with_all_read_writes_normally_and_keeps_no_copy() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let mut state = state_with_read(ConfigRead::AllRead, tmp.path());
        state.config.max_log_entries = 200;

        persist_config(&mut state);

        let (loaded, read) = load_config(&state.paths);
        assert_eq!(read, ConfigRead::AllRead, "{read:?}");
        assert_eq!(loaded.max_log_entries, 200);
        assert!(
            state.config_kept_copy_path.is_none(),
            "AllRead must never keep a copy"
        );
    }

    #[test]
    fn persist_config_with_partly_fell_back_keeps_one_copy_then_writes() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let mut state = state_with_read(ConfigRead::PartlyFellBack(vec!["theme"]), tmp.path());
        let original = b"theme = 123\nmax_log_entries = 500\n".to_vec();
        write_config_file(&state.paths, &original);
        state.config.max_log_entries = 100;

        persist_config(&mut state);

        let kept_path = state
            .config_kept_copy_path
            .clone()
            .expect("a copy must be kept");
        assert_eq!(
            kept_path,
            state
                .paths
                .config_file
                .with_file_name("config.toml.unreadable")
        );
        assert_eq!(
            std::fs::read(&kept_path).expect("read kept copy"),
            original,
            "the kept copy must match the original byte for byte"
        );
        let (loaded, _) = load_config(&state.paths);
        assert_eq!(
            loaded.max_log_entries, 100,
            "the real write must still happen, right after the copy"
        );

        // D2 "one copy per episode": a second save in the same episode
        // must not make a second copy, nor refuse to write.
        state.config.max_log_entries = 200;
        persist_config(&mut state);
        assert_eq!(state.config_kept_copy_path, Some(kept_path.clone()));
        assert!(
            !kept_path
                .with_file_name("config.toml.unreadable-2")
                .exists(),
            "no second copy within the same episode"
        );
        let (loaded_again, _) = load_config(&state.paths);
        assert_eq!(loaded_again.max_log_entries, 200);
    }

    #[test]
    fn persist_config_with_unreadable_never_writes() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let mut state = state_with_read(ConfigRead::Unreadable("boom".to_owned()), tmp.path());
        let original = b"theme = [this is not valid toml\n".to_vec();
        write_config_file(&state.paths, &original);
        state.config.max_log_entries = 12345;

        persist_config(&mut state);

        let on_disk = std::fs::read(&state.paths.config_file).expect("read config.toml");
        assert_eq!(
            on_disk, original,
            "Unreadable must never write — changes stay in memory only"
        );
        assert!(state.config_kept_copy_path.is_none());
    }

    #[test]
    #[cfg(unix)]
    fn persist_config_with_partly_fell_back_never_writes_if_the_copy_fails() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::TempDir::new().expect("tempdir");
        let mut state = state_with_read(ConfigRead::PartlyFellBack(vec!["theme"]), tmp.path());
        let original = b"theme = 123\nmax_log_entries = 500\n".to_vec();
        write_config_file(&state.paths, &original);
        let config_dir = state.paths.config_file.parent().unwrap().to_path_buf();
        std::fs::set_permissions(&config_dir, std::fs::Permissions::from_mode(0o555))
            .expect("remove write permission");

        state.config.max_log_entries = 900;
        persist_config(&mut state);

        // Restore permissions before the tempdir is dropped, or cleanup fails.
        std::fs::set_permissions(&config_dir, std::fs::Permissions::from_mode(0o755))
            .expect("restore permission for cleanup");

        assert!(
            state.config_session_only,
            "a failed copy must latch session-only, never retried silently"
        );
        assert!(state.config_kept_copy_path.is_none());
        let on_disk = std::fs::read(&state.paths.config_file).expect("read config.toml");
        assert_eq!(
            on_disk, original,
            "must never write without a kept copy existing first"
        );

        // The latch must hold on a later call too, without retrying the copy.
        state.config.max_log_entries = 901;
        persist_config(&mut state);
        let on_disk_again = std::fs::read(&state.paths.config_file).expect("read config.toml");
        assert_eq!(on_disk_again, original);
    }

    fn sample_result(outcome: ProjectOperationOutcome, success: bool) -> ProjectOperationResult {
        ProjectOperationResult {
            project_id: knotra_vcs::ProjectId::new(),
            project_name: Some("sample".to_owned()),
            outcome,
            success,
            skip_reason: None,
            commands_executed: vec![],
            stdout: String::new(),
            stderr: String::new(),
            exit_code: None,
            error_message: None,
        }
    }

    fn sample_hint() -> RecoveryHint {
        RecoveryHint {
            project_id: knotra_vcs::ProjectId::new(),
            situation: "something needs attention".to_owned(),
            situation_kind: Some(knotra_vcs::RecoverySituation::GetLatestFailed),
            suggested_commands: vec![],
            see_also: None,
        }
    }

    /// RFC-081 D1: a project that carries a step is Failed, even when
    /// the underlying command's own result said Succeeded — this is
    /// exactly the restore-stopped case (the merge itself succeeded;
    /// `success` stays `true`).
    #[test]
    fn a_hint_raises_a_succeeded_result_to_failed() {
        let result = sample_result(ProjectOperationOutcome::Succeeded, true);
        let (result, hint) = apply_recovery_result_rule(
            result,
            Some(sample_hint()),
            knotra_vcs::RecoverySituation::GetLatestFailed,
        );
        assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
        assert!(result.success, "success is left untouched by the rule");
        assert!(hint.is_some());
    }

    /// A `Succeeded` or `Skipped` result with no hint is passed through
    /// unchanged — Amendment A2 §2's own exemption for Skipped rows, and
    /// the ordinary case for a result that simply succeeded.
    #[test]
    fn a_succeeded_or_skipped_result_with_no_hint_is_left_unchanged() {
        for outcome in [
            ProjectOperationOutcome::Succeeded,
            ProjectOperationOutcome::Skipped,
        ] {
            let result = sample_result(
                outcome.clone(),
                outcome == ProjectOperationOutcome::Succeeded,
            );
            let (after, hint) = apply_recovery_result_rule(
                result.clone(),
                None,
                knotra_vcs::RecoverySituation::GetLatestFailed,
            );
            assert_eq!(after.outcome, result.outcome);
            assert_eq!(after.success, result.success);
            assert!(hint.is_none());
        }
    }

    /// RFC-081 Amendment A2 §2 (Review 385 F1): a `Failed` result that
    /// reaches here with no hint at all — a failure no earlier site knew
    /// how to classify, the task-join-error shape among them, which
    /// cannot be driven live at all — gets the operation's own generic
    /// step instead of silently staying stepless.
    #[test]
    fn a_failed_result_with_no_hint_gets_the_generic_situation() {
        let result = sample_result(ProjectOperationOutcome::Failed, false);
        let (result, hint) = apply_recovery_result_rule(
            result,
            None,
            knotra_vcs::RecoverySituation::GetLatestFailed,
        );
        assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
        let hint = hint.expect("a Failed result with no hint must get the generic fallback");
        assert_eq!(
            hint.situation_kind,
            Some(knotra_vcs::RecoverySituation::GetLatestFailed)
        );
    }

    /// The same fallback, for Change work area's own generic situation —
    /// proving the function is not hardcoded to one operation.
    #[test]
    fn a_failed_switch_result_with_no_hint_gets_switch_failed() {
        let result = sample_result(ProjectOperationOutcome::Failed, false);
        let (_, hint) =
            apply_recovery_result_rule(result, None, knotra_vcs::RecoverySituation::SwitchFailed);
        assert_eq!(
            hint.expect("must get a fallback hint").situation_kind,
            Some(knotra_vcs::RecoverySituation::SwitchFailed)
        );
    }

    /// A hint alongside an already-Failed result is a no-op on `outcome`
    /// — the rule never needs to, and must never, lower it back down.
    #[test]
    fn a_hint_on_an_already_failed_result_stays_failed() {
        let result = sample_result(ProjectOperationOutcome::Failed, false);
        let (result, _) = apply_recovery_result_rule(
            result,
            Some(sample_hint()),
            knotra_vcs::RecoverySituation::GetLatestFailed,
        );
        assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    }
}
