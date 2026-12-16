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
mod tests;
