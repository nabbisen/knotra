//! 1. "Get latest safely" modal (Smart Pull) — RFC-037 Stage 5.
//!
//! Flow: Idle/Planning → Plan review → Running → Result
//! Plain wording at every step; technical detail behind "Show details".
//!
//! `modal_shell` replaced with `knotra_ui::widget::overlay::surface` — the
//! last of its five callers, so `mod.rs` deletes it in the same commit
//! (R6). `guided_button` call sites are untouched (D7/R12 — Stage 6
//! migrates them after `knotra-ui` grows a reason-carrying replacement).
//! Each phase's own footer content (`RetryPreparationFailed`,
//! `AwaitingConfirm`, `Done`) maps onto `surface()`'s `footer` parameter,
//! the same mapping Stages 2 and 4 used; phases with no completing action
//! (`Idle`/`Planning`, `RetryPreparing`, `FetchRunning`, `PullRunning`) pass
//! an empty `Space` instead.

use iced::{
    Alignment, Element, Length,
    widget::{Space, column, container, row, text},
};

use knotra_ui::widget::{
    SIGN_COLUMN_SPACING, SIGN_COLUMN_WIDTH, SMALL_BUTTON_HEIGHT, Tokens, body_badge_diameter,
    centered_button_label, current_or_control, ghost_control, list,
    overlay::{OverlayWidth, SurfaceSize, dialog_footer, surface},
    primary_control_maybe, status_badge,
};
use knotra_vcs::{
    ProjectId, model::operation::ProjectOperationOutcome, model::operation::SmartPullDisposition,
    model::operation::SmartPullPlan,
};

use crate::{
    message::{Message, SyncMessage},
    state::{
        AppState,
        dashboard::{badge_for_operation_outcome, badge_for_waiting},
    },
    view::command_copy_row::command_copy_row,
};

/// RFC-075 stage 3 §3, revised by the RFC-075 handoff "Get latest opens
/// with focus" §2 (K2): `ExecuteRequested` starts a change, so "Start" is
/// never the entry — but the plan's own disposition toggle is no better a
/// choice while the plan is shown, since the first dirty project's own
/// toggle is already the selected, disabled disposition, so focusing it
/// focuses nothing at all. The entry is Cancel, always, while the plan is
/// shown, whether or not it has a real choice in it; changing a choice does
/// not move focus away from the row the user just pressed.
/// `Idle`/`Planning`/`RetryPreparing`/`FetchRunning`/`PullRunning` have no
/// controls.
pub fn entry_id(state: &AppState) -> Option<iced::widget::Id> {
    use crate::state::sync::SyncPhase;

    let sync = &state.sync;
    match &sync.phase {
        SyncPhase::Idle
        | SyncPhase::Planning
        | SyncPhase::RetryPreparing
        | SyncPhase::FetchRunning { .. }
        | SyncPhase::PullRunning { .. } => None,
        SyncPhase::RetryPreparationFailed => {
            let retry_available = matches!(
                &state.activity.latest,
                crate::state::LatestOpState::Completed {
                    retry: crate::state::RetryAvailability::Available(
                        crate::state::ActivityRetryAction::ReviewSmartPull { .. },
                    ),
                    ..
                }
            );
            Some(if retry_available {
                crate::view::ids::smart_pull::review_retry()
            } else {
                crate::view::ids::smart_pull::retry_failed_close()
            })
        }
        SyncPhase::AwaitingConfirm(_) => Some(crate::view::ids::smart_pull::cancel()),
        SyncPhase::Done(_) => Some(crate::view::ids::smart_pull::done_close()),
    }
}

pub fn pull_modal(state: &AppState) -> Element<'_, Message> {
    use crate::state::sync::SyncPhase;

    let tokens = &state.theme.tokens;
    let sync = &state.sync;

    let (inner, footer): (Element<'_, Message>, Element<'_, Message>) = match &sync.phase {
        // ── Step 0: Planning (computing the plan) ────────────────────────
        SyncPhase::Idle | SyncPhase::Planning => (
            column![
                text(state.t("plain.get_latest.preparing"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
                // RFC-071 Amendment A3 D14: read to understand — `body`.
                text(state.t("plain.get_latest.preparing_hint"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
            ]
            .spacing(8)
            .into(),
            Space::new().into(),
        ),

        SyncPhase::RetryPreparing => (
            column![
                text(state.t("plain.activity.retry_preparing"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
                // RFC-071 Amendment A3 D14: read to understand — `body`.
                text(state.t("plain.get_latest.preparing_hint"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
            ]
            .spacing(8)
            .into(),
            Space::new().into(),
        ),

        SyncPhase::RetryPreparationFailed => {
            // R1: `retry_message` is `None` whenever `state.activity.latest`
            // (the app's one global "last operation" tracker) no longer
            // names this dialog's own retry — e.g. a different operation
            // completed and overwrote it while this dialog stayed open.
            // Silently disabling "Review retry" with nothing beside it
            // would leave the user with no way to tell a transient state
            // mismatch from a broken button, so every `None` path gets its
            // own reason too: `Unavailable`'s own i18n key when the tracker
            // says exactly why, `plain.activity.none_available` (the same
            // text `RetryUnavailableReason::NoEligibleTargets` already
            // uses) for every other shape the tracker can be in right now.
            let (retry_message, retry_reason) = match &state.activity.latest {
                crate::state::LatestOpState::Completed {
                    log,
                    retry:
                        crate::state::RetryAvailability::Available(
                            crate::state::ActivityRetryAction::ReviewSmartPull { .. },
                        ),
                } => (
                    Some(Message::Activity(
                        crate::message::ActivityMessage::RetryRequested {
                            source_operation_id: log.result.operation_id,
                        },
                    )),
                    None,
                ),
                crate::state::LatestOpState::Completed {
                    retry: crate::state::RetryAvailability::Unavailable(reason),
                    ..
                } => (None, Some(state.t(reason.i18n_key()))),
                _ => (None, Some(state.t("plain.activity.none_available"))),
            };
            // RFC-033 Amendment A1: Close is this dialog's Cancel-by-
            // another-name; it and the one Primary ("Review retry") sit
            // together on the right, Close first — `[Close] [Review
            // retry]`, the handoff's own example.
            // R3: the bare button — its reason goes to `dialog_footer`'s
            // own parameter.
            let footer = dialog_footer(
                tokens,
                vec![],
                ghost_control(
                    tokens,
                    state.t("action.close"),
                    Message::Sync(SyncMessage::ModalClosed),
                    crate::view::ids::smart_pull::retry_failed_close(),
                ),
                Some(primary_control_maybe(
                    tokens,
                    state.t("plain.activity.review_retry"),
                    retry_message,
                    crate::view::ids::smart_pull::review_retry(),
                )),
                retry_reason,
            );

            (
                column![
                    text(state.t("plain.activity.retry_prepare_failed"))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens))
                ]
                .into(),
                footer,
            )
        }

        // ── Step 1: Review the plan ───────────────────────────────────────
        SyncPhase::AwaitingConfirm(plan) => {
            let mut rows: Vec<Element<'_, Message>> = Vec::new();

            // Header row. RFC-071 Amendment A3 D14: column headers are field
            // labels for the plan's own list content — `body`, matching the
            // cells they head. RFC-071 D8a: kept outside `list(...)` below
            // — a column heading, not a list item, the same reasoning that
            // keeps the dashboard's section header out of its own row-list.
            let header_row: Element<'_, Message> = row![
                text(state.t("plain.project"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens))
                    .width(Length::FillPortion(3)),
                text(state.t("plain.what_will_happen"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens))
                    .width(Length::FillPortion(2)),
            ]
            .spacing(8)
            .into();

            for entry in &plan.entries {
                let (action_label, note) = disposition_plain(
                    state,
                    entry.disposition.clone(),
                    entry.is_dirty,
                    entry.has_conflict,
                    entry.skip_reason.as_ref().map(|reason| reason.i18n_key()),
                    state.sync.has_updates_known(&entry.project_id),
                );

                // Disposition override buttons for dirty (non-conflicted) projects
                let action_cell: Element<'_, Message> =
                    if entry.is_dirty && !entry.has_conflict && entry.skip_reason.is_none() {
                        let curr = &entry.disposition;
                        row![
                            pick_disposition_btn(
                                tokens,
                                &entry.project_id,
                                SmartPullDisposition::FetchOnly,
                                state.t("plain.get_latest.check_only"),
                                curr == &SmartPullDisposition::FetchOnly,
                                crate::view::ids::smart_pull::check_only(&entry.project_id),
                            ),
                            pick_disposition_btn(
                                tokens,
                                &entry.project_id,
                                SmartPullDisposition::StashAndPull,
                                state.t("plain.get_latest.get_anyway"),
                                curr == &SmartPullDisposition::StashAndPull,
                                crate::view::ids::smart_pull::get_anyway(&entry.project_id),
                            ),
                        ]
                        .spacing(4)
                        .into()
                    } else {
                        text(action_label)
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens))
                            .width(Length::FillPortion(2))
                            .into()
                    };

                let mut entry_col = column![
                    row![
                        text(&entry.project_name)
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens))
                            .width(Length::FillPortion(3)),
                        action_cell,
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(2);
                if !note.is_empty() {
                    // A note gets its own line, spanning the row's
                    // full width (not squeezed into a narrow column) —
                    // Japanese has no spaces to break at, so a narrow
                    // column broke mid-word. Aligned with the project name
                    // above it by construction: both start at this column's
                    // own left edge.
                    // RFC-071 Amendment A3 D14: the row's own note/reason —
                    // `body`, matching the rest of the row.
                    entry_col = entry_col.push(
                        text(note)
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens))
                            .width(Length::Fill),
                    );
                }
                rows.push(entry_col.into());
            }

            for exclusion in &sync.retry_exclusions {
                let name = state
                    .workspace
                    .as_ref()
                    .and_then(|workspace| {
                        workspace
                            .projects
                            .iter()
                            .find(|project| project.id == exclusion.project_id)
                    })
                    .map(|project| project.name.as_str())
                    .unwrap_or_else(|| state.t("plain.project"));
                rows.push(
                    column![
                        row![
                            text(name)
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens))
                                .width(Length::FillPortion(3)),
                            text(state.t("plain.result.skipped"))
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens))
                                .width(Length::FillPortion(2)),
                        ]
                        .spacing(8),
                        // The reason gets its own line, same as a
                        // plan entry's note above.
                        // RFC-071 Amendment A3 D14: a reason — `body`.
                        text(state.t(exclusion.reason.i18n_key()))
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens))
                            .width(Length::Fill),
                    ]
                    .spacing(2)
                    .into(),
                );
            }

            let has_work = plan
                .entries
                .iter()
                .any(|e| !matches!(e.disposition, SmartPullDisposition::Excluded));
            let can_start = has_work && !state.operation_interlock.is_busy();

            // RFC-074 Stage 1 "Decided": every project here was chosen
            // (this is a plan, not an empty selection) — `plain.disabled.
            // choose_one` ("Choose at least one project.") would be wrong,
            // so the all-skipped case gets its own reason.
            let start_reason = if can_start {
                None
            } else if state.operation_interlock.is_busy() {
                Some(state.t("plain.activity.busy"))
            } else {
                Some(state.t("plain.get_latest.all_skipped"))
            };

            let start_on_press = can_start.then_some(Message::Sync(SyncMessage::ExecuteRequested));
            // R3: the bare button — its reason goes to `dialog_footer`'s
            // own parameter, so it never makes `start` alone taller than
            // Cancel.
            let start = primary_control_maybe(
                tokens,
                state.t("plain.get_latest.start"),
                start_on_press,
                crate::view::ids::smart_pull::start(),
            );
            // RFC-033 Amendment A1: Cancel (`ghost`) and the one Primary
            // (`start`) sit together on the right, Cancel first.
            let footer = dialog_footer(
                tokens,
                vec![],
                ghost_control(
                    tokens,
                    state.t("action.cancel"),
                    Message::Sync(SyncMessage::Cancelled),
                    crate::view::ids::smart_pull::cancel(),
                ),
                Some(start),
                start_reason,
            );

            // No inner `scrollable` around the plan list (unlike the
            // pre-migration `.height(Length::Fixed(240.0))` box) —
            // `surface()`'s own body scrollable now covers the whole body,
            // same reasoning as Stages 2-4.
            (
                column![
                    text(state.t("plain.get_latest.review_heading"))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                    // RFC-074 Stage 1 D2: how many projects, and which,
                    // before "Start".
                    plan_summary_line(state, tokens, plan),
                    header_row,
                    // RFC-071 D8a: the plan's own entries are a list of
                    // items — one border line between adjacent entries.
                    list(tokens, rows),
                ]
                .spacing(12)
                .into(),
                footer,
            )
        }

        // ── Step 2: In progress ───────────────────────────────────────────
        SyncPhase::FetchRunning { done, total, .. } => {
            let done_str = crate::placeholders::group_thousands(*done as u64);
            let total_str = crate::placeholders::group_thousands(*total as u64);
            let progress_text = crate::placeholders::fill(
                state.t("plain.get_latest.fetch_progress"),
                &[
                    ("working", state.t("plain.get_latest.working")),
                    ("done", done_str.as_str()),
                    ("total", total_str.as_str()),
                ],
            );
            (
                column![
                    text(progress_text)
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                ]
                .spacing(8)
                .into(),
                Space::new().into(),
            )
        }

        SyncPhase::PullRunning {
            completed, plan, ..
        } => {
            let total = plan.entries.len();
            let done = completed.len();
            let mut result_rows: Vec<Element<'_, Message>> = completed
                .iter()
                .map(|p| {
                    // RFC-073 D9: `status_badge`, not a plain-text glyph.
                    let (tone, glyph) = badge_for_operation_outcome(p.result.effective_outcome());
                    let msg = match p.result.effective_outcome() {
                        ProjectOperationOutcome::Succeeded => state.t("plain.result.done"),
                        ProjectOperationOutcome::Failed => state.t("plain.result.failed"),
                        ProjectOperationOutcome::Skipped => state.t("plain.result.skipped"),
                    };
                    row![
                        container(status_badge(
                            tokens,
                            tone,
                            &glyph,
                            body_badge_diameter(tokens)
                        ))
                        .width(SIGN_COLUMN_WIDTH),
                        text(&p.project_name)
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens))
                            .width(Length::FillPortion(2)),
                        text(msg)
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens))
                            .width(Length::FillPortion(2)),
                    ]
                    .spacing(SIGN_COLUMN_SPACING)
                    .into()
                })
                .collect();

            // Waiting rows for not-yet-started projects. RFC-089 D6:
            // `status_badge`, not a typed "○", matching the done rows above.
            for entry in plan.entries.iter().skip(done) {
                let (waiting_tone, waiting_glyph) = badge_for_waiting();
                result_rows.push(
                    row![
                        container(status_badge(
                            tokens,
                            waiting_tone,
                            &waiting_glyph,
                            body_badge_diameter(tokens)
                        ))
                        .width(SIGN_COLUMN_WIDTH),
                        text(&entry.project_name)
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens))
                            .width(Length::FillPortion(2)),
                        // RFC-071 Amendment A3 D14: a status word, same
                        // column the above rows' own status (`body`) uses.
                        text(state.t("plain.waiting"))
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens))
                            .width(Length::FillPortion(2)),
                    ]
                    .spacing(SIGN_COLUMN_SPACING)
                    .into(),
                );
            }

            let done_str = crate::placeholders::group_thousands(done as u64);
            let total_str = crate::placeholders::group_thousands(total as u64);
            let progress_label = crate::placeholders::fill(
                state.t("plain.get_latest.progress_of_total"),
                &[("done", done_str.as_str()), ("total", total_str.as_str())],
            );
            // No inner `scrollable` here either — this phase has no footer
            // to justify the removal via Stage 4's "footer moved outside
            // the scroll region" argument, but the more basic reason still
            // applies unchanged: `surface()` provides exactly one bounded
            // scrollable for the whole body, and a second one nested inside
            // it would be the same redundant-scroll-region anti-pattern
            // Stage 2 first identified.
            (
                column![
                    text(state.t("plain.get_latest.working"))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                    // RFC-071 Amendment A3 D14: a progress status — `body`.
                    text(progress_label)
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                    // RFC-071 D8a: each project's own progress row, listed.
                    list(tokens, result_rows),
                ]
                .spacing(12)
                .into(),
                Space::new().into(),
            )
        }

        // ── Step 3: Result ────────────────────────────────────────────────
        SyncPhase::Done(result) => pull_result_view(tokens, state, result),
    };

    // R2/§2: gated on `PullRunning` only, unchanged from before this
    // migration. `FetchRunning` (the read-only phase) stays closable —
    // adding it to this guard would silently diverge from both the Escape
    // path (`focus_ops.rs`'s `smart_pull_is_running`) and the close
    // handler (`sync.rs`), which both already gate on `PullRunning` alone.
    let close_msg = if matches!(sync.phase, SyncPhase::PullRunning { .. }) {
        None
    } else {
        Some(Message::Sync(SyncMessage::ModalClosed))
    };

    // RFC-075 stage 3 §2: every dirty entry's pair of disposition toggles
    // self-disables the one just pressed while re-enabling its sibling —
    // both of a pair join `reserved` so focus keeps the row rather than
    // jumping to a neighbour (A2 §3).
    let reserved: Vec<iced::widget::Id> = match &sync.phase {
        SyncPhase::AwaitingConfirm(plan) => plan
            .entries
            .iter()
            .filter(|e| e.is_dirty && !e.has_conflict && e.skip_reason.is_none())
            .flat_map(|e| {
                [
                    crate::view::ids::smart_pull::check_only(&e.project_id),
                    crate::view::ids::smart_pull::get_anyway(&e.project_id),
                ]
            })
            .collect(),
        _ => Vec::new(),
    };

    knotra_ui::widget::focus_by_id_window(
        surface(
            tokens,
            SurfaceSize {
                width: OverlayWidth::Large.resolve(state.window_width),
                window_height: state.window_height,
            },
            state.t("plain.get_latest"),
            close_msg,
            crate::view::ids::smart_pull::close(),
            inner,
            footer,
        ),
        &reserved,
    )
}

/// The "Get latest safely" result step's own summary
/// sentence, split out as a plain-string function (no `Element`) so a
/// test can assert the whole sentence directly, the same way
/// `history::unreadable_count_message`/`overlays::changelog::
/// changelog_summary_text` already do for their own sentences.
pub(crate) fn pull_result_summary_text(
    state: &AppState,
    ok: usize,
    fail: usize,
    skipped: usize,
) -> String {
    if fail == 0 && skipped == 0 {
        let n = crate::placeholders::group_thousands(ok as u64);
        let template = state.t(if ok == 1 {
            "plain.get_latest.summary_all_done_singular"
        } else {
            "plain.get_latest.summary_all_done_plural"
        });
        crate::placeholders::fill(template, &[("n", n.as_str())])
    } else if fail == 0 {
        let done = crate::placeholders::group_thousands(ok as u64);
        let skipped_n = crate::placeholders::group_thousands(skipped as u64);
        crate::placeholders::fill(
            state.t("plain.get_latest.summary_done_skipped"),
            &[("done", done.as_str()), ("skipped", skipped_n.as_str())],
        )
    } else {
        let done = crate::placeholders::group_thousands(ok as u64);
        let failed = crate::placeholders::group_thousands(fail as u64);
        let skipped_n = crate::placeholders::group_thousands(skipped as u64);
        let template = state.t(if fail == 1 {
            "plain.get_latest.summary_done_failed_skipped_singular"
        } else {
            "plain.get_latest.summary_done_failed_skipped_plural"
        });
        crate::placeholders::fill(
            template,
            &[
                ("done", done.as_str()),
                ("failed", failed.as_str()),
                ("skipped", skipped_n.as_str()),
            ],
        )
    }
}

/// Render the result step for Get latest safely.
fn pull_result_view<'a>(
    tokens: &Tokens,
    state: &'a AppState,
    result: &'a crate::state::sync::SyncResult,
) -> (Element<'a, Message>, Element<'a, Message>) {
    let ok = result.success_count();
    let fail = result.fail_count();
    let skipped = result.skipped_count();

    let summary = pull_result_summary_text(state, ok, fail, skipped);

    let body_text = if fail == 0 {
        state.t("plain.no_next_step")
    } else {
        state.t("plain.get_latest.review_help_rows")
    };

    // Per-project result rows
    let rows: Vec<Element<'_, Message>> = result
        .per_project
        .iter()
        .map(|pp| {
            // RFC-073 D9: `status_badge`, not a plain-text glyph.
            let (tone, glyph) = badge_for_operation_outcome(pp.outcome.clone());
            let msg = match pp.outcome {
                ProjectOperationOutcome::Succeeded => state.t("plain.result.done"),
                // RFC-073 A8 handoff Amendment A4 §1: this
                // arm read `plain.needs_help` ("Needs help") — D19 forbids
                // a result word doubling as a status word, and the running
                // phase above already calls this same project "Failed"
                // (`plain.result.failed`), so the word must not change when
                // the run ends.
                ProjectOperationOutcome::Failed => state.t("plain.result.failed"),
                ProjectOperationOutcome::Skipped =>
                // RFC-046 A1/D6/R10: map a persisted code through the
                // catalog rather than rendering it raw — this overlay
                // was showing `retry:not_in_active_workspace` verbatim
                // beside a translated sentence from another writer
                // before this fix. `None` (no reason recorded) keeps
                // its own, unrelated fallback below.
                {
                    pp.skip_reason
                        .as_deref()
                        .map(|reason| crate::view::skip_reason_display(state, reason))
                        .unwrap_or(state.t("plain.result.skipped"))
                }
            };

            let mut row_col = column![
                row![
                    container(status_badge(
                        tokens,
                        tone,
                        &glyph,
                        body_badge_diameter(tokens)
                    ))
                    .width(SIGN_COLUMN_WIDTH),
                    text(&pp.project_name)
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens))
                        .width(Length::FillPortion(2)),
                    text(msg)
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens))
                        .width(Length::FillPortion(2)),
                ]
                .spacing(SIGN_COLUMN_SPACING),
            ]
            .spacing(4);

            // RFC-081 D3/D5: the step's own sentence, through the
            // catalog — never `hint.situation` itself (Copy log only).
            // Shown always, never gated behind "Show details" — the
            // step itself must not need a second click. `situation_kind`
            // is `None` only for a pre-0.38.0 History entry (S6).
            // Amendment A1 §2: every continuation row below shares
            // `SIGN_COLUMN_SPACING`, not only `SIGN_COLUMN_WIDTH` — one
            // of these rows used to have none at all, so its own text
            // started flush against the icon column instead of level
            // with the name above it.
            if let Some(hint) = &pp.recovery_hint
                && let Some(kind) = hint.situation_kind
            {
                row_col = row_col.push(
                    row![
                        Space::new().width(SIGN_COLUMN_WIDTH),
                        text(crate::view::situation_sentence(state, kind, None))
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
                    ]
                    .spacing(SIGN_COLUMN_SPACING),
                );
            }
            if let Some(hint) = &pp.recovery_hint {
                for (cmd_index, cmd) in hint.suggested_commands.iter().enumerate() {
                    row_col = row_col.push(
                        row![
                            Space::new().width(SIGN_COLUMN_WIDTH),
                            command_copy_row(
                                state,
                                tokens,
                                cmd.clone(),
                                crate::view::ids::smart_pull::copy_command(
                                    &hint.project_id,
                                    cmd_index,
                                ),
                            ),
                        ]
                        .spacing(SIGN_COLUMN_SPACING),
                    );
                }
            }

            // RFC-081 Amendment A2 §3: the tool's own
            // message — Git's or Jujutsu's own `stderr`, or knotra's own
            // developer English fallback — is evidence, drawn only while
            // "Show details" is open, under the step above. D3's own
            // "the reason is in the details" sentences are only true
            // once this moved here: before Amendment A2, this text sat
            // above the step with details closed, so the reason was
            // visible before the step that names it, and a Japanese
            // screen could show raw English from Git with no toggle to
            // hide it.
            if pp.outcome == ProjectOperationOutcome::Failed
                && state.show_op_details
                && let Some(reason) =
                    crate::view::reason_line(&pp.stderr, pp.error_message.as_deref())
            {
                row_col = row_col.push(
                    row![
                        Space::new().width(SIGN_COLUMN_WIDTH),
                        text(reason)
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
                    ]
                    .spacing(SIGN_COLUMN_SPACING),
                );
            }

            // Show the raw executed commands under "Show details" if
            // failed. RFC-071 Amendment A3 D14: moved to `body` — this
            // is diagnostic text a user opened "Show details" to read in
            // order to understand the failure, not the incidental
            // metadata (a timestamp, a count, a keyboard hint) D14
            // reserves `body_small` for.
            if pp.outcome == ProjectOperationOutcome::Failed
                && !pp.commands_executed.is_empty()
                && state.show_op_details
            {
                for cmd in &pp.commands_executed {
                    row_col = row_col.push(
                        row![
                            Space::new().width(SIGN_COLUMN_WIDTH),
                            text(cmd.clone())
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens)),
                        ]
                        .spacing(SIGN_COLUMN_SPACING),
                    );
                }
            }

            row_col.into()
        })
        .collect();

    let details_label = if state.show_op_details {
        state.t("plain.hide_details")
    } else {
        state.t("plain.show_details")
    };

    // RFC-033 Amendment A1: "Show details" is another action, on the
    // left; this dialog only reports now, so Close sits alone on the
    // right.
    let footer = dialog_footer(
        tokens,
        vec![ghost_control(
            tokens,
            details_label,
            Message::ToggleOpDetails,
            crate::view::ids::smart_pull::show_details(),
        )],
        ghost_control(
            tokens,
            state.t("action.close"),
            Message::Sync(SyncMessage::ModalClosed),
            crate::view::ids::smart_pull::done_close(),
        ),
        None,
        None,
    );

    // No inner `scrollable` around the row list — same reasoning as
    // `AwaitingConfirm` above.
    let body = column![
        text(summary).size(snora::design::style::text::title_size(tokens)),
        text(body_text)
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens)),
        // RFC-071 D8a: the results are a list of items.
        list(tokens, rows),
    ]
    .spacing(12);

    (body.into(), footer)
}

/// Small inline toggle control for disposition choice in the plan view —
/// a real snora control (RFC-075 stage 3 §2), its own Tab stop, so focus
/// follows the row it belongs to even as the plan's own rows move (§7's
/// own test). The already-selected disposition has no press (there is
/// nothing to change to) and so is briefly not a Tab stop, same as every
/// other self-disabling control (A2 §3) — its own call site puts both of
/// a dirty entry's ids in the window's `reserved` list for exactly this,
/// since pressing one disables itself and re-enables the other.
/// [`current_or_control`]'s own doc comment gives the "you are here" style
/// reasoning.
fn pick_disposition_btn<'a>(
    tokens: &Tokens,
    project_id: &ProjectId,
    disposition: SmartPullDisposition,
    label: &'a str,
    selected: bool,
    id: iced::widget::Id,
) -> Element<'a, Message> {
    let t = tokens.clone();
    let msg = (!selected).then_some(Message::Sync(SyncMessage::DispositionChanged(
        project_id.clone(),
        disposition,
    )));
    // RFC-071 Amendment A3 D14: a button label — `body`.
    snora::design::control(
        tokens,
        centered_button_label(
            text(label)
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
        ),
    )
    .height(SMALL_BUTTON_HEIGHT)
    .padding([0.0, 10.0])
    .id(id)
    .on_press_maybe(msg)
    .style(move |_theme, status| current_or_control(selected, &t, status))
    .into()
}

/// Each disposition's own name and count, as `"<name>: <n>"`, in order,
/// with a zero count left out — the text content of [`plan_summary_line`]
/// before it is split into one chip per segment. Built from `plan.entries`
/// — the same source the rows themselves iterate — so it can never
/// disagree with them.
///
/// RFC-074 Amendment A2 D7: the "Get latest" count is no longer
/// `plan.pull_count()` alone — that also counts a `Pull` entry with no
/// updates known yet, which now reads "Check, then get anything new" and
/// is counted there instead. `StashAndPull` ("Get latest anyway", the
/// user's own choice) stays in "Get latest" regardless of updates known,
/// unchanged from before this amendment. The four counts partition
/// `plan.entries` exactly, so they always sum to the number of rows.
///
/// RFC-074 Stage 3 §0: the skipped count's own name is
/// `plain.get_latest.action_skip` ("Skip"), the same word the row's own
/// action cell shows (`disposition_plain`, below) — **not**
/// `plain.result.skipped` ("Skipped"), which stage 1 used by
/// mistake. That key belongs to the *result* view (`pull_result_view`,
/// Step 3: "what was done"), a different phase with a different
/// grammatical tense; reusing it here read "Get latest: 7 · Skipped: 13"
/// beside rows that each say "Skip" — two words for the same count in one
/// window, caught reading a real capture (English only;
/// both are 「スキップ」 in Japanese, which is why stage 1's own Japanese
/// capture did not show it).
pub(crate) fn plan_summary_segments(state: &AppState, plan: &SmartPullPlan) -> Vec<String> {
    let get_latest_count = plan
        .entries
        .iter()
        .filter(|e| {
            e.disposition == SmartPullDisposition::StashAndPull
                || (e.disposition == SmartPullDisposition::Pull
                    && state.sync.has_updates_known(&e.project_id))
        })
        .count();
    let check_then_get_count = plan
        .entries
        .iter()
        .filter(|e| {
            e.disposition == SmartPullDisposition::Pull
                && !state.sync.has_updates_known(&e.project_id)
        })
        .count();

    let counts = [
        (state.t("plain.get_latest.action_get"), get_latest_count),
        (
            state.t("plain.get_latest.action_check_then_get"),
            check_then_get_count,
        ),
        (
            state.t("plain.get_latest.action_check"),
            plan.fetch_only_count(),
        ),
        (
            state.t("plain.get_latest.action_skip"),
            plan.excluded_count(),
        ),
    ];

    counts
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .map(|(name, count)| format!("{name}: {count}"))
        .collect()
}

/// RFC-074 Stage 1 D2: one line above the plan's rows, counting each
/// disposition by its own existing name (`plain.get_latest.action_get`,
/// `.action_check`, `.action_skip` — the same names each row's own action
/// cell already shows, not a fourth vocabulary).
///
/// **Never wraps inside a name.** First tried as a single flowing
/// `text()` (the same shape `changelog.rs`'s own `changelog_summary_text`
/// joins with " · "), with each name's own spaces made non-breaking
/// (`\u{a0}`) to keep "Only check for updates" together. That works for
/// English, but Japanese's three names have no spaces at all — cosmic
/// text's own CJK line-breaking allows a break between *any* two
/// characters there, so a narrow window still split a name like
/// "更新の確認のみ" mid-word (confirmed directly: a forced-narrow render
/// broke it after its 5th character). The fix used here is the one the
/// toolbar's own filter chips already use for the identical problem
/// (`toolbar.rs`'s `chips` row, `chip::filter_control`): each segment is
/// its own `text()` with `Wrapping::None` — unbreakable regardless of
/// script — joined in a `row(...).wrap()`, so the *row* wraps between
/// segments while no single segment ever wraps internally. The
/// separator is folded into each segment after the first (`"· {segment}"`),
/// so a wrap never isolates a lone `·` on its own line either.
fn plan_summary_line<'a>(
    state: &'a AppState,
    tokens: &Tokens,
    plan: &SmartPullPlan,
) -> Element<'a, Message> {
    let size = snora::design::style::text::body_size(tokens);
    let line_height = snora::design::style::text::body_line_height(tokens);

    let children: Vec<Element<'_, Message>> = plan_summary_segments(state, plan)
        .into_iter()
        .enumerate()
        .map(|(i, segment)| {
            let content = if i == 0 {
                segment
            } else {
                format!("· {segment}")
            };
            text(content)
                .size(size)
                .line_height(line_height)
                .wrapping(iced::advanced::text::Wrapping::None)
                .into()
        })
        .collect();

    row(children).spacing(4).wrap().into()
}

/// Map a `SmartPullDisposition` to plain-language action label + contextual note.
///
/// RFC-074 Amendment A2 D7: a `Pull` entry reads "Get latest" when updates
/// are known (`has_updates_known`), or "Check, then get anything new" when
/// none are known yet — the run is identical either way, only the words
/// change.
fn disposition_plain(
    state: &AppState,
    d: SmartPullDisposition,
    is_dirty: bool,
    has_conflict: bool,
    skip_reason_key: Option<&'static str>,
    has_updates_known: bool,
) -> (&'static str, &'static str) {
    match d {
        SmartPullDisposition::Pull => {
            let label = if has_updates_known {
                state.t("plain.get_latest.action_get")
            } else {
                state.t("plain.get_latest.action_check_then_get")
            };
            (label, "")
        }
        SmartPullDisposition::FetchOnly => (
            state.t("plain.get_latest.action_check"),
            if is_dirty {
                state.t("plain.get_latest.note_uncommitted")
            } else {
                ""
            },
        ),
        SmartPullDisposition::StashAndPull => (
            state.t("plain.get_latest.action_get_anyway"),
            state.t("plain.get_latest.note_save_restore"),
        ),
        SmartPullDisposition::Excluded => (
            state.t("plain.get_latest.action_skip"),
            if let Some(key) = skip_reason_key {
                state.t(key)
            } else if has_conflict {
                state.t("plain.get_latest.note_needs_choice")
            } else {
                ""
            },
        ),
    }
}

#[cfg(test)]
mod tests;
