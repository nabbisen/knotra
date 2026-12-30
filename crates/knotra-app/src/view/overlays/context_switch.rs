//! 3. "Change work area" modal (Context Switch) — RFC-037 Stage 4.
//!
//! `context_switch.rs`, not `context.rs` (RFC-041 D5 naming, applied here) —
//! `app/context.rs` already exists one level up. Different module tree, so
//! no collision, but the name avoids reading ambiguously.
//!
//! `modal_shell` replaced with `knotra_ui::widget::overlay::surface`.
//! `guided_button`/`guided_field_focused` call sites are untouched (D6/R11,
//! D7/R12). Each phase's own local `footer` row (`BrowsingList`,
//! `ConfirmSwitch`, `Done`) maps directly onto `surface()`'s `footer`
//! parameter, the same mapping Stage 2 (`conflict.rs`) and Stage 4
//! (`freezer.rs`) used; phases with no such row (`Idle`, `LoadingList`,
//! `Switching`) pass an empty `Space` instead.

use iced::{
    Alignment, Element, Length, Padding,
    widget::{Space, column, container, row, text},
};

use knotra_ui::widget::{
    CONTROL_HORIZONTAL_PADDING, SIGN_COLUMN_SPACING, SIGN_COLUMN_WIDTH, Tone, body_badge_diameter,
    ghost_control, guided_field_entry, list,
    overlay::{OverlayWidth, SurfaceSize, dialog_footer, surface},
    primary_control_maybe, status_badge, status_symbol, style,
};
use knotra_vcs::ContextTarget;

use crate::{
    message::{ContextMessage, Message},
    state::AppState,
    view::command_copy_row::command_copy_row,
};

/// RFC-075 stage 3 §3: Change work area's own entry per phase — the
/// search field while browsing; `Cancel` for the confirmation
/// (`SwitchConfirmed` starts a change, never the entry); "Close" when
/// done. `Idle`/`LoadingList`/`Switching` have no controls.
pub fn entry_id(state: &AppState) -> Option<iced::widget::Id> {
    use crate::state::context::ContextPhase;

    if !matches!(state.active_modal, crate::state::ActiveModal::Switch) {
        return None;
    }
    match &state.context_ops.phase {
        ContextPhase::Idle | ContextPhase::LoadingList(_) | ContextPhase::Switching { .. } => None,
        ContextPhase::BrowsingList { .. } => Some(crate::view::ids::context_switch::target()),
        ContextPhase::ConfirmSwitch { .. } => Some(crate::view::ids::context_switch::cancel()),
        ContextPhase::Done(_) => Some(crate::view::ids::context_switch::done_close()),
    }
}

fn context_target_kind_key(target: &ContextTarget) -> &'static str {
    match target {
        ContextTarget::GitLocalBranch { .. } | ContextTarget::Manual { .. } => {
            "plain.switch.kind_local"
        }
        ContextTarget::GitRemoteBranch { .. } => "plain.switch.kind_shared",
        ContextTarget::JjBookmark { .. } => "plain.switch.kind_saved_name",
        ContextTarget::JjChange { .. } => "plain.switch.kind_change",
    }
}

pub fn switch_modal(state: &AppState) -> Element<'_, Message> {
    use crate::state::context::ContextPhase;

    let tokens = &state.theme.tokens;
    let ctx = &state.context_ops;

    let (inner, footer): (Element<'_, Message>, Element<'_, Message>) = match &ctx.phase {
        ContextPhase::Idle => (
            column![
                text(state.t("plain.switch.no_project"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens))
            ]
            .spacing(8)
            .into(),
            Space::new().into(),
        ),

        ContextPhase::LoadingList(_) => (
            column![
                // RFC-073 D16: this is loading, not refreshing — the one
                // corrected reuse the amendment names (`context_switch.rs`'s
                // own list-loading line borrowed `plain.status.checking`,
                // which Stage 4 repoints at "Refreshing…").
                //
                // RFC-089 D4: "Loading…" alone -- the list this used to
                // also tell the user to choose from isn't on screen yet,
                // so an instruction naming it could not be followed.
                text(state.t("detail.loading"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
            ]
            .spacing(8)
            .into(),
            Space::new().into(),
        ),

        ContextPhase::BrowsingList {
            project_id, search, ..
        } => {
            let candidates = ctx.filtered_candidates();
            let highlighted_on_submit = ctx.highlighted.and_then(|i| candidates.get(i)).map(|c| {
                Message::Context(ContextMessage::SwitchTargetChosen(
                    project_id.clone(),
                    c.target.clone(),
                    c.label.clone(),
                ))
            });
            let search_field = guided_field_entry(
                tokens,
                state.t("plain.switch.search_label"),
                state.t("plain.switch.search_hint"),
                search,
                |s| Message::Context(ContextMessage::SearchChanged(s)),
                crate::view::ids::context_switch::target(),
                highlighted_on_submit,
            );

            let mut rows = column![search_field].spacing(8);
            if candidates.is_empty() {
                // RFC-071 Amendment A3 D14: a status message — `body`.
                rows = rows.push(
                    text(state.t("plain.switch.no_targets"))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                );
            } else {
                let mut candidate_rows: Vec<Element<'_, Message>> = Vec::new();
                for (i, candidate) in candidates.iter().enumerate() {
                    let reason_key = candidate
                        .is_current
                        .then_some("plain.switch.reason_current");
                    let kind = state.t(context_target_kind_key(&candidate.target));
                    let detail = candidate.target.display_target();
                    let label = column![
                        text(candidate.label.as_str())
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
                        // RFC-071 Amendment A3 D14: kept body_small — the
                        // VCS kind and the branch/bookmark detail beside a
                        // candidate's name, both explicitly incidental
                        // metadata.
                        text(format!("{kind} · {detail}"))
                            .size(snora::design::style::text::body_small_size(tokens))
                            .line_height(snora::design::style::text::body_small_line_height(
                                tokens
                            )),
                    ]
                    .spacing(2);
                    let press = reason_key.is_none().then_some(Message::Context(
                        ContextMessage::SwitchTargetChosen(
                            project_id.clone(),
                            candidate.target.clone(),
                            candidate.label.clone(),
                        ),
                    ));
                    let t = tokens.clone();
                    // RFC-075 stage 3 §4: a highlight, not real focus — the
                    // field keeps real focus throughout (§4's one Tab-stop
                    // exception).
                    let is_highlighted = ctx.highlighted == Some(i);
                    // RFC-089 Amendment A1 §1: the same horizontal inset
                    // every control's own label gets, so the reason below
                    // (also inset by `CONTROL_HORIZONTAL_PADDING`) starts
                    // exactly where this button's own label starts.
                    let candidate_btn = iced::widget::button(label)
                        .width(Length::Fill)
                        .padding([0.0, CONTROL_HORIZONTAL_PADDING])
                        .on_press_maybe(press)
                        .style(move |_theme, status| {
                            style::with_focus_ring(&t, is_highlighted, style::ghost(&t, status))
                        });
                    let mut row_col = column![candidate_btn];
                    if let Some(reason_key) = reason_key {
                        // RFC-071 Amendment A3 D14: a reason — `body`.
                        // RFC-089 Amendment A1 §1: inset to start under
                        // the button's own label, not the list row's edge.
                        row_col = row_col.push(
                            container(
                                text(state.t(reason_key))
                                    .size(snora::design::style::text::body_size(tokens))
                                    .line_height(snora::design::style::text::body_line_height(
                                        tokens,
                                    )),
                            )
                            .padding(Padding {
                                left: CONTROL_HORIZONTAL_PADDING,
                                ..Padding::ZERO
                            }),
                        );
                    }
                    candidate_rows.push(row_col.spacing(2).into());
                }
                // No inner `scrollable` around the candidate list (unlike
                // the pre-migration `.height(Length::Fixed(220.0))` box) —
                // `surface()`'s own body scrollable now covers the whole
                // body, same reasoning as Stage 2/3.
                //
                // RFC-071 D8a: the candidates are a list of items — one
                // border line between adjacent candidates.
                rows = rows.push(list(tokens, candidate_rows));
            }

            // RFC-033 Amendment A1: Cancel alone, on the right — a
            // candidate choice dispatches the switch directly, so there is
            // no separate Primary here.
            let footer = dialog_footer(
                tokens,
                vec![],
                ghost_control(
                    tokens,
                    state.t("action.cancel"),
                    Message::Context(ContextMessage::BulkModalClosed),
                    crate::view::ids::context_switch::cancel(),
                ),
                None,
                None,
            );
            (rows.into(), footer)
        }

        ContextPhase::ConfirmSwitch {
            project_name,
            target_label,
            target,
            is_dirty,
            disabled_reason_key,
            ..
        } => {
            // RFC-033 Amendment A2 D6: while the switch is unavailable
            // for a reason (`disabled_reason_key` is set), that reason is
            // shown once, under the footer (`switch_reason`, below) — the
            // window's own text does not draw a second copy; nothing
            // else is shown in the body either, unchanged.
            //
            // RFC-089 D3: available, the confirmation now says what will
            // happen instead of "No next step needed." (which named no
            // next step, not what pressing the button actually does).
            // With uncommitted changes, today's caution still follows
            // that sentence.
            let will_change = disabled_reason_key.is_none().then(|| {
                crate::placeholders::fill(
                    state.t("plain.switch.confirm_will_change"),
                    &[("target", target_label)],
                )
            });
            let switch_reason = if state.operation_interlock.is_busy() {
                Some(state.t("plain.activity.busy"))
            } else {
                disabled_reason_key.map(|key| state.t(key))
            };
            // R3: the bare button — its reason goes to `dialog_footer`'s
            // own parameter, so it never makes `switch` alone taller than
            // Cancel.
            let switch = primary_control_maybe(
                tokens,
                state.t("plain.change_work_area"),
                (disabled_reason_key.is_none() && !state.operation_interlock.is_busy())
                    .then_some(Message::Context(ContextMessage::SwitchConfirmed)),
                crate::view::ids::context_switch::confirm(),
            );
            // RFC-033 Amendment A1: Cancel (`ghost`) and the one Primary
            // (`switch`) sit together on the right, Cancel first.
            let footer = dialog_footer(
                tokens,
                vec![],
                ghost_control(
                    tokens,
                    state.t("action.cancel"),
                    Message::Context(ContextMessage::SwitchCancelled),
                    crate::view::ids::context_switch::cancel(),
                ),
                Some(switch),
                switch_reason,
            );

            let mut body = column![
                text(project_name)
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
                text(target_label)
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
                // RFC-071 Amendment A3 D14: kept body_small — the VCS
                // kind label beside the target's own name.
                text(state.t(context_target_kind_key(target)))
                    .size(snora::design::style::text::body_small_size(tokens))
                    .line_height(snora::design::style::text::body_small_line_height(tokens)),
            ]
            .spacing(12);
            if let Some(will_change) = &will_change {
                // A caution/reason the user must read before confirming
                // — `body`.
                body = body.push(
                    text(will_change.clone())
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                );
                if *is_dirty {
                    body = body.push(
                        text(state.t("plain.switch.dirty_hint"))
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
                    );
                }
            }

            (body.into(), footer)
        }

        ContextPhase::Switching { target_label, .. } => (
            column![
                text(state.t("plain.switch.working"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
                // RFC-071 Amendment A3 D14: moved to `body` — this names
                // what is being switched to, the status line's own content,
                // not a detail beside a name (D14's "branch beside a name"
                // exemption needs a name to sit beside; here it is the
                // whole message).
                text(target_label)
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
            ]
            .spacing(8)
            .into(),
            Space::new().into(),
        ),

        ContextPhase::Done(result) => {
            // RFC-073 D9: `status_badge` beside the title — this screen
            // had no status symbol of any kind before (success/failure
            // were title-text-only); success/check and failure/alert, the
            // same two outcomes `badge_for_operation_outcome` gives, named
            // directly here (a single switch has no "skipped" outcome).
            // RFC-089 D3: a real recovery sentence already says both
            // what happened and what to do -- when there is one, it
            // stands alone beside the sign, and the generic title plus
            // the target's own line (which the sentence already names)
            // are not drawn a second time.
            let has_recovery_sentence = !result.operation_result.success
                && result
                    .recovery_hint
                    .as_ref()
                    .and_then(|hint| hint.situation_kind)
                    .is_some();

            let (title, body, badge) = if result.operation_result.success {
                (
                    state.t("plain.switch.done_title"),
                    state.t("plain.no_next_step").to_owned(),
                    (Tone::Success, status_symbol::all_set()),
                )
            } else {
                // RFC-081 Amendment A2 §3: the body
                // shows no tool text — the step's own sentence, through
                // the catalog, says what happened and what to do, drawn
                // once, here. `plain.switch.failed_hint` is now only a
                // fallback for a History entry loaded from before
                // `situation_kind` existed (S6) and so has no step of
                // its own to show; every freshly produced Failed result
                // has a `situation_kind` since Amendment A2 §2's own
                // fallback, so that is the only path left that still
                // reaches it.
                let step = result
                    .recovery_hint
                    .as_ref()
                    .and_then(|hint| hint.situation_kind)
                    .map(|kind| {
                        crate::view::situation_sentence(state, kind, Some(result.target.as_str()))
                    })
                    .unwrap_or_else(|| state.t("plain.switch.failed_hint").to_owned());
                (
                    state.t("plain.switch.failed_title"),
                    step,
                    (Tone::Danger, status_symbol::alert()),
                )
            };

            let mut detail_col = if has_recovery_sentence {
                column![
                    row![
                        status_badge(tokens, badge.0, &badge.1, body_badge_diameter(tokens)),
                        text(body.clone())
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                ]
                .spacing(8)
            } else {
                column![
                    row![
                        status_badge(tokens, badge.0, &badge.1, body_badge_diameter(tokens)),
                        text(title).size(snora::design::style::text::title_size(tokens)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    // RFC-071 Amendment A3 D14: moved to `body` — same
                    // reasoning as the `Switching` phase above: the
                    // target name is this line's own content, not a
                    // detail beside another name.
                    text(result.target.as_str())
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                    text(body)
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                ]
                .spacing(8)
            };

            // RFC-081 D5: the step's own suggested commands are shown
            // always, never gated behind "Show details" — the step's
            // own sentence is already drawn once, as `body` above, so
            // it is not repeated here.
            if !result.operation_result.success
                && let Some(hint) = &result.recovery_hint
            {
                for (cmd_index, cmd) in hint.suggested_commands.iter().enumerate() {
                    detail_col = detail_col.push(command_copy_row(
                        state,
                        tokens,
                        cmd.clone(),
                        crate::view::ids::context_switch::copy_command(
                            &result.project_id,
                            cmd_index,
                        ),
                    ));
                }
            }
            // RFC-081 Amendment A2 §3: the tool's own
            // message — Git's or Jujutsu's own `stderr`, or knotra's own
            // developer English fallback — is evidence, drawn only
            // while "Show details" is open, after the step above.
            if !result.operation_result.success
                && state.show_op_details
                && let Some(reason) = crate::view::reason_line(
                    &result.operation_result.stderr,
                    result.operation_result.error_message.as_deref(),
                )
            {
                detail_col = detail_col.push(
                    text(reason)
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                );
            }
            if !result.operation_result.success && state.show_op_details {
                for cmd in &result.operation_result.commands_executed {
                    detail_col = detail_col.push(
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

            let details_label = if state.show_op_details {
                state.t("plain.hide_details")
            } else {
                state.t("plain.show_details")
            };

            // RFC-033 Amendment A1: "Show details"/"Hide details" is
            // another action, on the left; this dialog only reports now,
            // so Close sits alone on the right.
            let footer = dialog_footer(
                tokens,
                vec![ghost_control(
                    tokens,
                    details_label,
                    Message::ToggleOpDetails,
                    crate::view::ids::context_switch::show_details(),
                )],
                ghost_control(
                    tokens,
                    state.t("action.close"),
                    Message::Context(ContextMessage::BulkModalClosed),
                    crate::view::ids::context_switch::done_close(),
                ),
                None,
                None,
            );

            (detail_col.into(), footer)
        }
    };

    // R2/§2: unchanged from before this migration.
    let close_msg = (!matches!(ctx.phase, ContextPhase::Switching { .. }))
        .then_some(Message::Context(ContextMessage::BulkModalClosed));

    knotra_ui::widget::focus_by_id_window(
        surface(
            tokens,
            SurfaceSize {
                width: OverlayWidth::Large.resolve(state.window_width),
                window_height: state.window_height,
            },
            state.t("plain.change_work_area"),
            close_msg,
            crate::view::ids::context_switch::close(),
            inner,
            footer,
        ),
        &[],
    )
}

#[cfg(test)]
mod tests;
