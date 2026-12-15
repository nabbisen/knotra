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
    Alignment, Element, Length,
    widget::{Space, column, row, text},
};

use knotra_ui::widget::{
    Tone, body_badge_diameter, ghost_control, guided_field_entry, list,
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
                text(state.t("detail.loading"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
                // RFC-071 Amendment A3 D14: instructional guidance, read to
                // understand what to do next — `body`.
                text(state.t("plain.switch.loading_hint"))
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
                    let candidate_btn = iced::widget::button(label)
                        .width(Length::Fill)
                        .on_press_maybe(press)
                        .style(move |_theme, status| {
                            style::with_focus_ring(&t, is_highlighted, style::ghost(&t, status))
                        });
                    let mut row_col = column![candidate_btn];
                    if let Some(reason_key) = reason_key {
                        // RFC-071 Amendment A3 D14: a reason — `body`.
                        row_col = row_col.push(
                            text(state.t(reason_key))
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens)),
                        );
                    }
                    candidate_rows.push(row_col.spacing(2).into());
                }
                // No inner `scrollable` around the candidate list (unlike
                // the pre-migration `.height(Length::Fixed(220.0))` box) —
                // `surface()`'s own body scrollable now covers the whole
                // body, same reasoning as Stage 2/3 (review `132` §4).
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
            let caution = if let Some(reason_key) = disabled_reason_key {
                state.t(reason_key)
            } else if *is_dirty {
                state.t("plain.switch.dirty_hint")
            } else {
                state.t("plain.no_next_step")
            };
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

            (
                column![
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
                    // A caution/reason the user must read before confirming
                    // — `body`.
                    text(caution)
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                ]
                .spacing(12)
                .into(),
                footer,
            )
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
            let (title, body, badge) = if result.operation_result.success {
                (
                    state.t("plain.switch.done_title"),
                    state.t("plain.no_next_step").to_owned(),
                    (Tone::Success, status_symbol::all_set()),
                )
            } else {
                // RFC-081 Amendment A2 §3 (Review 385 F2): the body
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

            let mut detail_col = column![
                row![
                    status_badge(tokens, badge.0, &badge.1, body_badge_diameter(tokens)),
                    text(title).size(snora::design::style::text::title_size(tokens)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                // RFC-071 Amendment A3 D14: moved to `body` — same reasoning
                // as the `Switching` phase above: the target name is this
                // line's own content, not a detail beside another name.
                text(result.target.as_str())
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
                text(body)
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
            ]
            .spacing(8);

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
                        cmd,
                        crate::view::ids::context_switch::copy_command(
                            &result.project_id,
                            cmd_index,
                        ),
                    ));
                }
            }
            // RFC-081 Amendment A2 §3 (Review 385 F2): the tool's own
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
                        text(format!("  {}", cmd))
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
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
mod tests {
    use super::switch_modal;
    use crate::config::AppConfig;
    use crate::message::Message;
    use crate::state::AppState;
    use crate::state::context::ContextPhase;
    use iced_test::core::Size;
    use knotra_vcs::ProjectId;
    use knotra_vcs::model::operation::{
        ContextSwitchResult, ProjectOperationOutcome, ProjectOperationResult, RecoveryHint,
        RecoverySituation,
    };

    fn switch_failed_state(locale: knotra_ui::i18n::Locale) -> AppState {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        // RFC-081 D3: the step's own command is always shown now, never
        // gated behind Show details — left false here on purpose to
        // prove that.
        state.show_op_details = false;
        let project_id = ProjectId::new();
        state.context_ops.phase = ContextPhase::Done(ContextSwitchResult {
            project_id: project_id.clone(),
            project_name: "svc".to_owned(),
            target: "feature/foo".to_owned(),
            operation_result: ProjectOperationResult {
                project_id: project_id.clone(),
                project_name: Some("svc".to_owned()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec!["git switch --force feature/foo".to_owned()],
                stdout: String::new(),
                stderr: "fatal: could not switch\n".to_owned(),
                exit_code: Some(1),
                error_message: None,
            },
            recovery_hint: Some(RecoveryHint {
                project_id,
                // RFC-081 D5: a sentinel, deliberately different from
                // the catalog's own sentence for this situation — this
                // string must never appear on screen (`situation` is
                // Copy log only).
                situation: "SENTINEL-situation-never-drawn".to_owned(),
                situation_kind: Some(RecoverySituation::SwitchFailed),
                suggested_commands: vec!["git switch feature/foo".to_owned()],
                see_also: None,
            }),
        });
        state
    }

    /// RFC-080 D3: Change work area's own result shows the recovery
    /// command and Copy copies exactly that text, in both languages.
    #[test]
    fn switch_failed_copy_copies_exactly_the_shown_command_in_both_languages() {
        for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            let state = switch_failed_state(locale);
            let copy_label = state.t("plain.resolve.copy_command").to_owned();
            let size = Size::new(900.0, 700.0);
            let mut ui = crate::headless::simulator(switch_modal(&state), size);

            assert!(
                ui.find("git switch feature/foo").is_ok(),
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
                    copied, "git switch feature/foo",
                    "({locale:?}) Copy must publish exactly the shown command text"
                ),
                other => panic!("({locale:?}) expected Message::CopyCommand, got {other:?}"),
            }
        }
    }

    /// RFC-081 Amendment A2 §3 (Review 385 F2): Change work area's body
    /// shows no tool text, with details closed or open — only the
    /// step's own sentence, drawn once, as the body itself. The real
    /// reason (here, `stderr`'s own first line) is evidence, shown only
    /// once "Show details" is open, after the step.
    #[test]
    fn switch_failed_shows_the_step_always_the_real_reason_only_with_details_open_in_both_languages()
     {
        for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            let state = switch_failed_state(locale);
            let size = Size::new(900.0, 700.0);
            let mut ui = crate::headless::simulator(switch_modal(&state), size);

            assert!(
                ui.find("fatal: could not switch").is_err(),
                "({locale:?}) the real reason must not be shown with Show details closed"
            );
            let step_sentence = crate::placeholders::fill(
                state.t("plain.recovery.switch_failed"),
                &[("target", "feature/foo")],
            );
            assert!(
                ui.find(step_sentence.as_str()).is_ok(),
                "({locale:?}) the step's own sentence, through the catalog, must always be \
                 visible"
            );
            assert!(
                ui.find("SENTINEL-situation-never-drawn").is_err(),
                "({locale:?}) the raw `situation` string must never be drawn on screen"
            );
            assert!(
                ui.find(state.t("plain.switch.failed_hint")).is_err(),
                "({locale:?}) the old generic filler must not appear when a real step exists"
            );
            assert!(
                ui.find("git switch --force feature/foo").is_err(),
                "({locale:?}) the raw executed command stays behind Show details"
            );

            // With details open, the step stays, the real reason
            // appears (after the step), and the raw executed command
            // also appears.
            let mut open_state = switch_failed_state(locale);
            open_state.show_op_details = true;
            let mut ui = crate::headless::simulator(switch_modal(&open_state), size);
            assert!(
                ui.find(step_sentence.as_str()).is_ok(),
                "({locale:?}) the step's own sentence must still be visible with details open"
            );
            assert!(
                ui.find("fatal: could not switch").is_ok(),
                "({locale:?}) the real reason must appear once details are open"
            );
            assert!(
                ui.find("  git switch --force feature/foo").is_ok(),
                "({locale:?}) the raw executed command must show with details open"
            );
        }
    }

    /// RFC-081 Amendment A2 §3: a sentinel `error_message` (`stderr`
    /// deliberately empty, forcing `reason_line`'s own fallback path)
    /// must not be on screen with details closed, and must appear once
    /// they are open — the step itself (through the catalog) is visible
    /// either way.
    #[test]
    fn a_sentinel_error_message_is_hidden_until_details_are_open_in_both_languages() {
        use crate::state::context::ContextPhase;
        use iced_test::core::Size;
        use knotra_vcs::ProjectId;
        use knotra_vcs::model::operation::{
            ContextSwitchResult, ProjectOperationOutcome, ProjectOperationResult, RecoveryHint,
            RecoverySituation,
        };

        const SENTINEL: &str = "SENTINEL-error-message-never-shown-with-details-closed";

        fn state_with_details(locale: knotra_ui::i18n::Locale, show_op_details: bool) -> AppState {
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            state.show_op_details = show_op_details;
            let project_id = ProjectId::new();
            state.context_ops.phase = ContextPhase::Done(ContextSwitchResult {
                project_id: project_id.clone(),
                project_name: "svc".to_owned(),
                target: "feature/foo".to_owned(),
                operation_result: ProjectOperationResult {
                    project_id: project_id.clone(),
                    project_name: Some("svc".to_owned()),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                    error_message: Some(SENTINEL.to_owned()),
                },
                recovery_hint: Some(RecoveryHint {
                    project_id,
                    situation: "unused".to_owned(),
                    situation_kind: Some(RecoverySituation::SwitchFailed),
                    suggested_commands: vec![],
                    see_also: None,
                }),
            });
            state
        }

        for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            let closed = state_with_details(locale, false);
            let size = Size::new(900.0, 700.0);
            let mut ui = crate::headless::simulator(switch_modal(&closed), size);
            let step_sentence = crate::view::situation_sentence(
                &closed,
                RecoverySituation::SwitchFailed,
                Some("feature/foo"),
            );
            assert!(
                ui.find(step_sentence.as_str()).is_ok(),
                "({locale:?}) the step must be visible with details closed"
            );
            assert!(
                ui.find(SENTINEL).is_err(),
                "({locale:?}) the sentinel error_message must not be on screen with details \
                 closed"
            );

            let open = state_with_details(locale, true);
            let mut ui = crate::headless::simulator(switch_modal(&open), size);
            assert!(
                ui.find(SENTINEL).is_ok(),
                "({locale:?}) the sentinel error_message must appear once details are open"
            );
        }
    }
}
