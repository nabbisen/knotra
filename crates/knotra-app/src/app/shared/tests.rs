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

    // RFC-079 D2 "one copy per episode": a second save in the same episode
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
/// unchanged — RFC-081 Amendment A2 §2's own exemption for Skipped rows, and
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

/// RFC-081 Amendment A2 §2: a `Failed` result that
/// reaches here with no hint at all — a failure no earlier site knew
/// how to classify, the task-join-error shape among them, which
/// cannot be driven live at all — gets the operation's own generic
/// step instead of silently staying stepless.
#[test]
fn a_failed_result_with_no_hint_gets_the_generic_situation() {
    let result = sample_result(ProjectOperationOutcome::Failed, false);
    let (result, hint) =
        apply_recovery_result_rule(result, None, knotra_vcs::RecoverySituation::GetLatestFailed);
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

// ---------------------------------------------------------------------
// RFC-089 D9: every place `state.screen` is set, in one function.
// ---------------------------------------------------------------------

fn state_on_dashboard_with_everything_open() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    state.detail_panel.open_project_id = Some(knotra_vcs::ProjectId::new());
    state.detail_panel.commits_phase =
        crate::state::detail_panel::RecentCommitsPhase::Loading(knotra_vcs::ProjectId::new());
    state.arrange_select_open = Some(crate::state::ArrangeSelect::Sort);
    state.settings_select_open = Some(crate::state::SettingsSelect::Theme);
    state
}

/// A real screen change closes the details panel, the Arrange list and
/// Settings' own open list together — each belongs to the screen being
/// left, not the one about to show.
#[test]
fn go_to_screen_closes_details_arrange_and_settings_lists_on_a_real_change() {
    let mut state = state_on_dashboard_with_everything_open();

    go_to_screen(&mut state, crate::state::Screen::History);

    assert_eq!(state.screen, crate::state::Screen::History);
    assert_eq!(state.detail_panel.open_project_id, None);
    assert!(matches!(
        state.detail_panel.commits_phase,
        crate::state::detail_panel::RecentCommitsPhase::Idle
    ));
    assert_eq!(state.arrange_select_open, None);
    assert_eq!(state.settings_select_open, None);
}

/// Pressing the shell's still-visible, already-active nav tab again
/// (`screen == state.screen`) must not silently close an open details
/// panel or Settings' own open list — the same "no same-screen close"
/// rule `settings_select_open` already had before this RFC, now also
/// covering the details panel.
#[test]
fn go_to_screen_leaves_details_and_settings_lists_on_a_same_screen_renavigate() {
    let mut state = state_on_dashboard_with_everything_open();
    let before_id = state.detail_panel.open_project_id.clone();

    go_to_screen(&mut state, crate::state::Screen::Dashboard);

    assert_eq!(state.screen, crate::state::Screen::Dashboard);
    assert_eq!(state.detail_panel.open_project_id, before_id);
    assert_eq!(
        state.settings_select_open,
        Some(crate::state::SettingsSelect::Theme)
    );
}

/// RFC-075 stage 2 §3, unchanged by this RFC: the Arrange list closes on
/// leaving the dashboard, by target screen alone — not gated on
/// `screen != state.screen`, unlike Settings' own list above.
#[test]
fn go_to_screen_closes_arrange_select_by_target_screen_alone() {
    let mut state = AppState::new(AppConfig::default());
    state.arrange_select_open = Some(crate::state::ArrangeSelect::Group);

    go_to_screen(&mut state, crate::state::Screen::History);

    assert_eq!(state.arrange_select_open, None);
}

/// RFC-073 D11, unchanged by this RFC: Settings' "Advanced" disclosure
/// closes only on arriving at Settings, not on every screen change.
#[test]
fn go_to_screen_closes_settings_advanced_only_when_arriving_at_settings() {
    let mut state = AppState::new(AppConfig::default());
    state.settings_advanced_open = true;

    go_to_screen(&mut state, crate::state::Screen::History);
    assert!(
        state.settings_advanced_open,
        "leaving for History must not touch it"
    );

    go_to_screen(&mut state, crate::state::Screen::Settings);
    assert!(
        !state.settings_advanced_open,
        "arriving at Settings closes it"
    );
}
