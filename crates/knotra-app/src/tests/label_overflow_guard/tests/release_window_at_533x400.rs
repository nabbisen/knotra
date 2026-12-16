use super::{REFERENCE_SIZE, check_label};
use crate::config::AppConfig;
use crate::state::AppState;
use iced_test::core::Size;

/// RFC-080 D3: the release window's own Copy, beside a shown recovery
/// command, is never squeezed — checked at 533x400 logical (800x600
/// at 150%), in Japanese, with a folder path long enough that the
/// command itself wraps onto more than one line. `check_label`
/// requires the label to render at exactly its natural size, not just
/// "not zero" (Review 280 §2.1's own lesson).
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
              Linux CI runner -- the widths this test measures would be some other \
              font's elsewhere"
)]
fn release_window_copy_is_never_squeezed_at_533x400_japanese_with_a_wrapping_command() {
    use knotra_vcs::ProjectId;
    use knotra_vcs::model::operation::{
        FreezeProjectResult, FreezeResult, RecoveryHint, RecoverySituation,
    };

    let long_command = "git -C /home/user/とても長いプロジェクトのフォルダーの名前/サブ\
                         ディレクトリ/さらに深い階層のフォルダー tag -d v1.0.0"
        .to_owned();

    let mut state = AppState::new(AppConfig::default());
    state.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
    state.show_op_details = true;
    let project_id = ProjectId::new();
    state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
        freeze_name: "v1.0.0".to_owned(),
        project_results: vec![FreezeProjectResult {
            project_id: project_id.clone(),
            project_name: "長いプロジェクト名前".to_owned(),
            success: true,
            commands_executed: vec![],
            stdout: String::new(),
            stderr: String::new(),
            rollback_attempted: true,
            rollback_succeeded: Some(false),
            recovery_hint: Some(RecoveryHint {
                project_id,
                situation: "rollback failed".to_owned(),
                situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
                suggested_commands: vec![long_command.clone()],
                see_also: None,
            }),
            error_message: None,
        }],
        outcome: knotra_vcs::model::operation::FreezeOutcome::RollbackFailed,
    });

    let copy_label = state.t("plain.resolve.copy_command").to_owned();

    let logical = crate::tests::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);
    let mut ui =
        crate::tests::headless::simulator(crate::view::overlays::tag_modal(&state), logical);
    let mut reference =
        crate::tests::headless::simulator(crate::view::overlays::tag_modal(&state), REFERENCE_SIZE);

    let wrapped = ui
        .find(long_command.as_str())
        .unwrap_or_else(|e| panic!("command text not found at 533x400: {e}"))
        .bounds()
        .height;
    let single_line = reference
        .find(long_command.as_str())
        .unwrap_or_else(|e| panic!("command text not found at the reference size: {e}"))
        .bounds()
        .height;
    assert!(
        wrapped > single_line + 0.5,
        "the command must actually wrap at 533x400 ({wrapped}) vs its single-line \
         height at the reference size ({single_line}) -- otherwise this is not testing \
         what it claims to"
    );

    check_label(
        &mut ui,
        &mut reference,
        &copy_label,
        logical.width,
        "release window result row Copy, 533x400 ja, wrapping command",
    )
    .unwrap();
}

/// RFC-081 D3: the longest step sentence (`plain.recovery.
/// work_not_restored`, RFC-081's own accepted text — not yet wired
/// through the catalog, commit 4's own job, so the exact strings are
/// copied here directly) wraps inside its row rather than being cut,
/// at 800×600/150% (533×400 logical), in both languages, in each of
/// the three windows this step is now always shown in. Checked the
/// same way `release_window_copy_is_never_squeezed_at_533x400_
/// japanese_with_a_wrapping_command` above checks a wrapping
/// command: the wrapped height must exceed the single-line height a
/// huge reference window gives the same text — proof it actually
/// wrapped onto more than one line, not proof merely that `find`
/// matched it (a clamp could still truncate within one line's own
/// height without failing that alone).
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
              Linux CI runner -- the widths this test measures would be some other \
              font's elsewhere"
)]
fn the_longest_step_sentence_wraps_at_533x400_in_every_window_in_both_languages() {
    use knotra_vcs::ProjectId;
    use knotra_vcs::model::operation::{
        ProjectOperationOutcome, ProjectOperationResult, RecoveryHint, RecoverySituation,
    };

    // RFC-081 D5: the sentence rendered is always the catalog's own
    // `plain.recovery.work_not_restored` (through `situation_kind`)
    // — never `situation` itself, a sentinel here on purpose, since
    // D5's own guard requires it is never drawn.
    fn hint(project_id: ProjectId) -> RecoveryHint {
        RecoveryHint {
            project_id,
            situation: "SENTINEL-situation-never-drawn".to_owned(),
            situation_kind: Some(RecoverySituation::WorkNotRestored),
            suggested_commands: vec![],
            see_also: None,
        }
    }

    let logical = crate::tests::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);

    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        // Get latest safely's result.
        {
            use crate::state::sync::{ProjectOutcome, SyncPhase, SyncResult};

            let project_id = ProjectId::new();
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            let sentence = state.t("plain.recovery.work_not_restored");
            state.sync.phase = SyncPhase::Done(SyncResult {
                per_project: vec![ProjectOutcome {
                    project_name: "billing-service".to_owned(),
                    outcome: ProjectOperationOutcome::Failed,
                    skip_reason: None,
                    commands_executed: vec![],
                    stderr: String::new(),
                    error_message: None,
                    recovery_hint: Some(hint(project_id)),
                }],
            });
            let mut ui = crate::tests::headless::simulator(
                crate::view::overlays::pull_modal(&state),
                logical,
            );
            let mut reference = crate::tests::headless::simulator(
                crate::view::overlays::pull_modal(&state),
                REFERENCE_SIZE,
            );
            let wrapped = ui
                .find(sentence)
                .unwrap_or_else(|e| panic!("({locale:?}) get latest: step sentence not found: {e}"))
                .bounds()
                .height;
            let single_line = reference
                .find(sentence)
                .unwrap_or_else(|e| {
                    panic!(
                        "({locale:?}) get latest: step sentence not found at reference size: {e}"
                    )
                })
                .bounds()
                .height;
            assert!(
                wrapped > single_line + 0.5,
                "({locale:?}) get latest: the step sentence must wrap at 533x400 \
                 ({wrapped}) vs its single-line height at the reference size \
                 ({single_line})"
            );
        }

        // Save release point's result.
        {
            use knotra_vcs::FreezeOutcome;
            use knotra_vcs::model::operation::{FreezeProjectResult, FreezeResult};

            let project_id = ProjectId::new();
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            let sentence = state.t("plain.recovery.work_not_restored");
            state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
                freeze_name: "v1.0.0".to_owned(),
                project_results: vec![FreezeProjectResult {
                    project_id: project_id.clone(),
                    project_name: "billing-service".to_owned(),
                    success: false,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: String::new(),
                    rollback_attempted: false,
                    rollback_succeeded: None,
                    recovery_hint: Some(hint(project_id)),
                    error_message: None,
                }],
                outcome: FreezeOutcome::RollbackFailed,
            });
            let mut ui = crate::tests::headless::simulator(
                crate::view::overlays::tag_modal(&state),
                logical,
            );
            let mut reference = crate::tests::headless::simulator(
                crate::view::overlays::tag_modal(&state),
                REFERENCE_SIZE,
            );
            let wrapped = ui
                .find(sentence)
                .unwrap_or_else(|e| {
                    panic!("({locale:?}) save release point: step sentence not found: {e}")
                })
                .bounds()
                .height;
            let single_line = reference
                .find(sentence)
                .unwrap_or_else(|e| {
                    panic!(
                        "({locale:?}) save release point: step sentence not found at \
                         reference size: {e}"
                    )
                })
                .bounds()
                .height;
            assert!(
                wrapped > single_line + 0.5,
                "({locale:?}) save release point: the step sentence must wrap at \
                 533x400 ({wrapped}) vs its single-line height at the reference size \
                 ({single_line})"
            );
        }

        // Change work area's result.
        {
            use knotra_vcs::model::operation::ContextSwitchResult;

            let project_id = ProjectId::new();
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            let sentence = state.t("plain.recovery.work_not_restored");
            state.context_ops.phase =
                crate::state::context::ContextPhase::Done(ContextSwitchResult {
                    project_id: project_id.clone(),
                    project_name: "billing-service".to_owned(),
                    target: "feature/foo".to_owned(),
                    operation_result: ProjectOperationResult {
                        project_id: project_id.clone(),
                        project_name: Some("billing-service".to_owned()),
                        outcome: ProjectOperationOutcome::Failed,
                        success: false,
                        skip_reason: None,
                        commands_executed: vec![],
                        stdout: String::new(),
                        stderr: String::new(),
                        exit_code: Some(1),
                        error_message: None,
                    },
                    recovery_hint: Some(hint(project_id)),
                });
            let mut ui = crate::tests::headless::simulator(
                crate::view::overlays::switch_modal(&state),
                logical,
            );
            let mut reference = crate::tests::headless::simulator(
                crate::view::overlays::switch_modal(&state),
                REFERENCE_SIZE,
            );
            let wrapped = ui
                .find(sentence)
                .unwrap_or_else(|e| {
                    panic!("({locale:?}) change work area: step sentence not found: {e}")
                })
                .bounds()
                .height;
            let single_line = reference
                .find(sentence)
                .unwrap_or_else(|e| {
                    panic!(
                        "({locale:?}) change work area: step sentence not found at \
                         reference size: {e}"
                    )
                })
                .bounds()
                .height;
            assert!(
                wrapped > single_line + 0.5,
                "({locale:?}) change work area: the step sentence must wrap at 533x400 \
                 ({wrapped}) vs its single-line height at the reference size \
                 ({single_line})"
            );
        }
    }
}

/// RFC-081 Amendment A3 §2 (Review 386 F2): extends the guard above —
/// Save release point's own step is laid out at the row's full width,
/// not confined to the result column (previously `FillPortion(2)` of
/// a `name`/`result` 2+2 split, capping the step's own container at
/// roughly half the row). `release_point_not_removed` is the longest
/// step sentence reachable in this window specifically (not the
/// longest overall — `work_not_restored`, used above, cannot actually
/// occur here; it is Get latest's own situation).
///
/// Measured directly before writing this assertion: at 533x400
/// logical (800x600 at 150%), Japanese, this sentence's own rendered
/// width is 480.0 — essentially the full available row width (533.33
/// minus the icon column and the modal's own padding) — against a
/// `name`/`result` column width of 235.67 at the very same render.
/// The threshold below (400.0) sits well above what a 2+2
/// `FillPortion` confinement could ever produce (at most roughly
/// half of 480, i.e. ~250) and well under the measured 480, so this
/// assertion fails under the pre-fix layout and passes under the
/// fixed one with real headroom on both sides.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
              Linux CI runner -- the widths this test measures would be some other \
              font's elsewhere"
)]
fn release_point_not_removed_step_spans_the_row_s_full_width_at_533x400_japanese() {
    use knotra_vcs::FreezeOutcome;
    use knotra_vcs::ProjectId;
    use knotra_vcs::model::operation::{
        FreezeProjectResult, FreezeResult, RecoveryHint, RecoverySituation,
    };

    let project_id = ProjectId::new();
    let mut state = AppState::new(AppConfig::default());
    state.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
    let sentence = state
        .t("plain.recovery.release_point_not_removed")
        .to_owned();
    state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
        freeze_name: "v1.0.0".to_owned(),
        project_results: vec![FreezeProjectResult {
            project_id: project_id.clone(),
            project_name: "billing-service".to_owned(),
            success: false,
            commands_executed: vec![],
            stdout: String::new(),
            stderr: String::new(),
            rollback_attempted: false,
            rollback_succeeded: None,
            recovery_hint: Some(RecoveryHint {
                project_id,
                situation: "SENTINEL-situation-never-drawn".to_owned(),
                situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
                suggested_commands: vec![],
                see_also: None,
            }),
            error_message: None,
        }],
        outcome: FreezeOutcome::RollbackFailed,
    });

    let logical = crate::tests::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);
    let mut ui =
        crate::tests::headless::simulator(crate::view::overlays::tag_modal(&state), logical);
    let step_width = ui
        .find(sentence.as_str())
        .unwrap_or_else(|e| panic!("step sentence not found at 533x400: {e}"))
        .bounds()
        .width;
    assert!(
        step_width > 400.0,
        "the step must span close to the row's full width at 533x400, got {step_width} -- \
         a result-column-confined layout (2+2 FillPortion) could not exceed roughly half \
         of that"
    );
}
