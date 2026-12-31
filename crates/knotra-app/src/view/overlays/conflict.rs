//! 4. Conflict resolve panel (right-docked sheet) — RFC-037 Stage 2.
//!
//! Migrated off the hand-rolled `container`/`row`/`button(text("✕"))` chrome
//! onto RFC-034's overlay-host primitives (D1/D4). `modal_shell` was never
//! this file's shell — `resolve_panel` built its own — so nothing here
//! called it and nothing here needs to stop calling it.
//!
//! **`view.rs`'s `ActiveModal::Resolve` arm — its
//! `Sheet::new(el).at(SheetEdge::End).with_size(SheetSize::Half)` — is
//! untouched** (R7/D4: conflict resolution stays a sheet, not a dialog) —
//! this file only changes what `resolve_panel` returns *into* that mount
//! point, not how it is mounted.

use iced::{
    Alignment, Element, Length,
    widget::{Space, column, container, row, text},
};

use knotra_ui::widget::{
    NoticeTone, Tokens, Tone, body_badge_diameter, danger_control, danger_control_maybe,
    ghost_control, ghost_control_maybe, list, notice,
    overlay::{OverlayWidth, SurfaceSize, dialog_footer, surface},
    reasoned_control_maybe, status_badge, status_symbol, style,
};
use knotra_vcs::{ProjectId, VcsKind};

use crate::{
    message::{ConflictOpsMessage, Message},
    state::AppState,
};

/// RFC-075 stage 3 §3: this panel's own entry, for whichever phase
/// `project_id`'s conflict is in. Mirrors `resolve_panel`'s own phase
/// structure exactly (`ConfirmStop` first, then `Operating`/`Done`/the
/// file-list fallback), since the entry can only be right if it is
/// computed from the same facts the view itself branches on.
pub fn entry_id(state: &AppState, project_id: &ProjectId) -> Option<iced::widget::Id> {
    use crate::state::conflict_ops::ConflictPhase;

    let ops = &state.conflict_ops;

    if let ConflictPhase::ConfirmStop { project_id: id, .. } = &ops.phase
        && id == project_id
    {
        return Some(crate::view::ids::resolve::keep_fixing());
    }

    match &ops.phase {
        ConflictPhase::Operating { project_id: id, .. } if id == project_id => None,
        ConflictPhase::Done { project_id: id, .. } if id == project_id => {
            Some(crate::view::ids::resolve::done_close())
        }
        _ => {
            let detail = detail_for_project(ops, project_id);
            let vcs_kind = conflict_vcs_kind_for_project(state, project_id);
            let editor_configured = state.config.external_editor.is_some();
            let merge_tool_configured = state.config.external_merge_tool.is_some();

            // D2's rule: the first file's own first *reachable* control is
            // the entry — a disabled control is not a focus target
            // (`snora::design::control`'s own rule), so `operation::focus`
            // would silently land nowhere if this named one that press
            // gates away.
            let has_files = detail.is_some_and(|d| !d.conflicted_files.is_empty());
            if has_files {
                if editor_configured {
                    Some(crate::view::ids::resolve::open_in_editor(0))
                } else if merge_tool_configured {
                    Some(crate::view::ids::resolve::open_in_compare(0))
                } else if vcs_kind == Some(VcsKind::Git) {
                    Some(crate::view::ids::resolve::mark_done(0))
                } else {
                    Some(crate::view::ids::resolve::done_close())
                }
            } else {
                // RFC-077 D3: no dialog opens with focus on a
                // danger-styled control — "Stop this fix attempt" is
                // never this entry, even when enabled. "Ready to finish"
                // with exactly one operation (so `resolve_panel` draws
                // Copy) is the one exception to Close; every other case
                // here — not Git, no operation in progress, more than
                // one, or nothing fetched yet — has no Copy to offer, so
                // the entry is Close, mirroring `resolve_panel`'s own
                // `ready_to_finish` condition exactly.
                let operations = operations_for_project(state, project_id);
                // RFC-089 Amendment A3 D11: a failed read is never "ready
                // to finish" either, even with the file list empty and an
                // operation in progress.
                let ready_to_finish_with_command = detail.is_some_and(|d| d.read_error.is_none())
                    && vcs_kind == Some(VcsKind::Git)
                    && operations.len() == 1;
                Some(if ready_to_finish_with_command {
                    crate::view::ids::resolve::copy_command()
                } else {
                    crate::view::ids::resolve::done_close()
                })
            }
        }
    }
}

/// RFC-067: the message the panel's own Close controls, Escape and the
/// scrim all send for the given project's Resolve panel right now — `None`
/// while `Operating` (R5, unchanged), `StopCancelled` in `ConfirmStop`
/// (cancelling the confirmation means "keep fixing", not "close the
/// panel"), `PanelClosed` otherwise. `pub(crate)`: `app/focus_ops.rs`'s
/// `close_topmost_layer` calls this directly, so Escape and the scrim stay
/// exactly in step with this panel's own Close button and header close
/// without a second, independently-maintained copy of this match.
pub(crate) fn close_message(
    state: &AppState,
    project_id: &ProjectId,
) -> Option<ConflictOpsMessage> {
    match &state.conflict_ops.phase {
        crate::state::conflict_ops::ConflictPhase::Operating { .. } => None,
        crate::state::conflict_ops::ConflictPhase::ConfirmStop { project_id: id, .. }
            if id == project_id =>
        {
            Some(ConflictOpsMessage::StopCancelled)
        }
        _ => Some(ConflictOpsMessage::PanelClosed),
    }
}

pub fn resolve_panel<'a>(state: &'a AppState, project_id: &'a ProjectId) -> Element<'a, Message> {
    let tokens = &state.theme.tokens;
    let name = project_name_for(state, project_id);
    let ops = &state.conflict_ops;
    let vcs_kind = conflict_vcs_kind_for_project(state, project_id);
    let git_actions_supported = vcs_kind == Some(VcsKind::Git);
    let editor_configured = state.config.external_editor.is_some();
    let merge_tool_configured = state.config.external_merge_tool.is_some();

    // R5: the one invariant this migration must not drop. `close_msg` is
    // `None` while `Operating` — both the header close (via `surface`'s own
    // `on_close`) and the footer Close button below key off this same
    // value, so neither can ever be pressable during a non-cancellable
    // phase. See the review request for how this was checked.
    //
    // RFC-067: `ConfirmStop` is cancellable, but cancelling it must mean
    // "keep fixing", not "close the panel" — so the header close and
    // (through the same path as) Escape and the scrim all send `StopCancelled`
    // here, the same message "Keep fixing" sends. `close_message` is a
    // standalone function, not inlined here, because `focus_ops.rs`'s
    // `close_topmost_layer` needs the identical phase-dependent choice for
    // Escape/the scrim — one function computing it, not two copies that
    // could drift apart.
    let close_msg = close_message(state, project_id).map(Message::ConflictOps);

    let operations = operations_for_project(state, project_id);
    // RFC-077 D1/D2: "Ready to finish" — an operation is in progress, and
    // the same file list the sheet shows below is empty. Computed from
    // this phase's own `detail`, so it can never disagree with what the
    // file list (or its absence) actually shows.
    //
    // RFC-089 Amendment A3 D11: never true when the read itself failed —
    // an empty `conflicted_files` there means "unknown", not "none left".
    let ready_to_finish = git_actions_supported
        && !operations.is_empty()
        && detail_for_project(ops, project_id)
            .is_some_and(|d| d.read_error.is_none() && d.conflicted_files.is_empty());

    // RFC-077: a successful Stop already undid the
    // operation — "Open each file…" describes a step that is over, and
    // Stop itself has nothing left to stop (`stop_control_reason` would
    // only ever say so). A Failed outcome is different: the operation may
    // still be in progress (the mutation itself failed, not necessarily
    // the abort), so the list and Stop stay exactly as before this commit.
    let stopped_done = matches!(
        &ops.phase,
        crate::state::conflict_ops::ConflictPhase::Done {
            project_id: id,
            outcome: crate::state::conflict_ops::ConflictOutcome::Stopped(_),
        } if id == project_id
    );

    // RFC-067: the confirmation replaces the whole panel body, including
    // the file-list instruction line above it — that instruction ("Open
    // each file...") describes the step this phase is not in. Both the
    // footer (Keep fixing / Stop and discard edits) and the content differ
    // from every other phase, so this is handled before the shared
    // content/footer construction below rather than folded into it.
    if let crate::state::conflict_ops::ConflictPhase::ConfirmStop { project_id: id, .. } =
        &ops.phase
        && id == project_id
    {
        let body = column![
            text(state.t("plain.resolve.stop_confirm_title"))
                .size(snora::design::style::text::title_size(tokens)),
            text(state.t("plain.resolve.stop_confirm_body"))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
        ]
        .spacing(14);

        // RFC-033 Amendment A1: "Keep fixing" is this dialog's Cancel-by-
        // another-name; the danger action is its one Primary — together
        // on the right, Cancel first.
        let footer = dialog_footer(
            tokens,
            vec![],
            ghost_control(
                tokens,
                state.t("plain.resolve.stop_confirm_keep"),
                Message::ConflictOps(ConflictOpsMessage::StopCancelled),
                crate::view::ids::resolve::keep_fixing(),
            ),
            Some(danger_control(
                tokens,
                state.t("plain.resolve.stop_confirm_stop"),
                Message::ConflictOps(ConflictOpsMessage::AbortMergeRequested(project_id.clone())),
                crate::view::ids::resolve::stop(),
            )),
            None,
        );

        return knotra_ui::widget::focus_by_id_window(
            surface(
                tokens,
                SurfaceSize {
                    width: OverlayWidth::Large.resolve(state.window_width),
                    window_height: state.window_height,
                },
                format!("{} — {}", state.t("plain.resolve.title"), name),
                close_msg,
                crate::view::ids::resolve::close(),
                body,
                footer,
            ),
            &[],
        );
    }

    let content: Element<'_, Message> = match &ops.phase {
        crate::state::conflict_ops::ConflictPhase::Loading(id) if id == project_id => {
            text(state.t("plain.resolve.loading"))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
                .into()
        }
        crate::state::conflict_ops::ConflictPhase::Operating {
            project_id: id,
            action,
        } if id == project_id => column![
            text(action)
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
            // RFC-071 Amendment A3 D14: explains what's happening while an
            // operation runs — a status, read to understand.
            text(state.t("plain.resolve.working_hint"))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
        ]
        .spacing(8)
        .into(),
        crate::state::conflict_ops::ConflictPhase::Done {
            project_id: id,
            outcome,
        } if id == project_id => {
            use crate::state::conflict_ops::ConflictOutcome;

            // RFC-077 D4: `outcome` carries what happened instead of a
            // `success: bool` plus a pre-translated `message: String` — a
            // Stopped operation names its own one-of-five sentence (never
            // built from `GitOperation`'s `Display`; that word is for
            // logs), and a Failed outcome carries which of three distinct
            // reasons it was (the generic failure, or one of the two
            // dispatch-time "not available here" guards).
            let (tone, message, result) = match outcome {
                ConflictOutcome::Stopped(op) => {
                    (NoticeTone::Success, state.t(op.stopped_message_key()), None)
                }
                ConflictOutcome::Failed {
                    message_key,
                    result,
                } => (NoticeTone::Danger, state.t(message_key), result.as_ref()),
            };
            let banner = notice(
                tokens,
                tone,
                None,
                vec![message.to_owned()],
                Vec::new(),
                None,
                None,
            );

            let details_label = if state.show_op_details {
                state.t("plain.hide_details")
            } else {
                state.t("plain.show_details")
            };
            let mut result_col = column![
                banner,
                ghost_control(
                    tokens,
                    details_label,
                    Message::ToggleOpDetails,
                    crate::view::ids::resolve::details_toggle(),
                ),
            ]
            .spacing(8);

            // RFC-071 Amendment A3 D14: moved to `body` — raw tool
            // diagnostics (command/stdout/stderr/error) are read in order to
            // understand why an operation failed, the text a user opened
            // "Show details" to see. D14's `body_small` bucket is incidental
            // metadata only (timestamps, VCS kind, branch, counts, keyboard
            // hints); sitting behind a disclosure toggle is not that —
            // `text_outside_catalog_guard.rs`'s export-text exception is
            // about i18n routing, not text size, and does not apply here.
            if state.show_op_details
                && let Some(result) = result
            {
                for command in &result.commands_executed {
                    result_col = result_col.push(
                        text(format!("command: {command}"))
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
                    );
                }
                if !result.stdout.is_empty() {
                    result_col =
                        result_col.extend(labelled_lines(tokens, "stdout: ", &result.stdout));
                }
                if !result.stderr.is_empty() {
                    result_col =
                        result_col.extend(labelled_lines(tokens, "stderr: ", &result.stderr));
                }
                if let Some(error) = &result.error_message {
                    result_col = result_col.push(
                        text(format!("error: {error}"))
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
                    );
                }
            }

            result_col.into()
        }
        _ => {
            let detail = detail_for_project(ops, project_id);

            if let Some(detail) = detail {
                // RFC-089 Amendment A3 D11: asked first, before the
                // empty-list and "Ready to finish" checks below, since
                // neither is true when the read itself failed — an empty
                // `conflicted_files` here means "unknown", not "none
                // left".
                if let Some(read_error) = &detail.read_error {
                    let mut sentences = vec![state.t("plain.resolve.read_failed").to_owned()];
                    if let Some(reason) =
                        crate::view::reason_line(read_error, Some(read_error.as_str()))
                    {
                        sentences.push(reason.to_owned());
                    }
                    // RFC-089 Amendment A3 D13: Jujutsu's own extra line, last.
                    if vcs_kind == Some(VcsKind::Jujutsu) {
                        sentences.push(
                            state
                                .t("plain.resolve.jj_read_failed_needs_jujutsu")
                                .to_owned(),
                        );
                    }
                    notice(
                        tokens,
                        NoticeTone::Danger,
                        None,
                        sentences,
                        Vec::new(),
                        None,
                        None,
                    )
                } else if ready_to_finish {
                    ready_to_finish_content(state, tokens, project_id, operations)
                } else if detail.conflicted_files.is_empty() {
                    text(state.t("plain.resolve.no_files"))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens))
                        .into()
                } else {
                    let file_rows: Vec<Element<'_, Message>> = detail
                        .conflicted_files
                        .iter()
                        .enumerate()
                        .map(|(i, f)| {
                            let editor_id = crate::view::ids::resolve::open_in_editor(i);
                            let tool_id = crate::view::ids::resolve::open_in_compare(i);
                            let mark_id = crate::view::ids::resolve::mark_done(i);
                            let jj_copy_id = crate::view::ids::resolve::jj_copy_command(i);
                            let editor_reason = (!editor_configured)
                                .then_some(state.t("plain.resolve.editor_not_configured"));
                            let open_editor_msg =
                                editor_configured.then_some(Message::ConflictOps(
                                    ConflictOpsMessage::OpenInEditorRequested(f.path.clone()),
                                ));
                            let merge_tool_reason = (!merge_tool_configured)
                                .then_some(state.t("plain.resolve.merge_tool_not_configured"));
                            let open_merge_tool_msg =
                                merge_tool_configured.then_some(Message::ConflictOps(
                                    ConflictOpsMessage::OpenInMergeToolRequested(f.path.clone()),
                                ));

                            // A path and up to three buttons
                            // cannot share one line at the panel's
                            // narrowest width (seen at 1250px, the panel
                            // half that) — the path's `Fill` share shrank
                            // towards zero and iced does not clip text, so
                            // the path was drawn over "Open in editor",
                            // and "Mark done" was squeezed enough that its
                            // label (「完了として」 in Japanese) ran outside
                            // the button. So the name now has its own
                            // line, full width, wrapping rather than
                            // sharing space with anything:
                            // RFC-073 handoff Amendment A3 §1: an
                            // unresolved file is `danger`/alert, the same
                            // badge vocabulary every other status uses now,
                            // not a plain-text "!".
                            let line1 = row![
                                status_badge(
                                    tokens,
                                    Tone::Danger,
                                    &status_symbol::alert(),
                                    body_badge_diameter(tokens)
                                ),
                                text(&f.path)
                                    .size(snora::design::style::text::body_size(tokens))
                                    .line_height(snora::design::style::text::body_line_height(
                                        tokens
                                    ))
                                    .width(Length::Fill),
                            ]
                            .align_y(Alignment::Center)
                            .spacing(6);

                            // Line 2: indented 28px — the 22px glyph column
                            // plus line 1's own 6px spacing before the
                            // path — the same indent the prose line below
                            // already used, so both read as belonging to
                            // this file rather than as new list items.
                            // `.wrap()` (iced 0.14's `Row::wrap`): a button
                            // that does not fit moves to the next line
                            // instead of being squeezed, and every wrapped
                            // line inherits this row's own width (the
                            // panel's width minus the 28px indent), so
                            // continuation lines stay indented too.
                            // Amendment A5 §6: each button's own reason
                            // text ("Choose … in Settings first.") must
                            // wrap at its own column's width, not run on
                            // at its own natural single-line length — the
                            // `reasoned()` primitive itself stays
                            // `Length::Shrink` (every one of its nine
                            // other call sites across the app relies on
                            // that, most beside a `Space::new().width(
                            // Length::Fill)` spacer that would otherwise
                            // be squeezed), so each one is wrapped in its
                            // own `container(...).width(Length::Fill)`
                            // here instead — local to this one row.
                            // iced's layout threads the container's
                            // resolved width down as the content's own
                            // bound regardless of the content's `Shrink`
                            // policy, so the reason text wraps to it; two
                            // equal `Fill` columns split the row evenly,
                            // with this row's own `spacing(6)` as the gap
                            // between them.
                            let mut line2_controls = row![
                                // RFC-037 Stage 6: migrated onto the shared
                                // `reasoned` primitive. `style::secondary`
                                // matches the third slot's own weight when
                                // it is a button — both are peripheral row
                                // actions, not this phase's one completing
                                // action.
                                container(reasoned_control_maybe(
                                    tokens,
                                    state.t("plain.resolve.open_editor"),
                                    open_editor_msg,
                                    editor_reason,
                                    style::secondary,
                                    editor_id,
                                ))
                                .width(Length::Fill),
                                // Same control, same weight,
                                // same reasoned-disabled shape as the editor
                                // button beside it — an editor and a merge
                                // tool are different jobs, always shown,
                                // each with its own reason when
                                // unconfigured, rather than the row's shape
                                // depending on Settings.
                                container(reasoned_control_maybe(
                                    tokens,
                                    state.t("plain.resolve.open_merge_tool"),
                                    open_merge_tool_msg,
                                    merge_tool_reason,
                                    style::secondary,
                                    tool_id,
                                ))
                                .width(Length::Fill),
                            ]
                            .align_y(Alignment::Start)
                            .spacing(6);

                            let mut file_col = column![line1].spacing(4);
                            match third_slot_for(
                                state, tokens, vcs_kind, project_id, &f.path, mark_id,
                            ) {
                                ThirdSlot::Button(control) => {
                                    line2_controls = line2_controls.push(control);
                                    file_col = file_col.push(row![
                                        Space::new().width(Length::Fixed(28.0)),
                                        line2_controls.wrap(),
                                    ]);
                                }
                                ThirdSlot::Prose(sentence) => {
                                    file_col = file_col.push(row![
                                        Space::new().width(Length::Fixed(28.0)),
                                        line2_controls.wrap(),
                                    ]);
                                    // RFC-054 D3: the same 28px indent as
                                    // line 2, on its own full-width line
                                    // below it. Wraps rather than truncates
                                    // (§4): the sentence is the thing the
                                    // user needs to read, and this line
                                    // exists to give it room — `text`'s
                                    // default behaviour under a constrained
                                    // `Fill` width already wraps, so no
                                    // extra configuration is needed to get
                                    // that.
                                    file_col = file_col.push(row![
                                        Space::new().width(Length::Fixed(28.0)),
                                        text(sentence)
                                            .size(snora::design::style::text::body_size(tokens))
                                            .line_height(
                                                snora::design::style::text::body_line_height(
                                                    tokens
                                                )
                                            )
                                            .width(Length::Fill),
                                    ]);
                                }
                                // RFC-090 §4/D4: replaces the plain sentence
                                // this used to be (`jj resolve <path>`,
                                // baked into one `format!`ed string) with
                                // the label and a pasteable, Copy-able
                                // command — the same label text above
                                // `command_copy_row`, not folded into it,
                                // since the command itself is no longer
                                // prose. RFC-071 Amendment A3 D14's own
                                // point still holds: this is the
                                // completing action for a Jujutsu project,
                                // the equivalent of the "Mark done" button
                                // Git rows show beside it.
                                //
                                // RFC-089 Amendment A3 D13: the label was
                                // "Finish with:" (`plain.resolve.
                                // jj_finish_hint`) — not true, since saving
                                // the file already finishes it; this
                                // renamed key says what the command now is,
                                // another way, not the last step.
                                ThirdSlot::JujutsuCommand(command) => {
                                    file_col = file_col.push(row![
                                        Space::new().width(Length::Fixed(28.0)),
                                        line2_controls.wrap(),
                                    ]);
                                    file_col = file_col.push(row![
                                        Space::new().width(Length::Fixed(28.0)),
                                        column![
                                            text(state.t("plain.resolve.jj_run_in_terminal"))
                                                .size(snora::design::style::text::body_size(tokens))
                                                .line_height(
                                                    snora::design::style::text::body_line_height(
                                                        tokens
                                                    )
                                                ),
                                            crate::view::command_copy_row::command_copy_row(
                                                state, tokens, command, jj_copy_id,
                                            ),
                                        ]
                                        .spacing(2)
                                        .width(Length::Fill),
                                    ]);
                                }
                            }
                            file_col.into()
                        })
                        .collect();
                    // No inner `scrollable` here (unlike the original) —
                    // `surface`'s own body scrollable covers the whole
                    // `content` slot; nesting a second independently
                    // scrollable region inside it would be the same
                    // accessibility anti-pattern RFC-035 avoided elsewhere.
                    //
                    // RFC-071 D8a: the conflicted files are a list of
                    // items — one border line between adjacent files.
                    list(tokens, file_rows)
                }
            } else {
                text(state.t("plain.resolve.loading"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens))
                    .into()
            }
        }
    };

    // RFC-067 D2: danger-styled (this discards the user's edits) and
    // disabled with the standard busy reason while any operation holds the
    // lock — `smart_pull.rs`'s `start_reason` is the pattern this mirrors.
    // Sends `StopRequested`, not `AbortMergeRequested`: the first click
    // only opens the confirmation (D1); only "Stop and discard edits",
    // below, runs the abort.
    //
    // The control is now always shown for a Git project (never a
    // `Space` placeholder) — it is `reasoned_control_maybe`'s own disabled
    // reason, not the control's presence, that tells "zero" and "more than
    // one" operation in progress apart from "exactly one".
    //
    // RFC-077: a successful Stop is drawn too, since nothing
    // is in progress to stop any more — `stopped_done` keeps this control
    // out of the Stopped state entirely, matching the instruction line
    // below.
    // R3: the bare button — its reason, like Close's below, goes to
    // `dialog_footer`'s own single reason slot instead of a local
    // column, so neither one's reason can make it alone taller than its
    // siblings.
    let stop_reason = if git_actions_supported && !stopped_done {
        stop_control_reason(state, operations)
    } else {
        None
    };
    let stop_control: Element<'_, Message> = if git_actions_supported && !stopped_done {
        danger_control_maybe(
            tokens,
            state.t("plain.resolve.stop_attempt"),
            stop_reason.is_none().then_some(Message::ConflictOps(
                ConflictOpsMessage::StopRequested(project_id.clone()),
            )),
            crate::view::ids::resolve::stop_this_fix(),
        )
    } else {
        Space::new().width(Length::Fixed(0.0)).into()
    };

    // RFC-033 Amendment A1: "Stop this fix attempt" is another action on
    // the left — it opens `ConfirmStop` above, it is not this panel's own
    // Cancel/Primary pair. Close sits alone on the right.
    //
    // R1: `close_msg` is `None` only while `ConflictPhase::Operating`
    // (`close_message` above) — a jj project has no `stop_control` to
    // explain that on its own (`Space::new()` when `!git_actions_
    // supported`), so Close needs its own reason rather than relying on a
    // sibling that is not always there.
    //
    // R3: only one reason line exists in this footer — `close_reason`
    // first, since whenever it is `Some` the interlock is also busy, the
    // same cause `stop_reason`'s own "busy" branch would report, so the
    // two are never substantively different; `stop_reason` covers every
    // other cause (nothing in progress, more than one, steps already
    // committed) `close_reason` has no opinion on at all.
    let close_reason = close_msg.is_none().then(|| state.t("plain.activity.busy"));
    let footer_reason = close_reason.or(stop_reason);
    let footer = dialog_footer(
        tokens,
        vec![stop_control],
        ghost_control_maybe(
            tokens,
            state.t("action.close"),
            close_msg.clone(),
            crate::view::ids::resolve::done_close(),
        ),
        None,
        footer_reason,
    );

    // RFC-077 D2: "Open each file, choose the final version, then mark it
    // done." describes a step "Ready to finish" is not in — there is no
    // file left to choose among. RFC-077: nor is it a step
    // a successful Stop is still in — there is nothing left to open.
    //
    // RFC-089 D4: named for the one state the instruction actually fits,
    // rather than for every state it had been checked to not fit — those
    // two checks alone still let it through while loading, while an
    // operation runs, and after a failed one, where there was no file
    // list on screen yet (or ever again) for it to describe.
    let has_open_files_to_show = matches!(
        &ops.phase,
        crate::state::conflict_ops::ConflictPhase::Browsing { project_id: id, .. }
            if id == project_id
    ) && detail_for_project(ops, project_id)
        .is_some_and(|d| !d.conflicted_files.is_empty());
    let mut body = column![].spacing(14);
    if has_open_files_to_show {
        // RFC-089 Amendment A3 D13: "...then mark it done" is not true
        // for Jujutsu — saving the file is what finishes it there.
        let instruction_key = if vcs_kind == Some(VcsKind::Jujutsu) {
            "plain.resolve.jj_instruction"
        } else {
            "plain.resolve.instruction"
        };
        body = body.push(
            text(state.t(instruction_key))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
        );
    }
    let body = body.push(content);

    // RFC-075 stage 3 §1/§2: every control that disables itself when
    // pressed joins `reserved` so focus keeps the row it belongs to
    // rather than jumping to a neighbour (A2 §3) — the editor/merge-tool
    // controls never self-disable (their own `_configured` gate is a
    // Settings fact, not something their own press flips), but "Mark
    // done" removes its own row's file once fixed, which is a structural
    // removal `belongs_on`'s own neighbour rule already covers correctly,
    // not a disable — so nothing here is `reserved`.
    knotra_ui::widget::focus_by_id_window(
        surface(
            tokens,
            // RFC-051 D4: was Small — 400px, chosen when each file row held
            // one control. It now holds up to three (editor, comparison
            // tool, mark-done or the Jujutsu hint), which need roughly
            // 300px between them, which this floor was set to fit.
            SurfaceSize {
                width: OverlayWidth::Large.resolve(state.window_width),
                window_height: state.window_height,
            },
            format!("{} — {}", state.t("plain.resolve.title"), name),
            close_msg,
            crate::view::ids::resolve::close(),
            body,
            footer,
        ),
        &[],
    )
}

/// RFC-073 handoff Amendment A3 §3: `content`'s own lines, the first
/// carrying `label` and every later one an indent of the same width — a
/// multi-line `stdout`/`stderr` (Git's "hint: " lines, for one) stays
/// aligned under the first line instead of starting at this panel's left
/// edge, the same bug `history.rs`'s stderr preview had. `label` is
/// `"stdout: "`/`"stderr: "`, both 8 characters, so one indent width serves
/// either. Split out from [`labelled_lines`] as its own pure function so
/// the indent rule is testable without building an `Element`.
fn labelled_line_strings(label: &str, content: &str) -> Vec<String> {
    let indent = " ".repeat(label.chars().count());
    content
        .lines()
        .enumerate()
        .map(|(i, line)| {
            let prefix = if i == 0 { label } else { indent.as_str() };
            format!("{prefix}{line}")
        })
        .collect()
}

/// [`labelled_line_strings`], each line its own `text`.
fn labelled_lines<'a>(
    tokens: &Tokens,
    label: &'static str,
    content: &str,
) -> Vec<Element<'a, Message>> {
    labelled_line_strings(label, content)
        .into_iter()
        .map(|line| {
            text(line)
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
                .into()
        })
        .collect()
}

/// RFC-054 D4: the conflicted-file row's third slot, as a value rather than
/// something implied by which match arm happened to build which widget.
/// Neither this project nor its reviewer can render this panel, so without
/// this enum "prose and buttons are laid out differently" would only be
/// checkable by looking at it — with it, R7's test asserts the
/// classification directly and only the pixels stay unverifiable.
enum ThirdSlot<'a> {
    /// Git: a real completing action, styled like `plain.resolve.open_editor`
    /// and `plain.resolve.open_merge_tool` beside it — stays inline on the
    /// row (D1/R1).
    Button(Element<'a, Message>),
    /// The no-evidence `None` case — a sentence, not a control. Owned
    /// rather than borrowed, same reason as [`JujutsuCommand`](Self::
    /// JujutsuCommand) below.
    Prose(String),
    /// RFC-090 §4/D4: Jujutsu's own completing action — a real, pasteable
    /// `jj resolve 'root-file:"<path>"'` (or its PowerShell fallback),
    /// not a sentence with the command folded into it. The caller renders
    /// this with `command_copy_row`, under its own label
    /// (`plain.resolve.jj_run_in_terminal`, RFC-089 Amendment A3 D13: "another
    /// way", not the last step — saving the file is what finishes it).
    /// Owned: `jj_resolve_file_command` builds it with `format!`, so there
    /// is no existing `&str` of the right lifetime to borrow.
    JujutsuCommand(String),
}

/// RFC-054 D4/R6/R7: the same exhaustive `Option<VcsKind>` match RFC-045
/// built for `mark_control`, now returning the row's third-slot *kind*
/// rather than a pre-laid-out `Element` — `resolve_panel` decides where each
/// kind goes (D1-D3), this function only decides which kind a project gets.
/// Still exhaustive, still wildcard-free: a third `VcsKind` is a compile
/// error here exactly as it was before this handoff.
fn third_slot_for<'a>(
    state: &'a AppState,
    tokens: &Tokens,
    vcs_kind: Option<VcsKind>,
    project_id: &ProjectId,
    file_path: &str,
    id: iced::widget::Id,
) -> ThirdSlot<'a> {
    match vcs_kind {
        Some(VcsKind::Git) => {
            // Amendment A1: built with the same helper and style
            // as its neighbours ("Open in editor", "Open in comparison
            // tool") — a bare `iced::widget::button` with a literal
            // `.height(36.0)` and an uncentred label used to make this
            // button shorter than those neighbours, with its label
            // sitting against the top edge (in Japanese, 「完了としてマーク」
            // touched the border). `button_label_guard` never saw it: the
            // guard only knew the two height constants, not a numeric
            // literal.
            ThirdSlot::Button(knotra_ui::widget::secondary_control(
                tokens,
                state.t("plain.resolve.mark_done"),
                Message::ConflictOps(ConflictOpsMessage::MarkResolvedRequested {
                    project_id: project_id.clone(),
                    file_path: file_path.to_owned(),
                }),
                id,
            ))
        }
        // D1 deleted `ProjectConflictDetail.note`, the VCS layer's discarded
        // English sentence for this same slot — the completing action is
        // computed here instead, from `VcsKind` plus this row's own file
        // path, so it is never English-only prose baked into a record
        // (RFC-046 D1's contract). RFC-090 §4/D4: now a real command
        // (`knotra_vcs::jj_resolve_file_command`), not a sentence naming
        // one — `project_path_for` is the same lookup `finish_command`
        // (RFC-080 D1) already uses for `git -C <folder>`.
        Some(VcsKind::Jujutsu) => ThirdSlot::JujutsuCommand(knotra_vcs::jj_resolve_file_command(
            &project_path_for(state, project_id),
            file_path,
        )),
        // RFC-045: no evidence either way — the pre-RFC-045 message,
        // generic and therefore not asserting anything that could be false,
        // rather than guessing a specific command that might be wrong.
        None => ThirdSlot::Prose(state.t("plain.resolve.unsupported").to_owned()),
    }
}

/// RFC-045 D2: `Option<VcsKind>`, not a bare `VcsKind` — there
/// is no value in a two-variant enum that means "I could not tell," and this
/// function sometimes cannot tell. `None` covers exactly the cases the old
/// Git-only bool this replaced had no evidence for: a project in neither
/// `workspace_status` nor `workspace.projects`, and a project present in
/// `workspace.projects` whose path has neither a `.git` nor a `.jj` marker
/// (the state `missing_projects` tracks, `!VcsAdapter::repo_exists`,
/// RFC-046). `Some(Jujutsu)` is returned whenever `.jj` is a directory,
/// including a colocated repo that also has `.git` — a `.jj` marker is
/// still evidence, so this is not a no-evidence case. Every reachable
/// outcome now either matches the pre-RFC-045 boolean exactly (`Some(Git)`
/// where it was `true`, `Some(Jujutsu)`/`None` both where it was `false`,
/// collapsed there because that old bool never distinguished "confirmed
/// Jujutsu" from "unknown") or is the new distinction RFC-045 exists to
/// draw — with no appeal to how rarely the no-evidence path is reached,
/// because `mark_control`'s `None` arm renders the same generic,
/// nothing-asserted message the bool's `false` case always rendered.
fn conflict_vcs_kind_for_project(state: &AppState, project_id: &ProjectId) -> Option<VcsKind> {
    state
        .workspace_status
        .as_ref()
        .and_then(|ws| {
            ws.projects
                .iter()
                .find(|status| &status.project_id == project_id)
        })
        .map(|status| status.identity.vcs_kind)
        .or_else(|| {
            state
                .workspace
                .as_ref()
                .and_then(|ws| ws.projects.iter().find(|project| &project.id == project_id))
                .and_then(|project| {
                    let path = std::path::Path::new(&project.path);
                    if path.join(".jj").is_dir() {
                        Some(VcsKind::Jujutsu)
                    } else if path.join(".git").exists() {
                        Some(VcsKind::Git)
                    } else {
                        None
                    }
                })
        })
}

/// RFC-067 R3: the disabled reason for "Stop this fix
/// attempt", `None` when it can be pressed — extracted so this is
/// assertable without rendering, the way `third_slot_for` below already is.
/// Mirrors `smart_pull.rs`'s `start_reason`/`select_mode_reason` in
/// `toolbar.rs`: a pure function returning the same localized text the
/// button would show, not a bool, so a test reads the reason it actually
/// gets rather than re-deriving it.
///
/// Busy wins over the operation count: while the interlock is held
/// elsewhere, knotra cannot tell the user which Git operation it would stop
/// even if it already fetched one (another write could be mid-flight), so
/// the generic "busy" reason is the honest one. Once idle, `operations`
/// (fetched alongside the conflict detail) decides: exactly
/// one *at a step* is enabled; zero or more than one are each their own
/// whole sentence; exactly one *between steps* (RFC-077 A1) is its own
/// sentence too — some of its steps are already committed, so Stop cannot
/// undo them.
fn stop_control_reason<'a>(
    state: &'a AppState,
    operations: &[knotra_vcs::OperationInProgress],
) -> Option<&'a str> {
    if state.operation_interlock.is_busy() {
        return Some(state.t("plain.activity.busy"));
    }
    match operations {
        [one] if one.stage == knotra_vcs::OperationStage::AtStep => None,
        [_one] => Some(state.t("plain.resolve.stop_steps_committed")),
        [] => Some(state.t("plain.resolve.stop_nothing_in_progress")),
        _ => Some(state.t("plain.resolve.stop_multiple_in_progress")),
    }
}

/// The Git operations this view's background load fetched for `project_id`,
/// alongside its conflict detail — empty when nothing has been fetched yet
/// (`Loading`, or a phase for a different project), never an I/O call from
/// this view function itself.
fn operations_for_project<'a>(
    state: &'a AppState,
    project_id: &ProjectId,
) -> &'a [knotra_vcs::OperationInProgress] {
    state
        .conflict_ops
        .operations
        .get(project_id)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

/// Moved from `overlays/mod.rs` (RFC-037 Stage 6) — its only
/// caller is `resolve_panel`, above, in this same file. `mod.rs`'s own
/// Stage 1 doc comment mistakenly justified keeping it there as "used by
/// more than one overlay"; that was corrected later, and the move
/// deferred to this stage so it wouldn't bury a relocation inside an
/// unverifiable migration diff.
fn project_name_for(state: &AppState, id: &ProjectId) -> String {
    state
        .workspace
        .as_ref()
        .and_then(|ws| ws.projects.iter().find(|p| &p.id == id))
        .map(|p| p.name.clone())
        .unwrap_or_else(|| id.to_string())
}

/// RFC-080 D1: the folder `finish_command` needs to build `git -C <folder>
/// <op> --continue` — same lookup shape as [`project_name_for`], above.
fn project_path_for(state: &AppState, id: &ProjectId) -> String {
    state
        .workspace
        .as_ref()
        .and_then(|ws| ws.projects.iter().find(|p| &p.id == id))
        .map(|p| p.path.clone())
        .unwrap_or_default()
}

/// This phase's own conflict detail for `project_id` — `Browsing`'s own
/// copy while that is the active phase, `cached` otherwise (Operating and
/// Done both keep the pre-mutation detail around under the same key, so a
/// stale read never shows a file that was just marked done). Shared by
/// `resolve_panel`'s "Ready to finish" check and its file-list fallback
/// content, which both need the exact same answer to the exact same
/// question.
fn detail_for_project<'a>(
    ops: &'a crate::state::conflict_ops::ConflictOpsState,
    project_id: &ProjectId,
) -> Option<&'a knotra_vcs::ProjectConflictDetail> {
    match &ops.phase {
        crate::state::conflict_ops::ConflictPhase::Browsing {
            project_id: id,
            detail,
        } if id == project_id => Some(detail),
        _ => ops.cached.get(project_id),
    }
}

/// RFC-077 D2/A1: "Ready to finish"'s own content — the headline, then
/// either the one operation's finish command and Copy, or (more than one
/// operation in progress) the same reason `stop_control_reason` would give
/// for Stop, since knotra cannot guess which command to offer either.
/// `operations` empty is not reachable here: `resolve_panel` only takes
/// this branch when it is not.
fn ready_to_finish_content<'a>(
    state: &'a AppState,
    tokens: &Tokens,
    project_id: &ProjectId,
    operations: &[knotra_vcs::OperationInProgress],
) -> Element<'a, Message> {
    let mut col = column![
        text(state.t("plain.resolve.ready_to_finish"))
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens)),
    ]
    .spacing(8);

    match operations {
        [one] => {
            let folder = project_path_for(state, project_id);
            let command = one.operation.finish_command(&folder);
            col = col.push(
                text(command.clone())
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
            );
            col = col.push(ghost_control(
                tokens,
                state.t("plain.resolve.copy_command"),
                Message::ConflictOps(ConflictOpsMessage::CopyFinishCommandRequested(command)),
                crate::view::ids::resolve::copy_command(),
            ));
        }
        _ => {
            col = col.push(
                text(state.t("plain.resolve.finish_or_stop_multiple_in_progress"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
            );
        }
    }

    col.into()
}

#[cfg(test)]
mod tests;
