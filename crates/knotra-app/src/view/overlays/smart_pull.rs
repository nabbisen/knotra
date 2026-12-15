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
    SMALL_BUTTON_HEIGHT, Tokens, body_badge_diameter, centered_button_label, current_or_control,
    ghost_control, list,
    overlay::{OverlayWidth, SurfaceSize, dialog_footer, surface},
    primary_control_maybe, status_badge,
};
use knotra_vcs::{
    ProjectId, model::operation::ProjectOperationOutcome, model::operation::SmartPullDisposition,
    model::operation::SmartPullPlan,
};

use crate::{
    message::{Message, SyncMessage},
    state::{AppState, dashboard::badge_for_operation_outcome},
    view::command_copy_row::command_copy_row,
};

/// RFC-075 stage 3 §3: Get latest safely's own entry per phase.
/// `ExecuteRequested` starts a change, so "Start" is never the entry — the
/// first dirty project's own disposition choice stands in for it, falling
/// back to Cancel when there is none. `Idle`/`Planning`/`RetryPreparing`/
/// `FetchRunning`/`PullRunning` have no controls.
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
        SyncPhase::AwaitingConfirm(plan) => {
            let first_choice = plan
                .entries
                .iter()
                .enumerate()
                .find(|(_, e)| e.is_dirty && !e.has_conflict && e.skip_reason.is_none())
                .map(|(i, _)| crate::view::ids::smart_pull::check_only(i));
            Some(first_choice.unwrap_or_else(crate::view::ids::smart_pull::cancel))
        }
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

            for (i, entry) in plan.entries.iter().enumerate() {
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
                                crate::view::ids::smart_pull::check_only(i),
                            ),
                            pick_disposition_btn(
                                tokens,
                                &entry.project_id,
                                SmartPullDisposition::StashAndPull,
                                state.t("plain.get_latest.get_anyway"),
                                curr == &SmartPullDisposition::StashAndPull,
                                crate::view::ids::smart_pull::get_anyway(i),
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
                    // Task 118: a note gets its own line, spanning the row's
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
                        // Task 118: the reason gets its own line, same as a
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
            // same reasoning as Stages 2-4 (review `132` §4).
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
                        .width(Length::Fixed(20.0)),
                        text(&p.project_name)
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens))
                            .width(Length::FillPortion(2)),
                        text(msg)
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens))
                            .width(Length::FillPortion(2)),
                    ]
                    .spacing(8)
                    .into()
                })
                .collect();

            // Waiting rows for not-yet-started projects
            for entry in plan.entries.iter().skip(done) {
                result_rows.push(
                    row![
                        text("○")
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens))
                            .width(Length::Fixed(20.0)),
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
                    .spacing(8)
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
            .enumerate()
            .filter(|(_, e)| e.is_dirty && !e.has_conflict && e.skip_reason.is_none())
            .flat_map(|(i, _)| {
                [
                    crate::view::ids::smart_pull::check_only(i),
                    crate::view::ids::smart_pull::get_anyway(i),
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

/// Task 144 §3: the "Get latest safely" result step's own summary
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
                // RFC-073 A8 handoff Amendment A4 §1 (Review 373 S1): this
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
                    .width(Length::Fixed(20.0)),
                    text(&pp.project_name)
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens))
                        .width(Length::FillPortion(2)),
                    text(msg)
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens))
                        .width(Length::FillPortion(2)),
                ]
                .spacing(8),
            ]
            .spacing(4);

            // RFC-081 D3/D5: the step's own sentence, through the
            // catalog — never `hint.situation` itself (Copy log only).
            // Shown always, never gated behind "Show details" — the
            // step itself must not need a second click. `situation_kind`
            // is `None` only for a pre-0.38.0 History entry (S6).
            if let Some(hint) = &pp.recovery_hint
                && let Some(kind) = hint.situation_kind
            {
                row_col = row_col.push(row![
                    Space::new().width(Length::Fixed(20.0)),
                    text(crate::view::situation_sentence(state, kind, None))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                ]);
            }
            if let Some(hint) = &pp.recovery_hint {
                for (cmd_index, cmd) in hint.suggested_commands.iter().enumerate() {
                    row_col =
                        row_col.push(row![
                            Space::new().width(Length::Fixed(20.0)),
                            command_copy_row(
                                state,
                                tokens,
                                cmd,
                                crate::view::ids::smart_pull::copy_command(
                                    &hint.project_id,
                                    cmd_index,
                                ),
                            ),
                        ]);
                }
            }

            // RFC-081 Amendment A2 §3 (Review 385 F2): the tool's own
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
                row_col = row_col.push(row![
                    Space::new().width(Length::Fixed(20.0)),
                    text(reason)
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                ]);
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
                        text(format!("  {}", cmd))
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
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
/// RFC-074 Stage 3 §0 (Review 317 F1): the skipped count's own name is
/// `plain.get_latest.action_skip` ("Skip"), the same word the row's own
/// action cell shows (`disposition_plain`, below) — **not**
/// `plain.result.skipped` ("Skipped"), which stage 1 used by
/// mistake. That key belongs to the *result* view (`pull_result_view`,
/// Step 3: "what was done"), a different phase with a different
/// grammatical tense; reusing it here read "Get latest: 7 · Skipped: 13"
/// beside rows that each say "Skip" — two words for the same count in one
/// window, caught by Review 317 reading a real capture (English only;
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
mod tests {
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

    /// Handoff §1/§3 row 1: "the counts always equal the rows", built from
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

    /// Handoff §3 row 2: a count of zero is left out entirely, not shown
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

    /// Handoff §1: "Changing a row's choice updates the line at once" —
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

    /// Handoff §1: never wraps inside a name. Each segment renders as its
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
        let mut ui = crate::headless::simulator(
            plan_summary_line(&state, tokens, &p),
            iced_test::core::Size::new(900.0, 200.0),
        );
        assert!(ui.find("Get latest: 1").is_ok());
        assert!(ui.find("· Only check for updates: 1").is_ok());
    }

    /// Handoff §1 "Decided": the all-skipped reason, read from the real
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

            let mut ui = crate::headless::simulator(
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
        let mut ui = crate::headless::simulator(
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

    /// Task 144 §3: `smart_pull.rs:453`'s progress label was hard-coded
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

    /// Task 144 §4 (guard finding beyond §2's own enumeration): the fetch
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

    /// Task 144 §3: the result step's own whole summary sentence, in both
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

    /// RFC-073 A8 handoff Amendment A4 §1 (Review 373 S1/§4): the D19 test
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
                let mut ui = crate::headless::simulator(pull_modal(&state), size);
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
    fn a_failed_project_s_step_is_always_shown_the_reason_only_with_details_open_in_both_languages()
    {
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
            let mut ui = crate::headless::simulator(pull_modal(&state), size);

            // RFC-081 Amendment A2 §3 (Review 385 F2): the tool's own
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
            // (after the step, per Amendment A2 §3), and the raw
            // executed command also appears.
            let mut open_state = failed_with_a_step_state(locale);
            open_state.show_op_details = true;
            let mut ui = crate::headless::simulator(pull_modal(&open_state), size);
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
                ui.find("  git merge --ff-only @{u}").is_ok(),
                "({locale:?}) the raw executed command must show with details open"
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
            let mut ui = crate::headless::simulator(pull_modal(&state), size);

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
            let mut ui = crate::headless::simulator(pull_modal(&closed), size);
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
            let mut ui = crate::headless::simulator(pull_modal(&open), size);
            assert!(
                ui.find(SENTINEL).is_ok(),
                "({locale:?}) the sentinel error_message must appear once details are open"
            );
        }
    }
}
