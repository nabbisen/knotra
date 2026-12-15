//! 2. "Save release point" modal (Freezer / Tag) — RFC-037 Stage 4.
//!
//! `modal_shell` replaced with `knotra_ui::widget::overlay::surface`.
//! `guided_field`/`guided_field_focused`/`guided_button` call sites are
//! untouched (D6/R11, D7/R12 — both are still-current vocabulary, not
//! legacy helpers to migrate off this stage). Every phase's own local
//! `footer` row (`Idle`/`Validating`, `ValidationReady`, `Done`) maps
//! directly onto `surface()`'s `footer` parameter, the same mapping Stage 2
//! used for `conflict.rs`; only `Executing` (nothing to act on, and this
//! phase disables Close too) passes an empty `Space` instead.

use iced::{
    Alignment, Element, Length,
    widget::{Space, column, container, row, text},
};

use knotra_ui::widget::{
    Tokens, Tone, body_badge_diameter, ghost_control, ghost_control_maybe, guided_field_focused,
    list,
    overlay::{OverlayWidth, SurfaceSize, dialog_footer, surface},
    primary_control_maybe, reasoned_control_maybe, status_badge, status_symbol, style,
};
use knotra_vcs::model::operation::{FreezeBlocker, FreezeNote, FreezeOutcome};

use crate::{
    message::{FreezerMessage, Message, TagPushMessage},
    state::AppState,
    view::{
        command_copy_row::command_copy_row,
        history::{ProjectRunOutcome, badge_for_project_run_outcome},
    },
};

/// The leading icon column every row built on it shares — the validation
/// rows, the result rows, the impact-warning rows, and `continuation_line`'s
/// own alignment beneath them. Named so the four sites stay in step with
/// each other (Review 241 §3, Task 100 A1); every other `.spacing(8)` in
/// this file is an unrelated layout that happens to use the same number.
const ICON_COLUMN_WIDTH: Length = Length::Fixed(22.0);
const ICON_COLUMN_SPACING: f32 = 8.0;

/// RFC-075 stage 3 §3: Save release point's own entry per phase.
/// `ExecuteConfirmed` starts a change, so "Save" is never the entry.
pub fn entry_id(state: &AppState) -> Option<iced::widget::Id> {
    use crate::state::freezer::FreezerPhase;

    let freezer = &state.freezer;
    match &freezer.phase {
        FreezerPhase::Idle | FreezerPhase::Validating { .. } => {
            Some(crate::view::ids::freezer::release_name())
        }
        FreezerPhase::ValidationReady(validation) => {
            let has_unreadable = validation.entries.iter().any(|entry| {
                entry
                    .blockers
                    .iter()
                    .any(|b| matches!(b, FreezeBlocker::Unreadable { .. }))
            });
            Some(if has_unreadable {
                crate::view::ids::freezer::show_details()
            } else {
                crate::view::ids::freezer::cancel()
            })
        }
        FreezerPhase::Executing => None,
        FreezerPhase::Done(result) => {
            let share_offer_shown = state.pending_tag_push.as_ref().is_some_and(|push| {
                push.freeze_name == result.freeze_name
                    && !push.project_ids.is_empty()
                    && !push.is_pushing
            });
            Some(if share_offer_shown {
                crate::view::ids::freezer::not_now()
            } else {
                crate::view::ids::freezer::done_close()
            })
        }
    }
}

pub fn tag_modal(state: &AppState) -> Element<'_, Message> {
    use crate::state::freezer::FreezerPhase;

    let tokens = &state.theme.tokens;
    let freezer = &state.freezer;

    let (inner, footer): (Element<'_, Message>, Element<'_, Message>) = match &freezer.phase {
        // ── Input + auto-validation ───────────────────────────────────────
        FreezerPhase::Idle | FreezerPhase::Validating { .. } => {
            let name_error: Option<&str> = if freezer.freeze_name.is_empty() {
                None // no error until user has typed
            } else {
                // RFC-081 D4: the field states the first rule the name
                // breaks, through `NameProblem::message_key`.
                freezer
                    .freeze_name_problem()
                    .map(|problem| state.t(problem.message_key()))
            };

            let name_field = guided_field_focused(
                tokens,
                state.t("plain.release.name_label"),
                state.t("plain.release.name_hint"),
                &freezer.freeze_name,
                |s| Message::Freezer(FreezerMessage::NameChanged(s)),
                name_error,
                crate::view::ids::freezer::release_name(),
            );

            let msg_field = guided_field_focused(
                tokens,
                state.t("plain.release.note_label"),
                state.t("plain.release.note_hint"),
                &freezer.tag_message,
                |s| Message::Freezer(FreezerMessage::TagMessageChanged(s)),
                None,
                crate::view::ids::freezer::release_note(),
            );

            // Task 143 §4 (Review 347 W3): the action shows from the
            // dialog's first frame, disabled with a reason, rather than an
            // empty `Space` until the name happens to be valid — the same
            // shape `workspace_manager.rs`'s "Create workspace" already
            // uses for an empty name. While validating, the reason becomes
            // today's "Running the ready check…" text itself (never body
            // text swapped in instead), so the action never moves or
            // disappears underneath it.
            let is_validating = matches!(freezer.phase, FreezerPhase::Validating { .. });
            let is_busy = state.operation_interlock.is_busy();
            let name_valid = freezer.freeze_name_is_valid();

            // RFC-081 Amendment A3 §3/A4 (Review 386 F3): an empty name
            // and a broken one get their own, different reasons — an
            // empty field says to enter a name (`name_required`,
            // unchanged); a name that was typed but breaks a rule says
            // to fix it (`name_fix`), rather than repeating the same
            // "enter a release name" text over a name that is already
            // there. Mirrors the field's own "no error until typed"
            // gate above (`name_error`), which already treats
            // `freeze_name.is_empty()` as its own, separate case.
            let validate_reason: Option<&str> = if is_validating {
                Some(state.t("plain.release.checking"))
            } else if is_busy {
                Some(state.t("plain.activity.busy"))
            } else if freezer.freeze_name.is_empty() {
                Some(state.t("plain.release.name_required"))
            } else if !name_valid {
                Some(state.t("plain.release.name_fix"))
            } else {
                None
            };

            // R3: the bare button — its reason goes to `dialog_footer`'s
            // own parameter.
            let validate_or_spinner: Element<'_, Message> = primary_control_maybe(
                tokens,
                state.t("plain.release.check_readiness"),
                (!is_validating && !is_busy && name_valid)
                    .then_some(Message::Freezer(FreezerMessage::ValidateRequested)),
                crate::view::ids::freezer::check_readiness(),
            );

            // Task 145 §3: the ready check's own action moves to the
            // footer, where every other dialog keeps its main action
            // (Task 143 §4's own disabled state and reasons, from commit
            // `7ad8cfc`, are untouched above -- only where the resulting
            // element is placed changes).
            //
            // RFC-033 Amendment A1: Cancel (`ghost`) and the one Primary
            // (`validate_or_spinner`) sit together on the right, Cancel
            // first — this footer had no Cancel of its own before, relying
            // only on the header's close control; every dialog's footer
            // now owns one (D3 item 3).
            let footer = dialog_footer(
                tokens,
                vec![],
                ghost_control(
                    tokens,
                    state.t("action.cancel"),
                    Message::Freezer(FreezerMessage::BulkModalClosed),
                    crate::view::ids::freezer::cancel(),
                ),
                Some(validate_or_spinner),
                validate_reason,
            );

            (column![name_field, msg_field].spacing(14).into(), footer)
        }

        // ── Validation result + execute ───────────────────────────────────
        FreezerPhase::ValidationReady(validation) => {
            let blocked_count = validation.blocked_count();
            let ready_count = validation.ready_count();
            let can_save =
                validation.all_ready() && ready_count > 0 && !state.operation_interlock.is_busy();

            // R9: an entry's `Unreadable` reason is a filesystem-derived
            // diagnostic, shown only under "Show details" — the same
            // threshold the result screen (`Done`, below) already applies
            // to its own recovery-hint commands.
            let has_unreadable = validation.entries.iter().any(|entry| {
                entry
                    .blockers
                    .iter()
                    .any(|b| matches!(b, FreezeBlocker::Unreadable { .. }))
            });

            let val_rows: Vec<Element<'_, Message>> = validation
                .entries
                .iter()
                .map(|entry| {
                    // RFC-073 D9: `status_badge`, not a plain-text glyph —
                    // blocked is `danger`/alert, ready is `success`/check,
                    // the same two outcomes `badge_for_operation_outcome`
                    // gives failure/success, named directly here rather
                    // than forced through that function's
                    // `ProjectOperationOutcome` (this is a readiness check,
                    // not a completed operation's outcome).
                    let (badge, first_line) = if entry.is_blocked() {
                        (
                            (Tone::Danger, status_symbol::alert()),
                            entry
                                .blockers
                                .first()
                                .map(|b| blocker_message(state, b, &entry.project_id))
                                .unwrap_or_default(),
                        )
                    } else {
                        (
                            (Tone::Success, status_symbol::all_set()),
                            state.t("plain.release.row_ready"),
                        )
                    };

                    let mut row_col = column![
                        row![
                            container(status_badge(
                                tokens,
                                badge.0,
                                &badge.1,
                                body_badge_diameter(tokens)
                            ))
                            .width(ICON_COLUMN_WIDTH),
                            text(&entry.project_name)
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens))
                                .width(Length::FillPortion(2)),
                            // RFC-071 Amendment A3 D14: the row's own
                            // reason/status — `body`.
                            text(first_line)
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens))
                                .width(Length::FillPortion(3)),
                        ]
                        .spacing(ICON_COLUMN_SPACING)
                        .align_y(Alignment::Center),
                    ]
                    .spacing(4);

                    // D3: every blocker, not only the first, once each, in
                    // declaration order. Each sits under the first reason's
                    // own column, not at the row's left edge (Review 239 §4).
                    for blocker in entry.blockers.iter().skip(1) {
                        row_col = row_col.push(continuation_line(
                            tokens,
                            blocker_message(state, blocker, &entry.project_id),
                            3,
                        ));
                    }

                    // R9: `Unreadable`'s own diagnostic, only under "Show
                    // details" — same column as the reasons above it.
                    if state.show_op_details {
                        for blocker in &entry.blockers {
                            if let FreezeBlocker::Unreadable { reason } = blocker {
                                row_col =
                                    row_col.push(continuation_line(tokens, reason.as_str(), 3));
                            }
                        }
                    }

                    // D3/D5: notes are just as true on a blocked row as on a
                    // ready one, so they are not gated on `is_blocked()`.
                    for note in &entry.notes {
                        row_col =
                            row_col.push(continuation_line(tokens, note_message(state, note), 3));
                    }

                    row_col.into()
                })
                .collect();

            // RFC-081 D6: `fix_some` now names the count, matching
            // `fix_one`'s own "Fix 1 item before saving." — an owned
            // `String` since it fills `{n}`, unlike every other reason
            // here.
            let save_reason: Option<String> = if state.operation_interlock.is_busy() {
                Some(state.t("plain.activity.busy").to_owned())
            } else if can_save {
                None
            } else if ready_count == 0 && blocked_count == 0 {
                Some(state.t("plain.disabled.choose_one").to_owned())
            } else if blocked_count == 1 {
                Some(state.t("plain.release.fix_one").to_owned())
            } else {
                Some(crate::placeholders::fill(
                    state.t("plain.release.fix_some"),
                    &[("n", &blocked_count.to_string())],
                ))
            };

            // R9: the details button sits between the Fill space and
            // Cancel, only when at least one entry has something to show —
            // Save and Cancel neither move nor change size or style when it
            // appears.
            // R3: the bare button — its reason goes to `dialog_footer`'s
            // own parameter.
            let save = primary_control_maybe(
                tokens,
                state.t("plain.save_release_point"),
                can_save.then_some(Message::Freezer(FreezerMessage::ExecuteConfirmed)),
                crate::view::ids::freezer::save(),
            );

            // RFC-033 Amendment A1: "Show details" (when it appears) is
            // another action, on the left; Cancel and the one Primary
            // (`save`) sit together on the right, Cancel first — neither
            // moves or changes size when "Show details" appears, the same
            // as before this change (R9's own guarantee, unaffected by the
            // reorder).
            let mut leading = Vec::new();
            if has_unreadable {
                let details_label = if state.show_op_details {
                    state.t("plain.hide_details")
                } else {
                    state.t("plain.show_details")
                };
                leading.push(ghost_control(
                    tokens,
                    details_label,
                    Message::ToggleOpDetails,
                    crate::view::ids::freezer::show_details(),
                ));
            }

            let footer = dialog_footer(
                tokens,
                leading,
                ghost_control(
                    tokens,
                    state.t("action.cancel"),
                    Message::Freezer(FreezerMessage::BulkModalClosed),
                    crate::view::ids::freezer::cancel(),
                ),
                Some(save),
                save_reason.as_deref(),
            );

            // No inner `scrollable` around the row list (unlike the
            // pre-migration `.height(Length::Fixed(200.0))` box) —
            // `surface()`'s own body scrollable now covers the whole body,
            // same reasoning as Stage 2/3 (review `132` §4).
            (
                column![
                    text(state.t("plain.release.ready_check"))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                    // RFC-071 D8a: the ready check is a list of items — one
                    // border line between adjacent entries.
                    list(tokens, val_rows),
                    impact_warnings_section(tokens, state),
                ]
                .spacing(12)
                .into(),
                footer,
            )
        }

        // ── Executing ─────────────────────────────────────────────────────
        FreezerPhase::Executing => (
            column![
                text(state.t("plain.release.saving"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
                // RFC-071 Amendment A3 D14: read to understand — `body`.
                text(state.t("plain.release.saving_hint"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
            ]
            .spacing(8)
            .into(),
            Space::new().into(),
        ),

        // ── Result ────────────────────────────────────────────────────────
        FreezerPhase::Done(result) => {
            let push_is_running = state
                .pending_tag_push
                .as_ref()
                .is_some_and(|push| push.is_pushing);
            let outcome_title = match result.outcome {
                FreezeOutcome::Success => state.t("plain.release.outcome_success"),
                FreezeOutcome::RolledBack => state.t("plain.release.outcome_undone"),
                FreezeOutcome::RollbackFailed => state.t("plain.release.outcome_partial"),
                FreezeOutcome::NothingDone => state.t("plain.release.outcome_nothing"),
            };

            let outcome_body = match result.outcome {
                FreezeOutcome::Success => state.t("plain.no_next_step"),
                FreezeOutcome::RolledBack => state.t("plain.release.outcome_undone_hint"),
                FreezeOutcome::RollbackFailed => state.t("plain.release.outcome_partial_hint"),
                FreezeOutcome::NothingDone => "",
            };

            let rows: Vec<Element<'_, Message>> = result
                .project_results
                .iter()
                .map(|pr| {
                    let project_state = freeze_project_state(pr);
                    let (tone, glyph) = badge_for_project_run_outcome(project_state);
                    let msg = match project_state {
                        ProjectRunOutcome::Done => state.t("plain.result.done"),
                        ProjectRunOutcome::Failed => state.t("plain.result.failed"),
                        ProjectRunOutcome::RolledBack => state.t("history.rollback_note"),
                        ProjectRunOutcome::RollbackFailed => {
                            state.t("history.status_rollback_failed")
                        }
                        ProjectRunOutcome::Skipped => {
                            unreachable!(
                                "Save release point never skips a project; only Get latest does"
                            )
                        }
                    };

                    let mut row_col = column![
                        row![
                            // RFC-073 D9: `status_badge`, not the plain
                            // "✓"/"⟲"/"!" glyph this row used to draw.
                            container(status_badge(
                                tokens,
                                tone,
                                &glyph,
                                body_badge_diameter(tokens)
                            ))
                            .width(ICON_COLUMN_WIDTH),
                            text(&pr.project_name)
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens))
                                .width(Length::FillPortion(2)),
                            text(msg)
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens))
                                .width(Length::FillPortion(2)),
                        ]
                        .spacing(ICON_COLUMN_SPACING),
                    ]
                    .spacing(4);

                    // RFC-081 D3/D5: the step's own sentence, through
                    // the catalog — never `hint.situation` itself (Copy
                    // log only) — and its suggested commands, are shown
                    // always, not gated behind "Show details": the whole
                    // point of a step is that the user should not need a
                    // second click to see it. A hint's sentence can
                    // exist with no `reason_line` to show at all (a
                    // stopped restore the merge itself didn't fail at
                    // has no `stderr`), so this is shown whenever there
                    // is a hint with a `situation_kind` (`None` only for
                    // a pre-0.38.0 History entry, S6), never conditioned
                    // on `reason_line` having found anything.
                    // RFC-081 Amendment A3 §2 (Review 386 F2): the step's
                    // sentence and its commands take the row's full width
                    // below the name, as Get latest's own result row does
                    // (`view/overlays/smart_pull.rs`) — not confined to
                    // the result column, as a plain `continuation_line`
                    // (indented under the name *and* the result column)
                    // would draw them.
                    if let Some(hint) = &pr.recovery_hint
                        && let Some(kind) = hint.situation_kind
                    {
                        row_col = row_col.push(row![
                            Space::new().width(ICON_COLUMN_WIDTH),
                            text(crate::view::situation_sentence(state, kind, None))
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens)),
                        ]);
                    }
                    if let Some(hint) = &pr.recovery_hint {
                        for (cmd_index, cmd) in hint.suggested_commands.iter().enumerate() {
                            row_col = row_col.push(
                                row![
                                    Space::new().width(ICON_COLUMN_WIDTH),
                                    command_copy_row(
                                        state,
                                        tokens,
                                        cmd,
                                        crate::view::ids::freezer::copy_command(
                                            &pr.project_id,
                                            cmd_index,
                                        ),
                                    ),
                                ]
                                .spacing(ICON_COLUMN_SPACING),
                            );
                        }
                    }
                    // RFC-081 Amendment A2 §3 (Review 385 F2): the
                    // tool's own message — Git's or Jujutsu's own
                    // `stderr`, or knotra's own developer English
                    // fallback — is evidence, drawn only while "Show
                    // details" is open, after the step above.
                    // `view::reason_line` is the shared "first non-
                    // `hint:` stderr line, else `error_message`"
                    // derivation, shared with Get latest's and Change
                    // work area's own result rows.
                    if project_state == ProjectRunOutcome::Failed
                        && state.show_op_details
                        && let Some(reason) =
                            crate::view::reason_line(&pr.stderr, pr.error_message.as_deref())
                    {
                        row_col = row_col.push(continuation_line(tokens, reason, 2));
                    }

                    row_col.into()
                })
                .collect();

            let push_offer: Element<'_, Message> = match &state.pending_tag_push {
                Some(push)
                    if push.freeze_name == result.freeze_name && !push.project_ids.is_empty() =>
                {
                    if push.is_pushing {
                        text(state.t("plain.release.sharing"))
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens))
                            .into()
                    } else {
                        column![
                            text(state.t("plain.release.share_offer"))
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens)),
                            row![
                                // R1: this reads `operation_interlock`, not
                                // `push.is_pushing` (the "Sharing..." branch
                                // above already covers that one) — some
                                // *other* operation can hold the lock while
                                // this offer is shown, with nothing else on
                                // screen explaining it.
                                reasoned_control_maybe(
                                    tokens,
                                    state.t("plain.release.share_action"),
                                    (!state.operation_interlock.is_busy())
                                        .then_some(Message::TagPush(TagPushMessage::PushConfirmed)),
                                    state
                                        .operation_interlock
                                        .is_busy()
                                        .then(|| state.t("plain.activity.busy")),
                                    style::primary,
                                    crate::view::ids::freezer::share(),
                                ),
                                ghost_control(
                                    tokens,
                                    state.t("plain.release.share_decline"),
                                    Message::TagPush(TagPushMessage::PushDeclined),
                                    crate::view::ids::freezer::not_now(),
                                ),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        ]
                        .spacing(8)
                        .into()
                    }
                }
                _ => Space::new().height(Length::Fixed(0.0)).into(),
            };

            // RFC-081 Amendment A2 §3: "Show details" is back — the
            // step is always shown above regardless, but the tool's own
            // message (Review 385 F2) is evidence behind this toggle
            // again, same as Get latest's and Change work area's own
            // windows.
            let details_label = if state.show_op_details {
                state.t("plain.hide_details")
            } else {
                state.t("plain.show_details")
            };
            let footer = dialog_footer(
                tokens,
                vec![ghost_control(
                    tokens,
                    details_label,
                    Message::ToggleOpDetails,
                    crate::view::ids::freezer::show_details(),
                )],
                ghost_control_maybe(
                    tokens,
                    state.t("action.close"),
                    (!push_is_running).then_some(Message::Freezer(FreezerMessage::BulkModalClosed)),
                    crate::view::ids::freezer::done_close(),
                ),
                None,
                None,
            );

            // No inner `scrollable` around the row list — same reasoning as
            // the `ValidationReady` branch above.
            (
                column![
                    text(outcome_title).size(snora::design::style::text::title_size(tokens)),
                    text(outcome_body)
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                    // RFC-071 D8a: the results are a list of items too.
                    list(tokens, rows),
                    push_offer,
                ]
                .spacing(12)
                .into(),
                footer,
            )
        }
    };

    // R2/§2: both clauses, unchanged. The second is not a phase check — it
    // reads `state.pending_tag_push` directly — so a close during a running
    // tag push stays blocked even though `freezer.phase` itself has already
    // moved past `Executing` into `Done`.
    let close_msg = if matches!(freezer.phase, FreezerPhase::Executing)
        || state
            .pending_tag_push
            .as_ref()
            .is_some_and(|push| push.is_pushing)
    {
        None
    } else {
        Some(Message::Freezer(FreezerMessage::BulkModalClosed))
    };

    knotra_ui::widget::focus_by_id_window(
        surface(
            tokens,
            SurfaceSize {
                width: OverlayWidth::Large.resolve(state.window_width),
                window_height: state.window_height,
            },
            state.t("plain.save_release_point"),
            close_msg,
            crate::view::ids::freezer::close(),
            inner,
            footer,
        ),
        &[],
    )
}

/// RFC-044 D2/D3: dependency impact, beside the per-project blockers above.
/// `state.freezer.topology_checked` distinguishes "not checked" from
/// "checked, found nothing" — both are stated explicitly, never left as an
/// empty section a silent absence could be misread from (D3, R3).
fn impact_warnings_section<'a>(tokens: &Tokens, state: &'a AppState) -> Element<'a, Message> {
    // RFC-071 Amendment A3 D14: notices read to understand the release's
    // consequences — `body`.
    if !state.freezer.topology_checked {
        return text(state.t("plain.release.impact_unchecked"))
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens))
            .into();
    }
    if state.freezer.impact_warnings.is_empty() {
        return text(state.t("plain.release.impact_clear"))
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens))
            .into();
    }

    let rows: Vec<Element<'_, Message>> = state
        .freezer
        .impact_warnings
        .iter()
        .map(|w| {
            row![
                text("⚠")
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens))
                    .width(ICON_COLUMN_WIDTH),
                text(&w.frozen_project_name)
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens))
                    .width(Length::FillPortion(2)),
                // RFC-071 Amendment A3 D14: a warning read to understand
                // the release's consequences — `body`.
                text(impact_depended_on_by_line(state, &w.dependent_projects))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens))
                    .width(Length::FillPortion(3)),
            ]
            .spacing(ICON_COLUMN_SPACING)
            .align_y(Alignment::Center)
            .into()
        })
        .collect();

    column![
        // RFC-071 Amendment A3 D14: introduces the section's own content —
        // `body`.
        text(state.t("plain.release.impact_title"))
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens)),
        // RFC-071 D8a: another list of items, same rule.
        list(tokens, rows),
    ]
    .spacing(6)
    .into()
}

/// An impact warning's own second line: "Depended on by: a, b" (English),
/// "依存元: a、b" (Japanese) — Task 145 §4: joined with the catalog's own
/// separator, never a literal `", "`.
fn impact_depended_on_by_line(state: &AppState, dependent_projects: &[String]) -> String {
    format!(
        "{}: {}",
        state.t("plain.release.impact_depended_on_by"),
        crate::placeholders::join_list(dependent_projects, state.t("plain.list_separator")),
    )
}

/// RFC-073 A8 handoff Amendment A4 §2 (Review 373 S2): a project's own
/// state within a release run. `FreezeProjectResult::success` stays `true`
/// for a project whose tag was later undone by a rollback that a *different*
/// project's failure triggered -- `execute_freeze_with_message` records a
/// rollback on top of a result it never un-succeeds, by design, since the
/// project's own operation really did succeed. Reading `success` before
/// `rollback_attempted` is exactly what let this window call an undone
/// release point "Saved".
///
/// RFC-073 A8 handoff Amendment A5 §1: returns [`ProjectRunOutcome`] rather
/// than a second, parallel enum of its own — `history.rs`'s own
/// `project_run_outcome` reasons from a different, aggregate-shaped input
/// (`OperationResult`/`recovery_hints`, since the persisted
/// `ProjectOperationResult` carries no per-project rollback field), but this
/// window's richer `FreezeProjectResult` already has `rollback_attempted`/
/// `rollback_succeeded`/`success` directly, so the two functions stay
/// separate while sharing one result type and one sign mapping
/// (`badge_for_project_run_outcome`) — the mismatch Review 374 T1/T3 found
/// was two sign mappings for the same four states, not two outcome
/// functions. This window never produces `ProjectRunOutcome::Skipped`.
fn freeze_project_state(
    pr: &knotra_vcs::model::operation::FreezeProjectResult,
) -> ProjectRunOutcome {
    if pr.rollback_attempted {
        if pr.rollback_succeeded == Some(true) {
            ProjectRunOutcome::RolledBack
        } else {
            ProjectRunOutcome::RollbackFailed
        }
    } else if pr.success {
        ProjectRunOutcome::Done
    } else {
        ProjectRunOutcome::Failed
    }
}

/// A continuation line for a validation/result row — a further reason, a
/// note, an `Unreadable` diagnostic, or a recovery-hint command. Uses the
/// same icon/name/content column weights as the row's own first line
/// (`row_col`'s `row![...]` above), so it lines up under that line's content
/// column instead of starting at the row's left edge (Review 239 §4) — no
/// padding number guessed to match. `content_portion` is the first line's
/// own content column weight: 3 for validation rows, 2 for result rows.
///
/// **RFC-071 Amendment A3 D14:** every kind of continuation this helper
/// renders is read in order to understand why a project is blocked or how
/// to recover — `body`, matching the row's own first line. An `Unreadable`
/// diagnostic and a suggested recovery command sit behind "Show details",
/// but D14's `body_small` bucket is incidental metadata only (timestamps,
/// VCS kind, branch, counts, keyboard hints) — being gated behind a toggle
/// is not that; the text underneath is still the reason a user opened the
/// toggle to read.
fn continuation_line<'a>(
    tokens: &Tokens,
    content: impl Into<String>,
    content_portion: u16,
) -> Element<'a, Message> {
    let content_text: Element<'a, Message> = text(content.into())
        .size(snora::design::style::text::body_size(tokens))
        .line_height(snora::design::style::text::body_line_height(tokens))
        .width(Length::FillPortion(content_portion))
        .into();
    row![
        Space::new().width(ICON_COLUMN_WIDTH),
        Space::new().width(Length::FillPortion(2)),
        content_text,
    ]
    .spacing(ICON_COLUMN_SPACING)
    .into()
}

/// Maps a `FreezeBlocker` to its catalog message. Exhaustive — no `_`
/// arm — so a new variant without a mapping fails to compile (RFC-065
/// D2/R3). Replaces this file's old helper, which substring-matched a
/// producer's own diagnostic string and let a Jujutsu "bookmark … already
/// exists" fall through to a generic "Needs help" message since it only
/// knew the word `tag`.
fn blocker_message(
    state: &AppState,
    blocker: &FreezeBlocker,
    project_id: &knotra_vcs::ProjectId,
) -> &'static str {
    match blocker {
        FreezeBlocker::UnresolvedConflict => state.t("plain.release.blocker_needs_choice"),
        FreezeBlocker::ReadyToFinish => state.t("plain.release.blocker_ready_to_finish"),
        // RFC-073 A8 handoff Amendment A1 §1: Jujutsu's own release point is
        // a bookmark on the working-copy commit, which *does* include
        // uncommitted changes — its own blocker says only to commit first,
        // never "the release point would not include them" (true for Git,
        // false for Jujutsu).
        FreezeBlocker::UncommittedChanges => match project_vcs_kind(state, project_id) {
            knotra_vcs::model::status::VcsKind::Jujutsu => {
                state.t("plain.release.blocker_uncommitted_jj")
            }
            knotra_vcs::model::status::VcsKind::Git => state.t("plain.release.blocker_uncommitted"),
        },
        FreezeBlocker::NameInUse => state.t("plain.release.blocker_name_used"),
        FreezeBlocker::Unreadable { .. } => state.t("plain.release.blocker_unreadable"),
    }
}

/// The project's own VCS kind, read from its last-known status — falls
/// back to `Git` only when no status has ever been read for it (the Freezer
/// never opens on a project that could not be read at all, so this is a
/// defensive default, not a real-world fallback this function expects to
/// take).
fn project_vcs_kind(
    state: &AppState,
    project_id: &knotra_vcs::ProjectId,
) -> knotra_vcs::model::status::VcsKind {
    state
        .workspace_status
        .as_ref()
        .and_then(|ws| ws.projects.iter().find(|ps| &ps.project_id == project_id))
        .map(|ps| ps.identity.vcs_kind)
        .unwrap_or(knotra_vcs::model::status::VcsKind::Git)
}

/// Maps a `FreezeNote` to its rendered "label: count" line (RFC-038 Stage 4
/// §1b's established convention — no plural forms needed). Exhaustive for
/// the same reason as `blocker_message`.
fn note_message(state: &AppState, note: &FreezeNote) -> String {
    match note {
        FreezeNote::UntrackedFiles(n) => format!("{} {n}", state.t("plain.release.note_untracked")),
    }
}

#[cfg(test)]
mod tests {
    use super::{blocker_message, impact_depended_on_by_line, tag_modal};
    use crate::config::AppConfig;
    use crate::state::AppState;
    use knotra_vcs::model::operation::{FreezeBlocker, FreezeOutcome};
    use knotra_vcs::{
        ConflictStatus, Project, ProjectId, ProjectStatus, RemoteStatus, RepositoryIdentity,
        VcsKind, WorkingTreeStatus, Workspace, WorkspaceStatus,
    };

    /// A state holding one project of the given VCS kind, with no other
    /// status fields relevant to `blocker_message`'s own lookup.
    fn state_with_one_project(vcs_kind: VcsKind) -> (AppState, ProjectId) {
        let mut state = AppState::new(AppConfig::default());
        let project = Project::new("svc", "/tmp");
        let id = project.id.clone();
        state.workspace = Some(Workspace {
            projects: vec![project],
            ..Workspace::new("Main")
        });
        state.workspace_status = Some(WorkspaceStatus {
            projects: vec![ProjectStatus {
                project_id: id.clone(),
                identity: RepositoryIdentity {
                    path: "/tmp".into(),
                    vcs_kind,
                },
                context: None,
                remote: RemoteStatus {
                    ahead: 0,
                    behind: 0,
                    upstream: None,
                },
                working_tree: WorkingTreeStatus {
                    uncommitted_count: 0,
                    untracked_count: 0,
                },
                conflict: ConflictStatus {
                    has_conflict: false,
                    conflict_count: None,
                    detection_unavailable: false,
                },
                refreshed_at: jiff::Timestamp::now(),
                read_error: None,
            }],
            last_refresh: None,
        });
        (state, id)
    }

    /// RFC-081 D4: the name field shows exactly one sentence per rule
    /// broken — the first one, through `NameProblem::message_key` — in
    /// both languages. `name_invalid` covers both the empty-name and the
    /// bad-character cases (D4's own order), so only one of the two is
    /// checked here; the field shows nothing at all for an empty name
    /// (no error until the user has typed), so a space is used instead.
    #[test]
    fn name_field_shows_one_sentence_per_rule_in_both_languages() {
        use iced_test::core::Size;

        let cases: &[(&str, &str)] = &[
            ("v1 2", "plain.release.name_invalid"),
            (".v1", "plain.release.name_edges"),
            ("a..b", "plain.release.name_double_dot"),
            ("a.lock", "plain.release.name_lock"),
        ];

        let size = Size::new(1100.0, 900.0);
        for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            for &(name, key) in cases {
                let mut state = AppState::new(AppConfig::default());
                state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
                state.freezer.freeze_name = name.to_owned();

                let ui_text = state.t(key).to_owned();
                let mut ui = crate::headless::simulator(tag_modal(&state), size);
                assert!(
                    ui.find(ui_text.as_str()).is_ok(),
                    "({locale:?}) name {name:?} must show {key:?}'s own sentence"
                );
            }
        }
    }

    /// RFC-081 Amendment A3 §3/A4 (Review 386 F3): the disabled "Run the
    /// ready check" button's own reason distinguishes an empty name from
    /// one that was typed but breaks a rule — `name_required` only while
    /// the field holds nothing, `name_fix` once it holds a broken name.
    #[test]
    fn ready_check_reason_is_name_fix_for_a_broken_name_and_name_required_only_while_empty_in_both_languages()
     {
        use iced_test::core::Size;

        let size = Size::new(1100.0, 900.0);
        for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            let name_required = state.t("plain.release.name_required").to_owned();
            let name_fix = state.t("plain.release.name_fix").to_owned();
            let name_double_dot = state.t("plain.release.name_double_dot").to_owned();

            // Empty name: name_required, never name_fix.
            state.freezer.freeze_name = String::new();
            {
                let mut ui = crate::headless::simulator(tag_modal(&state), size);
                assert!(
                    ui.find(name_required.as_str()).is_ok(),
                    "({locale:?}) an empty name must show name_required as the button's reason"
                );
                assert!(
                    ui.find(name_fix.as_str()).is_err(),
                    "({locale:?}) an empty name must never show name_fix"
                );
            }

            // A name typed but broken (two dots in a row): the field
            // shows name_double_dot, the button's reason is name_fix —
            // never name_required, since the field now holds text.
            state.freezer.freeze_name = "v1..2".to_owned();
            {
                let mut ui = crate::headless::simulator(tag_modal(&state), size);
                assert!(
                    ui.find(name_double_dot.as_str()).is_ok(),
                    "({locale:?}) \"v1..2\" must show the field's own name_double_dot sentence"
                );
                assert!(
                    ui.find(name_fix.as_str()).is_ok(),
                    "({locale:?}) \"v1..2\" must show name_fix as the button's reason"
                );
                assert!(
                    ui.find(name_required.as_str()).is_err(),
                    "({locale:?}) name_required must never show once the field holds text"
                );
            }
        }
    }

    /// RFC-073 A8 handoff Amendment A1 §1: one test per row of the release
    /// blocker table, in both languages — the Git and jj rows for
    /// `UncommittedChanges` must differ (Jujutsu's own release point is a
    /// bookmark on the working-copy commit, which *does* include
    /// uncommitted changes, so its text never says "would not include
    /// them").
    #[test]
    fn blocker_message_matches_the_table_in_both_languages_git_and_jj_differ() {
        let (en_git, git_id) = state_with_one_project(VcsKind::Git);
        let (en_jj, jj_id) = state_with_one_project(VcsKind::Jujutsu);
        let mut ja_git = AppState::new(AppConfig::default());
        ja_git.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
        ja_git.workspace_status = en_git.workspace_status.clone();
        ja_git.workspace = en_git.workspace.clone();
        let mut ja_jj = AppState::new(AppConfig::default());
        ja_jj.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
        ja_jj.workspace_status = en_jj.workspace_status.clone();
        ja_jj.workspace = en_jj.workspace.clone();

        assert_eq!(
            blocker_message(&en_git, &FreezeBlocker::UnresolvedConflict, &git_id),
            "Needs a choice: some files are not settled. Use Resolve on the dashboard."
        );
        assert_eq!(
            blocker_message(&ja_git, &FreezeBlocker::UnresolvedConflict, &git_id),
            "選択が必要：未解決のファイルがあります。ダッシュボードの「解決」で選んでください。"
        );

        assert_eq!(
            blocker_message(&en_git, &FreezeBlocker::ReadyToFinish, &git_id),
            "Ready to finish: one step is left. Resolve on the dashboard shows how."
        );
        assert_eq!(
            blocker_message(&ja_git, &FreezeBlocker::ReadyToFinish, &git_id),
            "完了待ち：最後の手順が残っています。ダッシュボードの「解決」で確認できます。"
        );

        let en_git_uncommitted =
            blocker_message(&en_git, &FreezeBlocker::UncommittedChanges, &git_id);
        let en_jj_uncommitted = blocker_message(&en_jj, &FreezeBlocker::UncommittedChanges, &jj_id);
        assert_eq!(
            en_git_uncommitted,
            "Uncommitted changes: the release point would not include them. Commit them first."
        );
        assert_eq!(en_jj_uncommitted, "Uncommitted changes: commit them first.");
        assert_ne!(en_git_uncommitted, en_jj_uncommitted);

        let ja_git_uncommitted =
            blocker_message(&ja_git, &FreezeBlocker::UncommittedChanges, &git_id);
        let ja_jj_uncommitted = blocker_message(&ja_jj, &FreezeBlocker::UncommittedChanges, &jj_id);
        assert_eq!(
            ja_git_uncommitted,
            "未コミットの変更があります。このままではリリースポイントに含まれません。先にコミットしてください。"
        );
        assert_eq!(
            ja_jj_uncommitted,
            "未コミットの変更があります。先にコミットしてください。"
        );
        assert_ne!(ja_git_uncommitted, ja_jj_uncommitted);
    }

    /// RFC-081 D6: `fix_some` now names the exact count, matching
    /// `fix_one`'s own "Fix 1 item before saving." — two blocked entries,
    /// in both languages.
    #[test]
    fn fix_some_names_the_blocked_count_in_both_languages() {
        use iced_test::core::Size;
        use knotra_vcs::model::operation::{FreezeValidation, FreezeValidationEntry};

        fn validation_ready_with_two_blocked(locale: knotra_ui::i18n::Locale) -> AppState {
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            state.freezer.phase =
                crate::state::freezer::FreezerPhase::ValidationReady(FreezeValidation {
                    freeze_name: "v1.0.0".to_owned(),
                    entries: vec![
                        FreezeValidationEntry {
                            project_id: ProjectId::new(),
                            project_name: "first-project".to_owned(),
                            notes: vec![],
                            blockers: vec![FreezeBlocker::UncommittedChanges],
                        },
                        FreezeValidationEntry {
                            project_id: ProjectId::new(),
                            project_name: "second-project".to_owned(),
                            notes: vec![],
                            blockers: vec![FreezeBlocker::UncommittedChanges],
                        },
                    ],
                });
            state
        }

        let size = Size::new(1100.0, 900.0);
        for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            let state = validation_ready_with_two_blocked(locale);
            let expected =
                crate::placeholders::fill(state.t("plain.release.fix_some"), &[("n", "2")]);
            let mut ui = crate::headless::simulator(tag_modal(&state), size);
            assert!(
                ui.find(expected.as_str()).is_ok(),
                "({locale:?}) the disabled Save reason must name the blocked count"
            );
        }
    }

    /// Task 145 §4: `impact_depended_on_by_line`'s own separator is the
    /// catalog's, not a literal `", "` -- "依存元: a、b" in Japanese, with
    /// one dependent project and with two.
    #[test]
    fn impact_depended_on_by_line_joins_with_the_catalogs_own_separator_in_both_languages() {
        let en = AppState::new(AppConfig::default());
        let mut ja = AppState::new(AppConfig::default());
        ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);

        let one = vec!["billing-service".to_owned()];
        let two = vec!["billing-service".to_owned(), "payments".to_owned()];

        assert_eq!(
            impact_depended_on_by_line(&en, &one),
            "Depended on by: billing-service"
        );
        assert_eq!(
            impact_depended_on_by_line(&en, &two),
            "Depended on by: billing-service, payments"
        );
        assert_eq!(
            impact_depended_on_by_line(&ja, &one),
            "依存元: billing-service"
        );
        assert_eq!(
            impact_depended_on_by_line(&ja, &two),
            "依存元: billing-service、payments"
        );
    }

    /// RFC-073 A8 handoff Amendment A4 §2 (Review 373 S2): renders
    /// `tag_modal`'s own result rows, in both languages, for a rolled-back
    /// run and a rollback-failed run, and asserts "Done"/"完了" never
    /// appears for the undone project, the right word does, the step's
    /// own catalog sentence is always visible, the tool's own reason
    /// (Amendment A2 §3) only is once "Show details" is open, and the
    /// rolled-back-failed project's recovery command is always visible.
    #[test]
    fn release_rows_never_call_a_rolled_back_project_done_in_both_languages() {
        use iced_test::core::Size;
        use knotra_vcs::model::operation::{
            FreezeProjectResult, FreezeResult, RecoveryHint, RecoverySituation,
        };

        fn rolled_back_state(locale: knotra_ui::i18n::Locale) -> AppState {
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            // RFC-081 Amendment A2 §3: the step is always shown
            // regardless; left false here to prove the tool's own
            // reason is not — it is evidence, behind this toggle.
            state.show_op_details = false;
            let second_id = ProjectId::new();
            state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
                freeze_name: "v1.0.0".to_owned(),
                project_results: vec![
                    FreezeProjectResult {
                        project_id: ProjectId::new(),
                        project_name: "first-project".to_owned(),
                        success: true,
                        commands_executed: vec!["git tag v1.0.0".to_owned()],
                        stdout: String::new(),
                        stderr: String::new(),
                        rollback_attempted: true,
                        rollback_succeeded: Some(true),
                        recovery_hint: None,
                        error_message: None,
                    },
                    FreezeProjectResult {
                        project_id: second_id.clone(),
                        project_name: "second-project".to_owned(),
                        success: false,
                        commands_executed: vec![],
                        stdout: String::new(),
                        stderr: "fatal: could not create tag\n".to_owned(),
                        rollback_attempted: false,
                        rollback_succeeded: None,
                        // Amendment A2 §2's own fallback: a real run
                        // never reaches this row without one.
                        recovery_hint: Some(RecoveryHint {
                            project_id: second_id,
                            situation: "could not save a release point for this project".to_owned(),
                            situation_kind: Some(RecoverySituation::ReleasePointNotSaved),
                            suggested_commands: vec![],
                            see_also: None,
                        }),
                        error_message: None,
                    },
                ],
                outcome: FreezeOutcome::RolledBack,
            });
            state
        }

        fn rollback_failed_state(locale: knotra_ui::i18n::Locale) -> AppState {
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            // RFC-081 D3: a failed project's reason and step are
            // always shown now, never gated behind Show details —
            // left false here on purpose to prove that.
            state.show_op_details = false;
            let first_id = ProjectId::new();
            state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
                freeze_name: "v1.0.0".to_owned(),
                project_results: vec![
                    FreezeProjectResult {
                        project_id: first_id.clone(),
                        project_name: "first-project".to_owned(),
                        success: true,
                        commands_executed: vec!["git tag v1.0.0".to_owned()],
                        stdout: String::new(),
                        stderr: String::new(),
                        rollback_attempted: true,
                        rollback_succeeded: Some(false),
                        recovery_hint: Some(RecoveryHint {
                            project_id: first_id,
                            situation: "rollback failed".to_owned(),
                            situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
                            suggested_commands: vec!["git tag -d v1.0.0".to_owned()],
                            see_also: None,
                        }),
                        error_message: None,
                    },
                    FreezeProjectResult {
                        project_id: ProjectId::new(),
                        project_name: "second-project".to_owned(),
                        success: false,
                        commands_executed: vec![],
                        stdout: String::new(),
                        stderr: "fatal: no repository\n".to_owned(),
                        rollback_attempted: false,
                        rollback_succeeded: None,
                        recovery_hint: None,
                        error_message: None,
                    },
                ],
                outcome: FreezeOutcome::RollbackFailed,
            });
            state
        }

        let size = Size::new(1100.0, 900.0);

        for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            let (done_word, failed_word, rolled_back_word, rollback_failed_word) = match locale {
                knotra_ui::i18n::Locale::En => ("Done", "Failed", "Rolled back", "Rollback failed"),
                knotra_ui::i18n::Locale::Ja => {
                    ("完了", "失敗", "ロールバック済み", "ロールバック失敗")
                }
            };

            let rb = rolled_back_state(locale);
            let mut ui = crate::headless::simulator(tag_modal(&rb), size);
            assert!(
                ui.find(done_word).is_err(),
                "({locale:?}) a rolled-back project must never be drawn {done_word:?}"
            );
            assert!(
                ui.find(rolled_back_word).is_ok(),
                "({locale:?}) the rolled-back project's row must show {rolled_back_word:?}"
            );
            assert!(
                ui.find(failed_word).is_ok(),
                "({locale:?}) the failed project's row must show {failed_word:?}"
            );
            // RFC-081 Amendment A2 §3 (Review 385 F2): the tool's own
            // reason is evidence, drawn only while "Show details" is
            // open — with details closed, as here, it must not be on
            // screen; the step's own catalog sentence is, instead.
            assert!(
                ui.find("fatal: could not create tag").is_err(),
                "({locale:?}) the failed project's own reason must not be visible with \
                 details closed"
            );
            assert!(
                ui.find(rb.t("plain.recovery.release_point_not_saved"))
                    .is_ok(),
                "({locale:?}) the failed project's own step, through the catalog, must always \
                 be visible"
            );
            // RFC-081 D6: `outcome_undone_hint` names "Failed" rather than
            // pointing at "highlighted" rows.
            assert!(
                ui.find(rb.t("plain.release.outcome_undone_hint")).is_ok(),
                "({locale:?}) the rolled-back outcome's own hint, through the catalog, must be \
                 visible"
            );

            // With details open, the reason appears too — after the step.
            let mut open_rb = rolled_back_state(locale);
            open_rb.show_op_details = true;
            let mut ui = crate::headless::simulator(tag_modal(&open_rb), size);
            assert!(
                ui.find("fatal: could not create tag").is_ok(),
                "({locale:?}) the reason must appear once details are open"
            );

            let rbf = rollback_failed_state(locale);
            let mut ui = crate::headless::simulator(tag_modal(&rbf), size);
            assert!(
                ui.find(done_word).is_err(),
                "({locale:?}) a rollback-failed project must never be drawn {done_word:?}"
            );
            assert!(
                ui.find(rollback_failed_word).is_ok(),
                "({locale:?}) the rollback-failed project's row must show {rollback_failed_word:?}"
            );
            assert!(
                ui.find("git tag -d v1.0.0").is_ok(),
                "({locale:?}) the recovery command must always be visible"
            );
            // RFC-081 D6: `outcome_partial`/`outcome_partial_hint` say
            // what to do with the command under each project, not point
            // at "highlighted items" or a vanished "Show details".
            assert!(
                ui.find(rbf.t("plain.release.outcome_partial")).is_ok(),
                "({locale:?}) the rollback-failed outcome's own title, through the catalog, \
                 must be visible"
            );
            assert!(
                ui.find(rbf.t("plain.release.outcome_partial_hint")).is_ok(),
                "({locale:?}) the rollback-failed outcome's own hint, through the catalog, must \
                 be visible"
            );
        }
    }

    /// RFC-080 D3: the command shown and the command copied are the exact
    /// same text — pressing Copy publishes `Message::CopyCommand` with
    /// exactly what `ui.find` found on screen, in both languages.
    #[test]
    fn result_row_copy_copies_exactly_the_shown_command_in_both_languages() {
        use crate::message::Message;
        use iced_test::core::Size;
        use knotra_vcs::model::operation::{
            FreezeProjectResult, FreezeResult, RecoveryHint, RecoverySituation,
        };

        fn rollback_failed_state(locale: knotra_ui::i18n::Locale) -> AppState {
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            // RFC-081 D3: a failed project's reason and step are
            // always shown now, never gated behind Show details —
            // left false here on purpose to prove that.
            state.show_op_details = false;
            let project_id = ProjectId::new();
            state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
                freeze_name: "v1.0.0".to_owned(),
                project_results: vec![FreezeProjectResult {
                    project_id: project_id.clone(),
                    project_name: "first-project".to_owned(),
                    success: true,
                    commands_executed: vec!["git tag v1.0.0".to_owned()],
                    stdout: String::new(),
                    stderr: String::new(),
                    rollback_attempted: true,
                    rollback_succeeded: Some(false),
                    recovery_hint: Some(RecoveryHint {
                        project_id,
                        // RFC-081 D5: a sentinel, deliberately different
                        // from the catalog's own sentence for this
                        // situation — this string must never appear on
                        // screen (`situation` is Copy log only).
                        situation: "SENTINEL-situation-never-drawn".to_owned(),
                        situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
                        suggested_commands: vec!["git tag -d v1.0.0".to_owned()],
                        see_also: None,
                    }),
                    error_message: None,
                }],
                outcome: FreezeOutcome::RollbackFailed,
            });
            state
        }

        for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            let rbf = rollback_failed_state(locale);
            let copy_label = rbf.t("plain.resolve.copy_command").to_owned();
            let size = Size::new(1100.0, 900.0);
            let mut ui = crate::headless::simulator(tag_modal(&rbf), size);

            assert!(
                ui.find(rbf.t("plain.recovery.release_point_not_removed"))
                    .is_ok(),
                "({locale:?}) the step's own sentence, through the catalog, must always be \
                 visible"
            );
            assert!(
                ui.find("SENTINEL-situation-never-drawn").is_err(),
                "({locale:?}) the raw `situation` string must never be drawn on screen"
            );
            assert!(
                ui.find("git tag -d v1.0.0").is_ok(),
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
                    copied, "git tag -d v1.0.0",
                    "({locale:?}) Copy must publish exactly the shown command text"
                ),
                other => panic!("({locale:?}) expected Message::CopyCommand, got {other:?}"),
            }

            // RFC-081 D3: unlike Get latest's and Change work area's
            // own result rows, this window never showed a project's raw
            // `commands_executed` list in `FreezerPhase::Done` at all
            // (confirmed by grep before removing "Show details" from
            // this branch's footer) — there is no deeper "tool's
            // message" here left to reveal with details open, so there
            // is nothing more to check with it open that isn't already
            // covered above with it closed.
        }
    }

    /// RFC-081 Amendment A2 §3: a sentinel `error_message` (`stderr`
    /// deliberately empty, forcing `reason_line`'s own fallback path)
    /// must not be on screen with details closed, and must appear once
    /// they are open — the step itself (through the catalog) is visible
    /// either way.
    #[test]
    fn a_sentinel_error_message_is_hidden_until_details_are_open_in_both_languages() {
        use iced_test::core::Size;
        use knotra_vcs::model::operation::{
            FreezeProjectResult, FreezeResult, RecoveryHint, RecoverySituation,
        };

        const SENTINEL: &str = "SENTINEL-error-message-never-shown-with-details-closed";

        fn state_with_details(locale: knotra_ui::i18n::Locale, show_op_details: bool) -> AppState {
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            state.show_op_details = show_op_details;
            let project_id = ProjectId::new();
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
                        situation: "unused".to_owned(),
                        situation_kind: Some(RecoverySituation::ReleasePointNotSaved),
                        suggested_commands: vec![],
                        see_also: None,
                    }),
                    error_message: Some(SENTINEL.to_owned()),
                }],
                outcome: FreezeOutcome::RolledBack,
            });
            state
        }

        for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            let closed = state_with_details(locale, false);
            let size = Size::new(1100.0, 900.0);
            let mut ui = crate::headless::simulator(tag_modal(&closed), size);
            assert!(
                ui.find(closed.t("plain.recovery.release_point_not_saved"))
                    .is_ok(),
                "({locale:?}) the step must be visible with details closed"
            );
            assert!(
                ui.find(SENTINEL).is_err(),
                "({locale:?}) the sentinel error_message must not be on screen with details \
                 closed"
            );

            let open = state_with_details(locale, true);
            let mut ui = crate::headless::simulator(tag_modal(&open), size);
            assert!(
                ui.find(SENTINEL).is_ok(),
                "({locale:?}) the sentinel error_message must appear once details are open"
            );
        }
    }
}
