use super::*;
use crate::config::AppConfig;
use crate::state::OperationOwner;
use knotra_vcs::{
    ConflictStatus, RemoteStatus, RepositoryIdentity, WorkingTreeStatus, WorkspaceStatus,
};

/// RFC-073 handoff Amendment A3 §3: a two-line stderr — the first line
/// carries the label, the second gets an indent of the same width, not
/// the left edge.
#[test]
fn labelled_line_strings_indents_every_line_after_the_first() {
    let lines = labelled_line_strings("stderr: ", "error: failed to push\nhint: try fetch first");
    assert_eq!(
        lines,
        vec![
            "stderr: error: failed to push".to_owned(),
            "        hint: try fetch first".to_owned(),
        ]
    );
}

fn status_for(project_id: ProjectId, vcs_kind: VcsKind) -> knotra_vcs::ProjectStatus {
    knotra_vcs::ProjectStatus {
        project_id,
        identity: RepositoryIdentity {
            path: "/tmp".into(),
            vcs_kind,
        },
        context: None,
        remote: RemoteStatus::default(),
        working_tree: WorkingTreeStatus::default(),
        conflict: ConflictStatus::default(),
        refreshed_at: jiff::Timestamp::now(),
        read_error: None,
    }
}

fn state_with_status(vcs_kind: VcsKind) -> (AppState, ProjectId) {
    let mut state = AppState::new(AppConfig::default());
    let project_id = ProjectId::new();
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![status_for(project_id.clone(), vcs_kind)],
        last_refresh: None,
    });
    (state, project_id)
}

/// RFC-045 D2/R6: this is the coverage half — a Jujutsu project's own
/// recorded `VcsKind` must actually reach `conflict_vcs_kind_for_project`
/// as `Jujutsu`, not merely happen to pair correctly with whichever arm
/// a broken lookup fell into (the same coverage-vs-pairing distinction
/// already drawn elsewhere for `label_en`).
#[test]
fn conflict_vcs_kind_for_project_reports_jujutsu_for_a_jj_project() {
    let (state, project_id) = state_with_status(VcsKind::Jujutsu);
    assert_eq!(
        conflict_vcs_kind_for_project(&state, &project_id),
        Some(VcsKind::Jujutsu)
    );
}

/// The Git-side counterpart — RFC-045 R3 requires Git rows stay unchanged,
/// which starts with this refactored lookup still resolving Git projects to
/// `VcsKind::Git` exactly as the bool it replaced did.
#[test]
fn conflict_vcs_kind_for_project_reports_git_for_a_git_project() {
    let (state, project_id) = state_with_status(VcsKind::Git);
    assert_eq!(
        conflict_vcs_kind_for_project(&state, &project_id),
        Some(VcsKind::Git)
    );
}

/// RFC-045: a project the workspace knows about, but whose on-disk
/// path has neither a `.git` nor a `.jj` marker — exactly what
/// `missing_projects` tracks (RFC-046, `!VcsAdapter::repo_exists`), not
/// a hypothetical. No `workspace_status` entry either, so this drives
/// the fallback's on-disk check through a real empty directory rather
/// than asserting the `None` branch in isolation.
#[test]
fn conflict_vcs_kind_for_project_reports_none_with_neither_marker_present() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let mut state = AppState::new(AppConfig::default());
    let project = knotra_vcs::Project::new("svc", tmp.path().to_string_lossy());
    let project_id = project.id.clone();
    state.workspace = Some(knotra_vcs::Workspace {
        projects: vec![project],
        ..knotra_vcs::Workspace::new("Test")
    });

    assert_eq!(conflict_vcs_kind_for_project(&state, &project_id), None);
}

/// RFC-045: a project absent from both `workspace_status` and
/// `workspace.projects` — the other no-evidence case.
#[test]
fn conflict_vcs_kind_for_project_reports_none_when_absent_from_both_sources() {
    let state = AppState::new(AppConfig::default());
    let project_id = ProjectId::new();

    assert_eq!(conflict_vcs_kind_for_project(&state, &project_id), None);
}

/// RFC-090 §4/D4: the content half for Jujutsu — a real, pasteable
/// command naming this row's own file path, not a sentence with the
/// command folded into it (the thing `note`, RFC-046 D1, used to say,
/// and `jj_finish_hint`, deleted by this handoff, said next). An empty
/// `project_path_for` lookup (no workspace in this bare `AppState`) is
/// exactly the folder [`knotra_vcs::jj_resolve_file_command`] is handed —
/// its own quoting tests cover the path-vs-fallback rule; this one only
/// confirms the right file name reaches the command built here.
#[test]
fn jujutsu_third_slot_names_the_command_with_the_files_path() {
    let state = AppState::new(AppConfig::default());
    let tokens = &state.theme.tokens;
    let project_id = ProjectId::new();

    let slot = third_slot_for(
        &state,
        tokens,
        Some(VcsKind::Jujutsu),
        &project_id,
        "src/lib.rs",
        iced::widget::Id::new("test"),
    );
    let ThirdSlot::JujutsuCommand(command) = slot else {
        panic!("expected ThirdSlot::JujutsuCommand, got a different variant");
    };
    assert!(
        command.contains("src/lib.rs"),
        "expected the file's own path in the command, got {command:?}"
    );
    assert!(
        command.contains("resolve"),
        "expected a jj resolve command, got {command:?}"
    );
}

/// RFC-054 D4/R7: the classification the whole RFC exists to make
/// assertable. Without `ThirdSlot` as a value, "Git gets a button, jj
/// gets a command, and no evidence gets prose" is only checkable by
/// rendering the panel, which nobody working on this project can do.
/// `matches!` only checks the variant, not the inner content — the
/// content itself (`plain.resolve.mark_done`'s label, the jj command's
/// exact text) is already covered by other tests; this one is purely
/// about which kind each `Option<VcsKind>` produces.
#[test]
fn third_slot_is_a_button_for_git_a_command_for_jujutsu_and_prose_for_none() {
    let state = AppState::new(AppConfig::default());
    let tokens = &state.theme.tokens;
    let project_id = ProjectId::new();

    assert!(matches!(
        third_slot_for(
            &state,
            tokens,
            Some(VcsKind::Git),
            &project_id,
            "src/lib.rs",
            iced::widget::Id::new("test")
        ),
        ThirdSlot::Button(_)
    ));
    assert!(matches!(
        third_slot_for(
            &state,
            tokens,
            Some(VcsKind::Jujutsu),
            &project_id,
            "src/lib.rs",
            iced::widget::Id::new("test")
        ),
        ThirdSlot::JujutsuCommand(_)
    ));
    assert!(matches!(
        third_slot_for(
            &state,
            tokens,
            None,
            &project_id,
            "src/lib.rs",
            iced::widget::Id::new("test")
        ),
        ThirdSlot::Prose(_)
    ));
}

fn at_step(op: knotra_vcs::GitOperation) -> knotra_vcs::OperationInProgress {
    knotra_vcs::OperationInProgress::new(op, knotra_vcs::OperationStage::AtStep)
}

fn between_steps(op: knotra_vcs::GitOperation) -> knotra_vcs::OperationInProgress {
    knotra_vcs::OperationInProgress::new(op, knotra_vcs::OperationStage::BetweenSteps)
}

/// Exactly one Git operation in progress, idle — "Stop
/// this fix attempt" can be pressed.
#[test]
fn stop_control_reason_is_none_with_exactly_one_operation_in_progress() {
    let state = AppState::new(AppConfig::default());
    assert_eq!(
        stop_control_reason(&state, &[at_step(knotra_vcs::GitOperation::Merge)]),
        None
    );
}

/// RFC-077 A1: exactly one operation, but between its steps — Stop is
/// disabled, with its own reason, distinct from every other case.
#[test]
fn stop_control_reason_names_steps_already_committed_between_steps() {
    let state = AppState::new(AppConfig::default());
    assert_eq!(
        stop_control_reason(
            &state,
            &[between_steps(knotra_vcs::GitOperation::CherryPick)]
        ),
        Some(state.t("plain.resolve.stop_steps_committed"))
    );
}

/// More than one Git operation in progress — disabled,
/// naming that knotra will not guess which to stop.
#[test]
fn stop_control_reason_names_more_than_one_operation_in_progress() {
    let state = AppState::new(AppConfig::default());
    assert_eq!(
        stop_control_reason(
            &state,
            &[
                at_step(knotra_vcs::GitOperation::Rebase),
                at_step(knotra_vcs::GitOperation::CherryPick)
            ]
        ),
        Some(state.t("plain.resolve.stop_multiple_in_progress"))
    );
}

/// No Git operation in progress — disabled, with its own
/// reason, distinct from "more than one".
#[test]
fn stop_control_reason_names_nothing_in_progress() {
    let state = AppState::new(AppConfig::default());
    assert_eq!(
        stop_control_reason(&state, &[]),
        Some(state.t("plain.resolve.stop_nothing_in_progress"))
    );
}

/// RFC-067 R3: any operation holding the lock — not necessarily this
/// panel's own — disables it with the standard busy reason, the same
/// text `smart_pull.rs`'s own busy gate shows, even with exactly one
/// operation in progress (busy wins over the count — see
/// `stop_control_reason`'s own doc comment for why).
#[test]
fn stop_control_reason_is_busy_while_interlock_is_held() {
    let mut state = AppState::new(AppConfig::default());
    state
        .operation_interlock
        .try_acquire(OperationOwner::SmartPullExecution)
        .expect("acquire lease");

    assert_eq!(
        stop_control_reason(&state, &[at_step(knotra_vcs::GitOperation::Merge)]),
        Some(state.t("plain.activity.busy"))
    );
}

/// RFC-077 D2/RFC-080 D1: `git -C <folder> <operation> --continue` for
/// each of the five, as a whole string — no operation's command is
/// built, or guessed, from anything but this one method. The folder
/// itself is quoted only on `PowerShell` (Amendment A1: `/repo` does
/// not start with a letter or `-`/`--` then a letter, so it is not
/// structurally safe to leave unquoted there, even though it holds no
/// character `is_safe_unquoted` itself disallows).
#[test]
fn finish_command_is_continue_for_every_operation() {
    use knotra_vcs::GitOperation;
    let folder = if cfg!(windows) { "'/repo'" } else { "/repo" };
    assert_eq!(
        GitOperation::Merge.finish_command("/repo"),
        format!("git -C {folder} merge --continue")
    );
    assert_eq!(
        GitOperation::CherryPick.finish_command("/repo"),
        format!("git -C {folder} cherry-pick --continue")
    );
    assert_eq!(
        GitOperation::Revert.finish_command("/repo"),
        format!("git -C {folder} revert --continue")
    );
    assert_eq!(
        GitOperation::Rebase.finish_command("/repo"),
        format!("git -C {folder} rebase --continue")
    );
    assert_eq!(
        GitOperation::Am.finish_command("/repo"),
        format!("git -C {folder} am --continue")
    );
}

/// RFC-080 D1: a folder with both a space and a `'` must still produce
/// one `git -C` line with neither `cd ` nor `&&` in it.
#[test]
fn finish_command_has_no_cd_or_double_ampersand() {
    use knotra_vcs::GitOperation;
    let command = GitOperation::Rebase.finish_command("it's a folder");
    assert!(command.starts_with("git -C"));
    assert!(!command.contains("cd "));
    assert!(!command.contains("&&"));
}

/// RFC-077 D4: one whole sentence per operation, naming which one, in
/// both languages — read via `GitOperation::stopped_message_key` and
/// the catalog, never from `GitOperation`'s own `Display` (that word
/// is for logs).
#[test]
fn stopped_message_is_one_whole_sentence_per_operation_in_both_languages() {
    use knotra_vcs::GitOperation;

    let en = AppState::new(AppConfig::default());
    let mut ja = AppState::new(AppConfig::default());
    ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);

    let cases = [
        (
            GitOperation::Merge,
            "Stopped. The project is back where it was before the merge.",
            "中断しました。マージを始める前の状態に戻りました。",
        ),
        (
            GitOperation::CherryPick,
            "Stopped. The project is back where it was before the cherry-pick.",
            "中断しました。チェリーピックを始める前の状態に戻りました。",
        ),
        (
            GitOperation::Revert,
            "Stopped. The project is back where it was before the revert.",
            "中断しました。リバートを始める前の状態に戻りました。",
        ),
        (
            GitOperation::Rebase,
            "Stopped. The project is back where it was before the rebase.",
            "中断しました。リベースを始める前の状態に戻りました。",
        ),
        (
            GitOperation::Am,
            "Stopped. The project is back where it was before the patches were applied.",
            "中断しました。パッチを適用する前の状態に戻りました。",
        ),
    ];

    for (op, expected_en, expected_ja) in cases {
        let key = op.stopped_message_key();
        assert_eq!(en.t(key), expected_en, "{op:?}'s English Stopped sentence");
        assert_eq!(ja.t(key), expected_ja, "{op:?}'s Japanese Stopped sentence");
    }
}

fn done_state(outcome: crate::state::conflict_ops::ConflictOutcome) -> (AppState, ProjectId) {
    let (mut state, project_id) = state_with_status(VcsKind::Git);
    state.conflict_ops.phase = crate::state::conflict_ops::ConflictPhase::Done {
        project_id: project_id.clone(),
        outcome,
    };
    (state, project_id)
}

/// RFC-077: a successful Stop already undid the
/// operation — there is nothing left to open, and nothing left to
/// stop. The Stopped state draws its banner and Show details, never
/// the file-list instruction or the Stop control.
#[test]
fn stopped_outcome_draws_neither_the_instruction_nor_stop() {
    let (state, project_id) = done_state(crate::state::conflict_ops::ConflictOutcome::Stopped(
        knotra_vcs::GitOperation::Rebase,
    ));

    let mut ui = crate::tests::headless::simulator(
        resolve_panel(&state, &project_id),
        iced_test::core::Size::new(1200.0, 800.0),
    );
    assert!(
        ui.find(state.t("plain.resolve.instruction")).is_err(),
        "the Stopped state must not draw \"Open each file, choose the final version…\""
    );
    assert!(
        ui.find(state.t("plain.resolve.stop_attempt")).is_err(),
        "the Stopped state must not draw a disabled \"Stop this fix attempt\""
    );
    assert!(
        ui.find(state.t("plain.resolve.stopped.rebase")).is_ok(),
        "the Stopped banner itself must still be drawn"
    );
}

/// A failure is not the same as a successful Stop — the operation it
/// was trying to finish may still be in progress, so Stop stays exactly
/// as it was before this commit.
///
/// RFC-089 D4: unlike Stop, the file-list instruction now does not
/// draw here either — a `Done` phase has no file list on screen (that
/// belongs to `Browsing`) for "Open each file…" to describe. Before
/// this commit, this same test asserted the opposite; the RFC changes
/// that, not an oversight here.
#[test]
fn failed_outcome_draws_stop_but_not_the_instruction() {
    let (state, project_id) = done_state(crate::state::conflict_ops::ConflictOutcome::Failed {
        message_key: "plain.resolve.failed",
        result: None,
    });

    let mut ui = crate::tests::headless::simulator(
        resolve_panel(&state, &project_id),
        iced_test::core::Size::new(1200.0, 800.0),
    );
    assert!(
        ui.find(state.t("plain.resolve.instruction")).is_err(),
        "a Failed outcome has no file list on screen, so the instruction must not draw"
    );
    assert!(
        ui.find(state.t("plain.resolve.stop_attempt")).is_ok(),
        "a Failed outcome must still draw \"Stop this fix attempt\""
    );
    assert!(
        ui.find(state.t("plain.resolve.failed")).is_ok(),
        "the failure's own (now longer) sentence must be shown"
    );
}

// ---------------------------------------------------------------------
// RFC-089 D4: "Open each file…" is named positively, for the one state
// it actually fits — a file list on screen, with at least one file left
// to choose — not for every state it had merely been checked to not
// fit. Driven for Loading, Operating, Browsing (with files, with no
// files, and "Ready to finish") and `ConfirmStop`.
// ---------------------------------------------------------------------

fn conflicted_file(path: &str) -> knotra_vcs::ConflictedFile {
    knotra_vcs::ConflictedFile {
        path: path.to_owned(),
        marker: knotra_vcs::ConflictMarker::BothModified,
    }
}

fn browsing_detail(
    project_id: ProjectId,
    conflicted_files: Vec<knotra_vcs::ConflictedFile>,
) -> knotra_vcs::ProjectConflictDetail {
    knotra_vcs::ProjectConflictDetail {
        project_id,
        project_name: "svc".to_owned(),
        conflicted_files,
        read_error: None,
    }
}

/// While loading, "Loading…" alone — no instruction naming a file list
/// that is not on screen yet.
#[test]
fn loading_draws_neither_the_instruction_nor_the_retired_loading_hint() {
    let (mut state, project_id) = state_with_status(VcsKind::Git);
    state.conflict_ops.phase =
        crate::state::conflict_ops::ConflictPhase::Loading(project_id.clone());

    let mut ui = crate::tests::headless::simulator(
        resolve_panel(&state, &project_id),
        iced_test::core::Size::new(1200.0, 800.0),
    );
    assert!(
        ui.find(state.t("plain.resolve.loading")).is_ok(),
        "the loading line itself must still show"
    );
    assert!(
        ui.find(state.t("plain.resolve.instruction")).is_err(),
        "nothing is listed yet, so the file-list instruction must not show"
    );
}

/// Mid-operation: no file list is on screen (the operation's own status
/// line is), so no instruction either.
#[test]
fn operating_draws_no_instruction() {
    let (mut state, project_id) = state_with_status(VcsKind::Git);
    state.conflict_ops.phase = crate::state::conflict_ops::ConflictPhase::Operating {
        project_id: project_id.clone(),
        action: "Marking done…".to_owned(),
    };

    let mut ui = crate::tests::headless::simulator(
        resolve_panel(&state, &project_id),
        iced_test::core::Size::new(1200.0, 800.0),
    );
    assert!(
        ui.find(state.t("plain.resolve.instruction")).is_err(),
        "an in-progress operation's own status line is shown, not the file-list instruction"
    );
}

/// Browsing, with at least one file still conflicted: this is the one
/// state the instruction actually describes.
#[test]
fn browsing_with_files_draws_the_instruction() {
    let (mut state, project_id) = state_with_status(VcsKind::Git);
    state.conflict_ops.phase = crate::state::conflict_ops::ConflictPhase::Browsing {
        project_id: project_id.clone(),
        detail: browsing_detail(project_id.clone(), vec![conflicted_file("src/lib.rs")]),
    };

    let mut ui = crate::tests::headless::simulator(
        resolve_panel(&state, &project_id),
        iced_test::core::Size::new(1200.0, 800.0),
    );
    assert!(
        ui.find(state.t("plain.resolve.instruction")).is_ok(),
        "a real file list is on screen, so the instruction must show"
    );
}

/// Browsing, with nothing left conflicted ("Ready to finish"): the
/// instruction describes a choice that no longer exists.
#[test]
fn browsing_ready_to_finish_draws_no_instruction() {
    let (mut state, project_id) = state_with_status(VcsKind::Git);
    state.conflict_ops.phase = crate::state::conflict_ops::ConflictPhase::Browsing {
        project_id: project_id.clone(),
        detail: browsing_detail(project_id.clone(), vec![]),
    };
    state.conflict_ops.operations.insert(
        project_id.clone(),
        vec![at_step(knotra_vcs::GitOperation::Rebase)],
    );

    let mut ui = crate::tests::headless::simulator(
        resolve_panel(&state, &project_id),
        iced_test::core::Size::new(1200.0, 800.0),
    );
    assert!(
        ui.find(state.t("plain.resolve.ready_to_finish")).is_ok(),
        "this must actually reach \"Ready to finish\", not the generic no-files text"
    );
    assert!(
        ui.find(state.t("plain.resolve.instruction")).is_err(),
        "there is no file left to choose among, so the instruction must not show"
    );
}

/// Browsing, with nothing conflicted and no operation in progress (not
/// Git, or no operation record at all): the generic "no files" text,
/// not the instruction.
#[test]
fn browsing_no_files_draws_no_instruction() {
    let (mut state, project_id) = state_with_status(VcsKind::Git);
    state.conflict_ops.phase = crate::state::conflict_ops::ConflictPhase::Browsing {
        project_id: project_id.clone(),
        detail: browsing_detail(project_id.clone(), vec![]),
    };

    let mut ui = crate::tests::headless::simulator(
        resolve_panel(&state, &project_id),
        iced_test::core::Size::new(1200.0, 800.0),
    );
    assert!(
        ui.find(state.t("plain.resolve.no_files")).is_ok(),
        "the generic no-files text must show"
    );
    assert!(
        ui.find(state.t("plain.resolve.instruction")).is_err(),
        "there is nothing to choose among, so the instruction must not show"
    );
}

/// `ConfirmStop` replaces the whole body — the file-list instruction
/// describes a step this phase is not in either.
#[test]
fn confirm_stop_draws_no_instruction() {
    let (mut state, project_id) = state_with_status(VcsKind::Git);
    state.conflict_ops.phase = crate::state::conflict_ops::ConflictPhase::ConfirmStop {
        project_id: project_id.clone(),
        detail: browsing_detail(project_id.clone(), vec![conflicted_file("src/lib.rs")]),
    };

    let mut ui = crate::tests::headless::simulator(
        resolve_panel(&state, &project_id),
        iced_test::core::Size::new(1200.0, 800.0),
    );
    assert!(
        ui.find(state.t("plain.resolve.instruction")).is_err(),
        "the stop confirmation replaces the body; the instruction must not show"
    );
    assert!(
        ui.find(state.t("plain.resolve.stop_confirm_title")).is_ok(),
        "the stop confirmation's own title must show instead"
    );
}

// ---------------------------------------------------------------------------
// RFC-089 Amendment A3 D11/D13.
// ---------------------------------------------------------------------------

fn failed_detail(project_id: ProjectId, read_error: &str) -> knotra_vcs::ProjectConflictDetail {
    knotra_vcs::ProjectConflictDetail {
        project_id,
        project_name: "svc".to_owned(),
        conflicted_files: vec![],
        read_error: Some(read_error.to_owned()),
    }
}

/// RFC-089 Amendment A3 D11: asked first — a failed Git read shows the
/// failure, never "No files" and never "Ready to finish", even with an
/// operation in progress (the one condition that would otherwise read
/// as "Ready to finish": no files, an operation present).
#[test]
fn browsing_read_error_shows_the_failure_not_no_files_or_ready_to_finish() {
    let (mut state, project_id) = state_with_status(VcsKind::Git);
    state.conflict_ops.phase = crate::state::conflict_ops::ConflictPhase::Browsing {
        project_id: project_id.clone(),
        detail: failed_detail(project_id.clone(), "fatal: index file corrupt"),
    };
    state.conflict_ops.operations.insert(
        project_id.clone(),
        vec![at_step(knotra_vcs::GitOperation::Rebase)],
    );

    let mut ui = crate::tests::headless::simulator(
        resolve_panel(&state, &project_id),
        iced_test::core::Size::new(1200.0, 800.0),
    );
    assert!(
        ui.find(state.t("plain.resolve.read_failed")).is_ok(),
        "the failed-read sentence must show"
    );
    assert!(
        ui.find("fatal: index file corrupt").is_ok(),
        "the tool's own message must show too"
    );
    assert!(
        ui.find(state.t("plain.resolve.no_files")).is_err(),
        "a failed read is a failure, not an empty list"
    );
    assert!(
        ui.find(state.t("plain.resolve.ready_to_finish")).is_err(),
        "a failed read must never read as \"Ready to finish\""
    );
    assert!(
        ui.find(state.t("plain.resolve.instruction")).is_err(),
        "there is no real file list on screen, so the instruction must not show"
    );
}

/// RFC-089 Amendment A3 D13: Jujutsu's own extra line comes last, after
/// the tool's own message.
#[test]
fn browsing_read_error_for_jujutsu_adds_its_own_line_last() {
    let (mut state, project_id) = state_with_status(VcsKind::Jujutsu);
    state.conflict_ops.phase = crate::state::conflict_ops::ConflictPhase::Browsing {
        project_id: project_id.clone(),
        detail: failed_detail(project_id.clone(), "Error: --template not supported"),
    };

    let mut ui = crate::tests::headless::simulator(
        resolve_panel(&state, &project_id),
        iced_test::core::Size::new(1200.0, 800.0),
    );
    assert!(ui.find(state.t("plain.resolve.read_failed")).is_ok());
    assert!(ui.find("Error: --template not supported").is_ok());
    assert!(
        ui.find(state.t("plain.resolve.jj_read_failed_needs_jujutsu"))
            .is_ok(),
        "Jujutsu's own extra line must show"
    );
}

/// For Git, the `jj_read_failed_needs_jujutsu` line is specific to
/// Jujutsu and must never show.
#[test]
fn browsing_read_error_for_git_never_adds_the_jujutsu_line() {
    let (mut state, project_id) = state_with_status(VcsKind::Git);
    state.conflict_ops.phase = crate::state::conflict_ops::ConflictPhase::Browsing {
        project_id: project_id.clone(),
        detail: failed_detail(project_id.clone(), "fatal: index file corrupt"),
    };

    let mut ui = crate::tests::headless::simulator(
        resolve_panel(&state, &project_id),
        iced_test::core::Size::new(1200.0, 800.0),
    );
    assert!(
        ui.find(state.t("plain.resolve.jj_read_failed_needs_jujutsu"))
            .is_err()
    );
}

/// RFC-089 Amendment A3 D13: a Jujutsu project with files still needing
/// a choice shows the Jujutsu-specific instruction and label, never
/// Git's "...then mark it done" or the renamed "Finish with:".
#[test]
fn browsing_with_files_for_jujutsu_shows_its_own_instruction_and_label() {
    let (mut state, project_id) = state_with_status(VcsKind::Jujutsu);
    state.conflict_ops.phase = crate::state::conflict_ops::ConflictPhase::Browsing {
        project_id: project_id.clone(),
        detail: browsing_detail(project_id.clone(), vec![conflicted_file("src/lib.rs")]),
    };

    let mut ui = crate::tests::headless::simulator(
        resolve_panel(&state, &project_id),
        iced_test::core::Size::new(1200.0, 800.0),
    );
    assert!(
        ui.find(state.t("plain.resolve.jj_instruction")).is_ok(),
        "Jujutsu's own instruction must show"
    );
    assert!(ui.find(state.t("plain.resolve.instruction")).is_err());
    assert!(
        ui.find(state.t("plain.resolve.jj_run_in_terminal")).is_ok(),
        "the renamed label must show"
    );
}
