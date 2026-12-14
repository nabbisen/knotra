//! Activity strip and project-removal undo snackbar.
//!
//! RFC-071 Amendment A3 D14: every text size here is `body` — a status
//! message, a button label, or a reason, never incidental metadata.

use iced::{
    Alignment, Element, Length,
    widget::{Space, column, container, row, text},
};

use knotra_ui::widget::{
    body_badge_diameter, ghost_control, secondary_control, secondary_control_maybe, status_badge,
};

use crate::{
    message::{ActivityMessage, Message, WorkspaceMessage},
    state::{ActivityRetryAction, AppState, LatestOpState, RetryAvailability, UndoableChange},
};

pub fn view(state: &AppState) -> Option<Element<'_, Message>> {
    let tokens = &state.theme.tokens;
    if let Some(change) = &state.recent_change {
        let msg = match change {
            UndoableChange::Removed(removal) => crate::placeholders::fill(
                state.t("plain.undo.removed"),
                &[("name", removal.project.name.as_str())],
            ),
            // RFC-076 stage 3 §1: composed the same way stage 2's own
            // search-step counts are (`add_project_modal::compose_count`)
            // — exact for 1, 2 and 12, no English singular needed here
            // (the handoff's own test row only ever asks for "Projects
            // added: n", unlike "unreadable" which does split on 1).
            UndoableChange::Added { count, .. } => super::add_project_modal::compose_count(
                state.t("plain.undo.added_count"),
                *count as u64,
            ),
        };
        let snackbar = container(
            row![
                text(msg)
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
                Space::new().width(Length::Fill),
                // RFC-075 stage 3 §1: real snora controls now, each its
                // own Tab stop, inside the page's own wrap.
                secondary_control(
                    tokens,
                    state.t("plain.undo.undo"),
                    Message::Workspace(WorkspaceMessage::UndoRecentChange),
                    crate::view::ids::activity_strip::undo(),
                ),
                ghost_control(
                    tokens,
                    state.t("plain.undo.dismiss"),
                    Message::Workspace(WorkspaceMessage::DismissUndoSnackbar),
                    crate::view::ids::activity_strip::dismiss(),
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .padding([4, 12]),
        )
        .width(Length::Fill);
        return Some(snackbar.into());
    }

    match &state.activity.latest {
        LatestOpState::Idle => None,
        LatestOpState::Running {
            label, done, total, ..
        } => {
            let progress_label = if *total > 0 {
                format!("⟳  {}  {}/{}", label, done, total)
            } else {
                format!("⟳  {}", label)
            };
            Some(
                container(
                    row![
                        text(progress_label)
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
                        Space::new().width(Length::Fill)
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .padding([4, 12]),
                )
                .width(Length::Fill)
                .into(),
            )
        }
        LatestOpState::Completed { log, retry } => {
            let succeeded = log.result.successful_projects().len();
            let failed = log.result.failed_projects().len();
            let skipped = log.result.skipped_projects().len();
            // RFC-073 handoff Amendment A3 §1: `history`'s own aggregate
            // mapping (success / partial, `warning` / failure, with the
            // rollback cases a plain succeeded/failed/skipped count would
            // miss), not a second, narrower guess kept beside it.
            let (tone, glyph) = super::history::aggregate_badge(&log.result);
            // RFC-035 R16/Handoff 030 §4.2: `failed` is now guarded the same
            // way `skipped` already was — a fully successful run no longer
            // prints "0 failed" (`060` finding 4). `succeeded` stays
            // unconditional: it is the segment that anchors the count, and
            // a run with zero successes needs "0 succeeded" to say so.
            // Building the segments as a list and joining them (rather than
            // conditionally appending onto a base string) is what keeps the
            // separator from dangling when a segment is omitted.
            // RFC-073 A8 handoff Amendment A4 §2 (Review 373 S2): a run
            // with a rollback replaces the whole succeeded/failed/skipped
            // count — those counts are about each project's *own*
            // operation, and say nothing about a project a later failure
            // then undid. One word for the whole run instead, the same
            // two `history` keys the aggregate badge above already
            // reads for its own tone/icon.
            let segments = if log.result.rollback_attempted {
                vec![
                    if log.result.rollback_succeeded == Some(true) {
                        state.t("history.rollback_note")
                    } else {
                        state.t("history.status_rollback_failed")
                    }
                    .to_owned(),
                ]
            } else {
                let n = crate::placeholders::group_thousands(succeeded as u64);
                let mut segments = vec![crate::placeholders::fill(
                    state.t("plain.activity.succeeded_count"),
                    &[("n", n.as_str())],
                )];
                if failed > 0 {
                    let n = crate::placeholders::group_thousands(failed as u64);
                    segments.push(crate::placeholders::fill(
                        state.t("plain.activity.failed_count"),
                        &[("n", n.as_str())],
                    ));
                }
                if skipped > 0 {
                    let n = crate::placeholders::group_thousands(skipped as u64);
                    segments.push(crate::placeholders::fill(
                        state.t("plain.activity.skipped_count"),
                        &[("n", n.as_str())],
                    ));
                }
                segments
            };
            let label = segments_label(
                state,
                super::operation_kind_label(state, &log.result.kind),
                &segments,
            );

            let mut content = row![
                // RFC-073 D9/handoff Amendment A3 §1: `status_badge`, not a
                // plain-text glyph baked into the label string.
                row![
                    status_badge(tokens, tone, &glyph, body_badge_diameter(tokens)),
                    text(label)
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                Space::new().width(Length::Fill)
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            // R3: collected, not pushed into `content` — a reason pushed
            // into the row as one more `Shrink` item contributed its own
            // full natural width to the row's own total, which is what
            // pushed Details (詳細) past the window's own edge
            // (`task-142/b/19`). Rendered on its own line below the row
            // instead (`reason_row` below), `Length::Fill` and wrapping,
            // the same "own line, never a sibling's width" fix the
            // footer got.
            let mut reason: Option<&str> = None;
            match retry {
                RetryAvailability::Available(action) => {
                    let (label, source_operation_id) = match action {
                        ActivityRetryAction::FetchFailed {
                            source_operation_id,
                            ..
                        } => (
                            state.t("plain.activity.retry_failed_fetches"),
                            source_operation_id,
                        ),
                        ActivityRetryAction::ReviewSmartPull {
                            source_operation_id,
                            ..
                        } => (state.t("plain.activity.review_retry"), source_operation_id),
                    };
                    let retry = (!state.operation_interlock.is_busy()).then_some(
                        Message::Activity(ActivityMessage::RetryRequested {
                            source_operation_id: *source_operation_id,
                        }),
                    );
                    // RFC-075 stage 3 §1: a real snora control now — not
                    // named in the handoff's own Undo/Dismiss/Details
                    // table (see `ids::activity_strip::retry`'s own doc
                    // comment).
                    content = content.push(secondary_control_maybe(
                        tokens,
                        label,
                        retry,
                        crate::view::ids::activity_strip::retry(),
                    ));
                    if state.operation_interlock.is_busy() {
                        reason = Some(state.t("plain.activity.busy"));
                    }
                }
                RetryAvailability::Unavailable(unavailable) => {
                    reason = Some(state.t(unavailable.i18n_key()));
                }
                RetryAvailability::NotApplicable => {}
            }

            // RFC-071 D5: "Details" becomes `secondary` — the retry button
            // beside it (when shown) is the row's one mutating action.
            // Not a focus target today (no focus-order wiring exists for
            // the activity strip), so `false` is passed explicitly.
            // RFC-073 D8: `SMALL_BUTTON_HEIGHT`, matching the retry button.
            content = content.push(secondary_control(
                tokens,
                state.t("plain.activity.details"),
                Message::Activity(ActivityMessage::DetailsRequested {
                    operation_id: log.result.operation_id,
                }),
                crate::view::ids::activity_strip::details(),
            ));

            let mut strip = column![content].spacing(4);
            if let Some(r) = reason {
                strip = strip.push(
                    text(r.to_owned())
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens))
                        .width(Length::Fill),
                );
            }
            Some(container(strip.padding([4, 12])).width(Length::Fill).into())
        }
    }
}

/// `LatestOpState::Completed`'s own label: `kind_label`, then its segments
/// joined with the catalog's own separator (Task 145 §4) -- never a literal
/// `", "`, so the Japanese strip reads 「...: ...、...」 rather than
/// mixing in an English comma.
fn segments_label(state: &AppState, kind_label: &str, segments: &[String]) -> String {
    format!(
        "{}: {}",
        kind_label,
        crate::placeholders::join_list(segments, state.t("plain.list_separator")),
    )
}

#[cfg(test)]
mod tests {
    use crate::config::AppConfig;
    use crate::state::{AppState, LatestOpState, RetryAvailability};
    use knotra_vcs::ProjectId;
    use knotra_vcs::model::operation::{
        OperationId, OperationKind, OperationLog, OperationResult, ProjectOperationOutcome,
        ProjectOperationResult,
    };

    fn succeeded_project(name: &str) -> ProjectOperationResult {
        ProjectOperationResult {
            project_id: ProjectId::new(),
            project_name: Some(name.to_owned()),
            outcome: ProjectOperationOutcome::Succeeded,
            success: true,
            skip_reason: None,
            commands_executed: vec!["git tag v1.0.0".to_owned()],
            stdout: String::new(),
            stderr: String::new(),
            exit_code: Some(0),
            error_message: None,
        }
    }

    fn rollback_log(rollback_succeeded: Option<bool>) -> OperationLog {
        let now = jiff::Timestamp::now();
        OperationLog {
            result: OperationResult {
                operation_id: OperationId::new(),
                kind: OperationKind::Freeze,
                started_at: now,
                finished_at: now,
                per_project: vec![succeeded_project("svc-a")],
                rollback_attempted: true,
                rollback_succeeded,
            },
            recovery_hints: Vec::new(),
        }
    }

    /// RFC-073 A8 handoff Amendment A4 §2 (Review 373 S2): a run with a
    /// rollback replaces the whole succeeded/failed/skipped count —
    /// those counts describe each project's own operation, which really
    /// did succeed, and say nothing about a run that then undid it.
    #[test]
    fn a_run_with_a_rollback_replaces_its_counts_in_both_languages() {
        for locale_and_words in [
            (
                knotra_ui::i18n::Locale::En,
                "Rolled back",
                "Rollback failed",
            ),
            (
                knotra_ui::i18n::Locale::Ja,
                "ロールバック済み",
                "ロールバック失敗",
            ),
        ] {
            let (locale, rolled_back_word, rollback_failed_word) = locale_and_words;
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            let kind_label =
                super::super::operation_kind_label(&state, &OperationKind::Freeze).to_owned();

            // RFC-073 A8 handoff Amendment A5 §2 (Review 374 T2): the old
            // code's own whole line for this run's one succeeded project —
            // `rollback_log` always has exactly one, so the old counts path
            // would draw "1 done" (`plain.activity.succeeded_count` filled
            // with `n: "1"`), never "0 done" (which could never appear
            // either way and so could never catch a regression back to the
            // old behaviour).
            let old_counts_line = super::segments_label(
                &state,
                &kind_label,
                &[crate::placeholders::fill(
                    state.t("plain.activity.succeeded_count"),
                    &[("n", "1")],
                )],
            );

            state.activity.latest = LatestOpState::Completed {
                log: rollback_log(Some(true)),
                retry: RetryAvailability::NotApplicable,
            };
            {
                let mut ui = crate::headless::simulator(
                    super::view(&state).expect("Completed state always renders"),
                    iced_test::core::Size::new(900.0, 200.0),
                );
                let expected =
                    super::segments_label(&state, &kind_label, &[rolled_back_word.to_owned()]);
                assert!(
                    ui.find(expected.as_str()).is_ok(),
                    "({locale:?}) expected {expected:?} on the strip"
                );
                assert!(
                    ui.find(old_counts_line.as_str()).is_err(),
                    "({locale:?}) the old counts line {old_counts_line:?} must not survive a \
                     rollback"
                );
            }

            state.activity.latest = LatestOpState::Completed {
                log: rollback_log(Some(false)),
                retry: RetryAvailability::NotApplicable,
            };
            {
                let mut ui = crate::headless::simulator(
                    super::view(&state).expect("Completed state always renders"),
                    iced_test::core::Size::new(900.0, 200.0),
                );
                let expected =
                    super::segments_label(&state, &kind_label, &[rollback_failed_word.to_owned()]);
                assert!(
                    ui.find(expected.as_str()).is_ok(),
                    "({locale:?}) expected {expected:?} on the strip"
                );
                assert!(
                    ui.find(old_counts_line.as_str()).is_err(),
                    "({locale:?}) the old counts line {old_counts_line:?} must not survive a \
                     failed rollback"
                );
            }
        }
    }

    /// RFC-073 A8 follow-up (Review 375 §3): the activity strip, History
    /// and the detail panel named this operation `plain.activity.
    /// kind_freeze` ("Record release point"), while the button and the
    /// window itself say `plain.save_release_point` ("Save release
    /// point") -- D20's one-name-per-thing rule, broken. `operation_kind_
    /// label` now reads `plain.save_release_point` for `OperationKind::
    /// Freeze`, and `plain.activity.kind_freeze` is gone from both
    /// catalogs. **Seen failing first** against today's (pre-fix) code,
    /// which read `plain.activity.kind_freeze` ("Record release point").
    #[test]
    fn save_release_point_is_the_one_name_for_the_freeze_operation_in_both_languages() {
        for locale_and_words in [
            (
                knotra_ui::i18n::Locale::En,
                "Save release point",
                "Record release point",
            ),
            (
                knotra_ui::i18n::Locale::Ja,
                "リリースポイントを保存",
                "リリースポイントを記録",
            ),
        ] {
            let (locale, save_words, record_words) = locale_and_words;
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);

            let now = jiff::Timestamp::now();
            state.activity.latest = LatestOpState::Completed {
                log: OperationLog {
                    result: OperationResult {
                        operation_id: OperationId::new(),
                        kind: OperationKind::Freeze,
                        started_at: now,
                        finished_at: now,
                        per_project: vec![succeeded_project("svc-a")],
                        rollback_attempted: false,
                        rollback_succeeded: None,
                    },
                    recovery_hints: Vec::new(),
                },
                retry: RetryAvailability::NotApplicable,
            };

            let mut ui = crate::headless::simulator(
                super::view(&state).expect("Completed state always renders"),
                iced_test::core::Size::new(900.0, 200.0),
            );
            // The whole compound line, built from `save_words` directly --
            // not from `operation_kind_label` itself, which is exactly
            // what this test exists to check -- so a regression back to
            // the old key cannot make this assertion vacuously true the
            // way comparing against the function's own output would.
            let expected = super::segments_label(
                &state,
                save_words,
                &[crate::placeholders::fill(
                    state.t("plain.activity.succeeded_count"),
                    &[("n", "1")],
                )],
            );
            assert!(
                ui.find(expected.as_str()).is_ok(),
                "({locale:?}) expected {expected:?} on the strip"
            );

            // `find` matches a whole text node exactly, not a substring
            // (Review 374 T2's own lesson) -- so the old wording's own
            // *whole* compound line is what must be checked absent, not a
            // bare "Record"/「記録」 fragment that is never its own node.
            let old_line = super::segments_label(
                &state,
                record_words,
                &[crate::placeholders::fill(
                    state.t("plain.activity.succeeded_count"),
                    &[("n", "1")],
                )],
            );
            assert!(
                ui.find(old_line.as_str()).is_err(),
                "({locale:?}) the old {old_line:?} must never appear on the strip"
            );
        }
    }

    /// Task 145 §4: `segments_label`'s own separator is the catalog's, not
    /// a literal `", "` -- the Japanese strip reads 「...: ...、...」 with
    /// one segment and with two.
    #[test]
    fn segments_label_joins_with_the_catalogs_own_separator_in_both_languages() {
        let en = AppState::new(AppConfig::default());
        let mut ja = AppState::new(AppConfig::default());
        ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);

        let one = vec!["5 succeeded".to_owned()];
        let two = vec!["5 succeeded".to_owned(), "1 failed".to_owned()];

        assert_eq!(
            super::segments_label(&en, "Get latest", &one),
            "Get latest: 5 succeeded"
        );
        assert_eq!(
            super::segments_label(&en, "Get latest", &two),
            "Get latest: 5 succeeded, 1 failed"
        );
        assert_eq!(
            super::segments_label(&ja, "最新を取得", &one),
            "最新を取得: 5 succeeded"
        );
        assert_eq!(
            super::segments_label(&ja, "最新を取得", &two),
            "最新を取得: 5 succeeded、1 failed"
        );
    }

    /// RFC-076 stage 3 §5: "Projects added: 1 / 2 / 12", exact in both
    /// languages — composed the same way stage 2's own search-step counts
    /// are (`add_project_modal::compose_count`), checked directly against
    /// it the same way `add_project_modal`'s own `composed_counts_are_
    /// exact_for_one_two_and_twelve_in_both_languages` already does.
    #[test]
    fn added_count_is_exact_for_one_two_and_twelve_in_both_languages() {
        let en = AppState::new(AppConfig::default());
        let mut ja = AppState::new(AppConfig::default());
        ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);

        let cases: &[(u64, &str, &str)] = &[
            (1, "Projects added: 1", "追加したプロジェクト: 1 件"),
            (2, "Projects added: 2", "追加したプロジェクト: 2 件"),
            (12, "Projects added: 12", "追加したプロジェクト: 12 件"),
        ];
        for &(n, expected_en, expected_ja) in cases {
            assert_eq!(
                crate::view::add_project_modal::compose_count(en.t("plain.undo.added_count"), n),
                expected_en
            );
            assert_eq!(
                crate::view::add_project_modal::compose_count(ja.t("plain.undo.added_count"), n),
                expected_ja
            );
        }
    }

    /// Task 144 §3: the removed-project snackbar sentence, whole, in both
    /// languages — the Japanese assembly put an ASCII "." right after the
    /// project's own name (`"{} {}."`, joined around a raw name).
    #[test]
    fn removed_sentence_is_one_whole_sentence_in_both_languages() {
        let en = AppState::new(AppConfig::default());
        assert_eq!(
            crate::placeholders::fill(en.t("plain.undo.removed"), &[("name", "billing-service")]),
            "Removed from the list: billing-service."
        );

        let mut ja = AppState::new(AppConfig::default());
        ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
        assert_eq!(
            crate::placeholders::fill(ja.t("plain.undo.removed"), &[("name", "billing-service")]),
            "一覧から削除しました：billing-service。"
        );
    }

    /// Task 144 §3: the activity strip's own count segments, whole, in
    /// both languages — the Japanese words had no counter (件) at all
    /// beside the raw number.
    #[test]
    fn count_segments_carry_a_japanese_counter() {
        let en = AppState::new(AppConfig::default());
        let mut ja = AppState::new(AppConfig::default());
        ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);

        let cases: &[(&str, &str, &str, &str)] = &[
            (
                "plain.activity.succeeded_count",
                "20",
                "20 done",
                "20 件完了",
            ),
            ("plain.activity.failed_count", "1", "1 failed", "1 件失敗"),
            (
                "plain.activity.skipped_count",
                "3",
                "3 skipped",
                "3 件スキップ",
            ),
        ];
        for &(key, n, expected_en, expected_ja) in cases {
            assert_eq!(
                crate::placeholders::fill(en.t(key), &[("n", n)]),
                expected_en
            );
            assert_eq!(
                crate::placeholders::fill(ja.t(key), &[("n", n)]),
                expected_ja
            );
        }
    }

    /// RFC-073 A8 follow-up §3 test 3: a Get latest run with five done
    /// projects and one skipped gives the strip its success tone and the
    /// all-set symbol -- `aggregate_badge` is `summarise_status`'s own
    /// badge field (`history.rs`), so the fix there carries through
    /// unchanged. Rendered in both languages, so a panic down either
    /// locale's path would still fail this test. **Seen failing first**
    /// against the pre-fix `summarise_status`, which gave this run
    /// `(Tone::Info, status_symbol::skipped())`.
    #[test]
    fn strip_badge_for_a_done_and_skipped_run_is_the_success_sign_in_both_languages() {
        use knotra_ui::widget::{Tone, status_symbol};

        fn done_and_skipped_log() -> OperationLog {
            let mut per_project: Vec<ProjectOperationResult> = (0..5)
                .map(|i| succeeded_project(&format!("p{i}")))
                .collect();
            per_project.push(ProjectOperationResult {
                project_id: ProjectId::new(),
                project_name: Some("p5".to_owned()),
                outcome: ProjectOperationOutcome::Skipped,
                success: true,
                skip_reason: Some("retry:needs_a_choice".to_owned()),
                commands_executed: Vec::new(),
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: None,
            });
            let now = jiff::Timestamp::now();
            OperationLog {
                result: OperationResult {
                    operation_id: OperationId::new(),
                    kind: OperationKind::Fetch,
                    started_at: now,
                    finished_at: now,
                    per_project,
                    rollback_attempted: false,
                    rollback_succeeded: None,
                },
                recovery_hints: Vec::new(),
            }
        }

        for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);

            let log = done_and_skipped_log();
            assert_eq!(
                super::super::history::aggregate_badge(&log.result),
                (Tone::Success, status_symbol::all_set()),
                "({locale:?}) a run with done and skipped projects must give the success sign"
            );

            state.activity.latest = LatestOpState::Completed {
                log,
                retry: RetryAvailability::NotApplicable,
            };
            let _ = crate::headless::simulator(
                super::view(&state).expect("Completed state always renders"),
                iced_test::core::Size::new(900.0, 200.0),
            );
        }
    }
}
