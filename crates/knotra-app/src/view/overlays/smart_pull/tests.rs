use super::*;
use crate::config::AppConfig;
use crate::state::AppState;
use knotra_vcs::OperationId;
use knotra_vcs::model::operation::{SmartPullPlanEntry, SmartPullSkipReason};

fn entry(disposition: SmartPullDisposition) -> SmartPullPlanEntry {
    SmartPullPlanEntry {
        project_id: ProjectId::new(),
        project_name: "svc".to_owned(),
        is_dirty: matches!(
            disposition,
            SmartPullDisposition::FetchOnly | SmartPullDisposition::StashAndPull
        ),
        has_conflict: false,
        skip_reason: matches!(disposition, SmartPullDisposition::Excluded)
            .then_some(SmartPullSkipReason::Deselected),
        disposition,
    }
}

fn plan(entries: Vec<SmartPullPlanEntry>) -> SmartPullPlan {
    SmartPullPlan {
        id: OperationId::new(),
        entries,
    }
}

/// RFC-074 Amendment A2 D7: marks `entry`'s project as having updates
/// known, matching what `SyncCenterState::build_plan` would have
/// recorded for it at plan time.
fn mark_updates_known(state: &mut AppState, entry: &SmartPullPlanEntry) {
    state.sync.updates_known.insert(entry.project_id.clone());
}

/// RFC-074 Amendment A2 §1/§3 row 1: "the counts always equal the rows", built from
/// one mix across both languages — now covering all four segments
/// (Amendment A2 D7 adds "Check, then get anything new" to the three
/// this test originally covered).
#[test]
fn plan_summary_segments_counts_match_the_rows_in_both_languages() {
    let get_latest = entry(SmartPullDisposition::Pull);
    let check_then_get = entry(SmartPullDisposition::Pull);
    let mixed = plan(vec![
        get_latest.clone(),
        entry(SmartPullDisposition::StashAndPull),
        check_then_get.clone(),
        entry(SmartPullDisposition::FetchOnly),
        entry(SmartPullDisposition::Excluded),
        entry(SmartPullDisposition::Excluded),
    ]);

    let mut en = AppState::new(AppConfig::default());
    mark_updates_known(&mut en, &get_latest);
    assert_eq!(
        plan_summary_segments(&en, &mixed),
        vec![
            "Get latest: 2",
            "Check, then get anything new: 1",
            "Only check for updates: 1",
            "Skip: 2"
        ]
    );

    let mut ja = AppState::new(AppConfig::default());
    ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
    mark_updates_known(&mut ja, &get_latest);
    assert_eq!(
        plan_summary_segments(&ja, &mixed),
        vec![
            "最新を取得: 2",
            "確認して、新しいものがあれば取得: 1",
            "更新の確認のみ: 1",
            "スキップ: 2"
        ]
    );
}

/// RFC-074 Amendment A2 §3 row 2: a count of zero is left out entirely, not shown
/// as "Only check for updates: 0" — checked for each of the four
/// segments in turn, including the two new ones Amendment A2 D7 adds.
#[test]
fn plan_summary_segments_leave_zero_counts_out() {
    let e1 = entry(SmartPullDisposition::Pull);
    let e2 = entry(SmartPullDisposition::Pull);
    let only_get_latest = plan(vec![e1.clone(), e2.clone()]);
    let mut known = AppState::new(AppConfig::default());
    mark_updates_known(&mut known, &e1);
    mark_updates_known(&mut known, &e2);
    assert_eq!(
        plan_summary_segments(&known, &only_get_latest),
        vec!["Get latest: 2"]
    );

    let unknown_state = AppState::new(AppConfig::default());
    let only_check_then_get = plan(vec![
        entry(SmartPullDisposition::Pull),
        entry(SmartPullDisposition::Pull),
    ]);
    assert_eq!(
        plan_summary_segments(&unknown_state, &only_check_then_get),
        vec!["Check, then get anything new: 2"]
    );

    let only_skipped = plan(vec![
        entry(SmartPullDisposition::Excluded),
        entry(SmartPullDisposition::Excluded),
        entry(SmartPullDisposition::Excluded),
    ]);
    assert_eq!(
        plan_summary_segments(&unknown_state, &only_skipped),
        vec!["Skip: 3"]
    );
}

/// RFC-074 Amendment A2 §1: "Changing a row's choice updates the line at once" —
/// both counts are read fresh from `plan.entries` on every call, so a
/// changed disposition is reflected with no cache to invalidate.
#[test]
fn plan_summary_segments_update_when_a_rows_disposition_changes() {
    let state = AppState::new(AppConfig::default());
    let mut p = plan(vec![entry(SmartPullDisposition::FetchOnly)]);
    assert_eq!(
        plan_summary_segments(&state, &p),
        vec!["Only check for updates: 1"]
    );

    p.entries[0].disposition = SmartPullDisposition::StashAndPull;
    assert_eq!(plan_summary_segments(&state, &p), vec!["Get latest: 1"]);
}

/// RFC-074 Amendment A2 §1: never wraps inside a name. Each segment renders as its
/// own `text()` with `Wrapping::None` (the module doc on
/// [`plan_summary_line`] explains why — the non-breaking-space version
/// tried first did not hold for Japanese), so this is checked by
/// rendering, not by inspecting the plain-text content — see
/// `label_overflow_guard.rs`'s own
/// `the_plan_summary_lines_segments_never_wrap_or_clamp`.
#[test]
fn plan_summary_line_renders_one_chip_per_segment() {
    let mut state = AppState::new(AppConfig::default());
    let get_latest = entry(SmartPullDisposition::Pull);
    mark_updates_known(&mut state, &get_latest);
    let p = plan(vec![get_latest, entry(SmartPullDisposition::FetchOnly)]);
    let tokens = &state.theme.tokens;
    let mut ui = crate::tests::headless::simulator(
        plan_summary_line(&state, tokens, &p),
        iced_test::core::Size::new(900.0, 200.0),
    );
    assert!(ui.find("Get latest: 1").is_ok());
    assert!(ui.find("· Only check for updates: 1").is_ok());
}

/// RFC-074 Amendment A2 §1 "Decided": the all-skipped reason, read from the real
/// `pull_modal` view (not the bare catalog key) so this also proves
/// `plain.disabled.choose_one` — wrong here, since projects were
/// chosen — no longer appears in this phase.
#[test]
fn all_skipped_plan_shows_the_new_reason_in_both_languages() {
    let cases = [
        (
            knotra_ui::i18n::Locale::En,
            "Every project is skipped, so nothing would change.",
        ),
        (
            knotra_ui::i18n::Locale::Ja,
            "すべてのプロジェクトがスキップされるため、変更はありません。",
        ),
    ];

    for (locale, reason) in cases {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        state.sync.phase = crate::state::sync::SyncPhase::AwaitingConfirm(plan(vec![entry(
            SmartPullDisposition::Excluded,
        )]));

        let mut ui = crate::tests::headless::simulator(
            pull_modal(&state),
            iced_test::core::Size::new(900.0, 700.0),
        );
        assert!(
            ui.find(reason).is_ok(),
            "locale {locale:?}: the all-skipped reason must be shown"
        );
        assert!(
            ui.find(state.t("plain.disabled.choose_one")).is_err(),
            "locale {locale:?}: the old, wrong reason (\"Choose at least one project.\") \
             must not appear here"
        );
    }
}

/// RFC-074 Amendment A2 D7: "Start getting latest" stays available
/// when only "Check, then get anything new" rows remain — these are
/// still `Pull` disposition under the hood (the availability check,
/// `pull_modal`'s own `has_work`, tests `!= Excluded`, which a `Pull`
/// entry always satisfies regardless of whether its updates are
/// known), so a plan of only such rows is not "nothing would change"
/// and must not show the all-skipped reason.
#[test]
fn start_getting_latest_is_available_when_only_check_then_get_rows_remain() {
    let mut state = AppState::new(AppConfig::default());
    state.sync.phase = crate::state::sync::SyncPhase::AwaitingConfirm(plan(vec![
        entry(SmartPullDisposition::Pull),
        entry(SmartPullDisposition::Pull),
    ]));

    let start_label = state.t("plain.get_latest.start").to_owned();
    let mut ui = crate::tests::headless::simulator(
        pull_modal(&state),
        iced_test::core::Size::new(900.0, 700.0),
    );
    assert!(
        ui.find(state.t("plain.get_latest.all_skipped")).is_err(),
        "a plan of only 'Check, then get anything new' rows is not \"nothing would change\""
    );
    ui.click(start_label.as_str())
        .unwrap_or_else(|e| panic!("\"Start getting latest\" must be clickable: {e}"));
    let messages: Vec<Message> = ui.into_messages().collect();
    assert_eq!(messages.len(), 1, "clicking it must still start the run");
    assert!(matches!(
        messages[0],
        Message::Sync(SyncMessage::ExecuteRequested)
    ));
}

/// `smart_pull.rs:453`'s progress label was hard-coded
/// English ("1 of 2 done"), shown even in the Japanese UI. Now routed
/// through the catalog.
#[test]
fn progress_of_total_is_localised() {
    let en = AppState::new(AppConfig::default());
    let mut ja = AppState::new(AppConfig::default());
    ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);

    assert_eq!(
        crate::placeholders::fill(
            en.t("plain.get_latest.progress_of_total"),
            &[("done", "1"), ("total", "2")],
        ),
        "1 of 2 done"
    );
    assert_eq!(
        crate::placeholders::fill(
            ja.t("plain.get_latest.progress_of_total"),
            &[("done", "1"), ("total", "2")],
        ),
        "2 件中 1 件完了"
    );
}

/// A guard finding beyond simple enumeration: the fetch
/// step's own progress line joined `plain.get_latest.working` and
/// `plain.of` -- two catalog strings -- around two raw numbers with
/// bare spaces. One whole template now; `plain.of` is gone.
#[test]
fn fetch_progress_is_one_whole_sentence_in_both_languages() {
    let en = AppState::new(AppConfig::default());
    let mut ja = AppState::new(AppConfig::default());
    ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);

    assert_eq!(
        crate::placeholders::fill(
            en.t("plain.get_latest.fetch_progress"),
            &[
                ("working", en.t("plain.get_latest.working")),
                ("done", "3"),
                ("total", "7")
            ],
        ),
        "Getting latest… — 3 of 7"
    );
    assert_eq!(
        crate::placeholders::fill(
            ja.t("plain.get_latest.fetch_progress"),
            &[
                ("working", ja.t("plain.get_latest.working")),
                ("done", "3"),
                ("total", "7")
            ],
        ),
        "最新を取得中… — 3 / 7"
    );
}

/// The result step's own whole summary sentence, in both
/// languages, for all three branches and both English's singular and
/// plural counts — replaces the old `"{} {}."` join that double-
/// punctuated every branch ("6 done.. 1 need help..").
#[test]
fn pull_result_summary_text_is_one_whole_sentence_in_both_languages() {
    let en = AppState::new(AppConfig::default());
    let mut ja = AppState::new(AppConfig::default());
    ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);

    assert_eq!(
        pull_result_summary_text(&en, 1, 0, 0),
        "All 1 project is up to date."
    );
    assert_eq!(
        pull_result_summary_text(&en, 6, 0, 0),
        "All 6 projects are up to date."
    );
    assert_eq!(
        pull_result_summary_text(&ja, 6, 0, 0),
        "すべての 6 件のプロジェクトが最新です。"
    );

    assert_eq!(pull_result_summary_text(&en, 5, 0, 1), "5 done. 1 skipped.");
    assert_eq!(
        pull_result_summary_text(&ja, 5, 0, 1),
        "5 件完了。1 件スキップ。"
    );

    assert_eq!(
        pull_result_summary_text(&en, 6, 1, 13),
        "6 done. 1 failed. 13 skipped."
    );
    assert_eq!(
        pull_result_summary_text(&en, 6, 2, 13),
        "6 done. 2 failed. 13 skipped."
    );
    assert_eq!(
        pull_result_summary_text(&ja, 1, 1, 1),
        "1 件完了。1 件失敗。1 件スキップ。"
    );
}

/// RFC-073 A8 handoff Amendment A4 §1 (§4): the D19 test
/// in `i18n.rs` reads a fixed list of catalog keys, so it could never
/// see that this overlay's own result rows (`pull_result_view`, below
/// its running rows) read `plain.needs_help` instead of one of the
/// listed keys for a failed project. Renders `pull_modal` itself, in
/// both languages, for both the running phase and the result phase,
/// with one project done, one failed, one skipped with no reason —
/// and asserts the three result words are on screen and "Needs help"/
/// 「対応が必要」 is not.
///
/// **Seen failing first**, against `smart_pull.rs:629`'s pre-fix
/// reference to the `plain` catalog's own `needs_help` key: the
/// result phase, in both languages, rendered "Needs help"/「対応が必要」
/// for the failed project instead of "Failed"/「失敗」.
#[test]
fn get_latest_rows_show_done_failed_skipped_never_needs_help_in_both_languages() {
    use crate::state::sync::{ProjectOutcome, SyncResult};
    use iced_test::core::Size;
    use knotra_vcs::model::operation::{ProjectOperationResult, SmartPullProgress};

    fn progress(name: &str, outcome: ProjectOperationOutcome) -> SmartPullProgress {
        SmartPullProgress {
            project_id: ProjectId::new(),
            project_name: name.to_owned(),
            result: ProjectOperationResult {
                project_id: ProjectId::new(),
                project_name: None,
                outcome: outcome.clone(),
                success: outcome == ProjectOperationOutcome::Succeeded,
                skip_reason: None,
                commands_executed: Vec::new(),
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: None,
            },
            recovery_hint: None,
        }
    }

    fn outcome_row(name: &str, outcome: ProjectOperationOutcome) -> ProjectOutcome {
        ProjectOutcome {
            project_name: name.to_owned(),
            outcome,
            skip_reason: None,
            commands_executed: Vec::new(),
            stderr: String::new(),
            error_message: None,
            recovery_hint: None,
        }
    }

    fn running_state(locale: knotra_ui::i18n::Locale) -> AppState {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        state.sync.phase = crate::state::sync::SyncPhase::PullRunning {
            plan: plan(vec![
                entry(SmartPullDisposition::Pull),
                entry(SmartPullDisposition::Pull),
                entry(SmartPullDisposition::Pull),
            ]),
            lease_id: crate::state::OperationLeaseId(0),
            started_at: jiff::Timestamp::now(),
            completed: vec![
                progress("done-project", ProjectOperationOutcome::Succeeded),
                progress("failed-project", ProjectOperationOutcome::Failed),
                progress("skipped-project", ProjectOperationOutcome::Skipped),
            ],
        };
        state
    }

    fn done_state(locale: knotra_ui::i18n::Locale) -> AppState {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        state.sync.phase = crate::state::sync::SyncPhase::Done(SyncResult {
            per_project: vec![
                outcome_row("done-project", ProjectOperationOutcome::Succeeded),
                outcome_row("failed-project", ProjectOperationOutcome::Failed),
                outcome_row("skipped-project", ProjectOperationOutcome::Skipped),
            ],
        });
        state
    }

    let size = Size::new(1100.0, 900.0);

    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let (done_word, failed_word, skipped_word, needs_help_word) = match locale {
            knotra_ui::i18n::Locale::En => ("Done", "Failed", "Skipped", "Needs help"),
            knotra_ui::i18n::Locale::Ja => ("完了", "失敗", "スキップ", "対応が必要"),
        };

        for (phase_label, state) in [
            ("running", running_state(locale)),
            ("result", done_state(locale)),
        ] {
            let mut ui = crate::tests::headless::simulator(pull_modal(&state), size);
            assert!(
                ui.find(done_word).is_ok(),
                "{phase_label} rows ({locale:?}) must show {done_word:?}"
            );
            assert!(
                ui.find(failed_word).is_ok(),
                "{phase_label} rows ({locale:?}) must show {failed_word:?}"
            );
            assert!(
                ui.find(skipped_word).is_ok(),
                "{phase_label} rows ({locale:?}) must show {skipped_word:?}"
            );
            assert!(
                ui.find(needs_help_word).is_err(),
                "{phase_label} rows ({locale:?}) must never show {needs_help_word:?} — \
                 D19 forbids a result word doubling as a status word"
            );
        }
    }
}

/// RFC-081 D3: a failed project's own reason and its step's
/// suggested command are shown always, never gated behind "Show
/// details" — `show_op_details` is left `false` on purpose, to
/// prove it.
#[test]
fn a_failed_project_s_step_is_always_shown_the_reason_only_with_details_open_in_both_languages() {
    use crate::state::sync::{ProjectOutcome, SyncResult};
    use iced_test::core::Size;
    use knotra_vcs::model::operation::{RecoveryHint, RecoverySituation};

    fn failed_with_a_step_state(locale: knotra_ui::i18n::Locale) -> AppState {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        state.show_op_details = false;
        let project_id = ProjectId::new();
        state.sync.phase = crate::state::sync::SyncPhase::Done(SyncResult {
            per_project: vec![ProjectOutcome {
                project_name: "billing-service".to_owned(),
                outcome: ProjectOperationOutcome::Failed,
                skip_reason: None,
                commands_executed: vec!["git merge --ff-only @{u}".to_owned()],
                // RFC-081 handoff §3's own probed split-history
                // stderr, exactly — a leading `hint:` line Git adds
                // of its own accord, which `reason_line` must skip
                // in favour of the real reason below it.
                stderr: "hint: Diverging branches can't be fast-forwarded, you need to \
                          merge or rebase them.\nfatal: Not possible to fast-forward, \
                          aborting.\n"
                    .to_owned(),
                error_message: None,
                recovery_hint: Some(RecoveryHint {
                    project_id,
                    // RFC-081 D5: a sentinel, deliberately different
                    // from the catalog's own sentence for this
                    // situation — this string must never appear on
                    // screen (`situation` is Copy log only).
                    situation: "SENTINEL-situation-never-drawn".to_owned(),
                    situation_kind: Some(RecoverySituation::HistorySplit),
                    suggested_commands: vec!["git merge origin/main".to_owned()],
                    see_also: None,
                }),
            }],
        });
        state
    }

    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let state = failed_with_a_step_state(locale);
        let size = Size::new(1100.0, 900.0);
        let mut ui = crate::tests::headless::simulator(pull_modal(&state), size);

        // RFC-081 Amendment A2 §3: the tool's own
        // reason is evidence, drawn only while "Show details" is
        // open — with details closed, as here, it must not be on
        // screen at all, in either language.
        assert!(
            ui.find("fatal: Not possible to fast-forward, aborting.")
                .is_err(),
            "({locale:?}) the reason must not be visible with details closed"
        );
        assert!(
            ui.find(
                "hint: Diverging branches can't be fast-forwarded, you need to merge \
                     or rebase them."
            )
            .is_err(),
            "({locale:?}) the `hint:` line itself must never be shown as the reason"
        );
        assert!(
            ui.find(state.t("plain.recovery.history_split")).is_ok(),
            "({locale:?}) the step's own sentence, through the catalog, must always be \
             visible"
        );
        assert!(
            ui.find("SENTINEL-situation-never-drawn").is_err(),
            "({locale:?}) the raw `situation` string must never be drawn on screen"
        );
        assert!(
            ui.find("git merge origin/main").is_ok(),
            "({locale:?}) the step's own suggested command must always be visible"
        );
        assert!(
            ui.find("git merge --ff-only @{u}").is_err(),
            "({locale:?}) the raw executed-command list stays behind Show details"
        );
        // RFC-081 D6: `review_help_rows` now says what is actually
        // true (D2/D3's own guarantee), not "highlighted rows" —
        // nothing is highlighted.
        assert!(
            ui.find(state.t("plain.get_latest.review_help_rows"))
                .is_ok(),
            "({locale:?}) the body text, through the catalog, must be visible when a \
             project failed"
        );

        // With details open, the step stays, the reason appears
        // (after the step, per RFC-081 Amendment A2 §3), and the raw
        // executed command also appears.
        let mut open_state = failed_with_a_step_state(locale);
        open_state.show_op_details = true;
        let mut ui = crate::tests::headless::simulator(pull_modal(&open_state), size);
        assert!(
            ui.find(open_state.t("plain.recovery.history_split"))
                .is_ok(),
            "({locale:?}) the step's own sentence must still be visible with details open"
        );
        assert!(
            ui.find("fatal: Not possible to fast-forward, aborting.")
                .is_ok(),
            "({locale:?}) the reason must appear once details are open"
        );
        assert!(
            ui.find("git merge --ff-only @{u}").is_ok(),
            "({locale:?}) the raw executed command must show with details open, \
             indented by layout rather than by characters in the string"
        );
    }
}

/// RFC-081 handoff Amendment A1 §1: `WorkNotFound`'s own step now
/// carries a real, read-only command (`git stash list`) — this
/// proves it is shown under its project, through the catalog's own
/// `work_not_found` sentence, and is Copy-able, in both languages,
/// with details closed (RFC-081 D3: never gated behind "Show
/// details").
#[test]
fn work_not_found_shows_its_own_command_with_copy_in_both_languages() {
    use crate::message::Message;
    use crate::state::sync::{ProjectOutcome, SyncResult};
    use iced_test::core::Size;
    use knotra_vcs::model::operation::{RecoveryHint, RecoverySituation};

    const COMMAND: &str = "git -C /repo/billing-service stash list";

    fn work_not_found_state(locale: knotra_ui::i18n::Locale) -> AppState {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        state.show_op_details = false;
        let project_id = ProjectId::new();
        state.sync.phase = crate::state::sync::SyncPhase::Done(SyncResult {
            per_project: vec![ProjectOutcome {
                project_name: "billing-service".to_owned(),
                outcome: ProjectOperationOutcome::Failed,
                skip_reason: None,
                commands_executed: vec![],
                stderr: String::new(),
                error_message: None,
                recovery_hint: Some(RecoveryHint {
                    project_id,
                    situation: "SENTINEL-situation-never-drawn".to_owned(),
                    situation_kind: Some(RecoverySituation::WorkNotFound),
                    suggested_commands: vec![COMMAND.to_owned()],
                    see_also: None,
                }),
            }],
        });
        state
    }

    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let state = work_not_found_state(locale);
        let copy_label = state.t("plain.resolve.copy_command").to_owned();
        let size = Size::new(1100.0, 900.0);
        let mut ui = crate::tests::headless::simulator(pull_modal(&state), size);

        assert!(
            ui.find(state.t("plain.recovery.work_not_found")).is_ok(),
            "({locale:?}) the step's own sentence, through the catalog, must always be \
             visible"
        );
        assert!(
            ui.find("SENTINEL-situation-never-drawn").is_err(),
            "({locale:?}) the raw `situation` string must never be drawn on screen"
        );
        assert!(
            ui.find(COMMAND).is_ok(),
            "({locale:?}) the command must be shown before it can be copied"
        );

        ui.click(copy_label.as_str())
            .unwrap_or_else(|e| panic!("({locale:?}) Copy must be clickable: {e}"));
        let messages: Vec<Message> = ui.into_messages().collect();
        assert_eq!(
            messages.len(),
            1,
            "({locale:?}) Copy must publish exactly one message"
        );
        match &messages[0] {
            Message::CopyCommand(copied) => assert_eq!(
                copied, COMMAND,
                "({locale:?}) Copy must publish exactly the shown command text"
            ),
            other => panic!("({locale:?}) expected Message::CopyCommand, got {other:?}"),
        }
    }
}

/// RFC-081 Amendment A2 §3: a sentinel `error_message` (`stderr`
/// deliberately empty, forcing `reason_line`'s own fallback path,
/// never reached by the other test in this file) must not be on
/// screen with details closed, and must appear once they are open
/// — the step itself (through the catalog, with Copy) is visible
/// either way.
#[test]
fn a_sentinel_error_message_is_hidden_until_details_are_open_in_both_languages() {
    use crate::state::sync::{ProjectOutcome, SyncResult};
    use iced_test::core::Size;
    use knotra_vcs::model::operation::{RecoveryHint, RecoverySituation};

    const SENTINEL: &str = "SENTINEL-error-message-never-shown-with-details-closed";

    fn state_with_details(locale: knotra_ui::i18n::Locale, show_op_details: bool) -> AppState {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        state.show_op_details = show_op_details;
        let project_id = ProjectId::new();
        state.sync.phase = crate::state::sync::SyncPhase::Done(SyncResult {
            per_project: vec![ProjectOutcome {
                project_name: "billing-service".to_owned(),
                outcome: ProjectOperationOutcome::Failed,
                skip_reason: None,
                commands_executed: vec![],
                stderr: String::new(),
                error_message: Some(SENTINEL.to_owned()),
                recovery_hint: Some(RecoveryHint {
                    project_id,
                    situation: "unused".to_owned(),
                    situation_kind: Some(RecoverySituation::GetLatestFailed),
                    suggested_commands: vec![],
                    see_also: None,
                }),
            }],
        });
        state
    }

    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let closed = state_with_details(locale, false);
        let size = Size::new(1100.0, 900.0);
        let mut ui = crate::tests::headless::simulator(pull_modal(&closed), size);
        assert!(
            ui.find(closed.t("plain.recovery.get_latest_failed"))
                .is_ok(),
            "({locale:?}) the step must be visible with details closed"
        );
        assert!(
            ui.find(SENTINEL).is_err(),
            "({locale:?}) the sentinel error_message must not be on screen with details \
             closed"
        );

        let open = state_with_details(locale, true);
        let mut ui = crate::tests::headless::simulator(pull_modal(&open), size);
        assert!(
            ui.find(SENTINEL).is_ok(),
            "({locale:?}) the sentinel error_message must appear once details are open"
        );
    }
}
