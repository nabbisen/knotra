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
                let ready_to_finish_with_command =
                    detail.is_some() && vcs_kind == Some(VcsKind::Git) && operations.len() == 1;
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
    // (through Task 095) Escape and the scrim all send `StopCancelled`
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
    let ready_to_finish = git_actions_supported
        && !operations.is_empty()
        && detail_for_project(ops, project_id).is_some_and(|d| d.conflicted_files.is_empty());

    // RFC-077 Review 350 F2: a successful Stop already undid the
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
                if ready_to_finish {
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

                            // Task 097: a path and up to three buttons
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
                                // Handoff 058: same control, same weight,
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
                                    // RFC-071 Amendment A3 D14: this
                                    // sentence is the completing action for
                                    // a Jujutsu project — the prose
                                    // equivalent of the "Mark done" button
                                    // Git rows show beside it, so it is
                                    // `body`, read to act, not metadata.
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
    // Task 146: the control is now always shown for a Git project (never a
    // `Space` placeholder) — it is `reasoned_control_maybe`'s own disabled
    // reason, not the control's presence, that tells "zero" and "more than
    // one" operation in progress apart from "exactly one".
    //
    // RFC-077 Review 350 F2: a successful Stop is drawn too, since nothing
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
    // file left to choose among. RFC-077 Review 350 F2: nor is it a step
    // a successful Stop is still in — there is nothing left to open.
    let mut body = column![].spacing(14);
    if !ready_to_finish && !stopped_done {
        body = body.push(
            text(state.t("plain.resolve.instruction"))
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
            // 300px between them; see the Handoff 070 review request for
            // the row arithmetic this floor was set against.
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
    /// Jujutsu's hint or the no-evidence `None` case — a sentence, not a
    /// control. Owned rather than borrowed: `jj_finish_hint` builds it with
    /// `format!`, so there is no existing `&str` of the right lifetime to
    /// borrow (D4's "shape is yours" — this is the shape that avoids
    /// threading a lifetime through a value that is not always a borrow to
    /// begin with).
    Prose(String),
}

/// RFC-054 D4/R6/R7: the same exhaustive `Option<VcsKind>` match Handoff 065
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
            // Task 098 Amendment A1: built with the same helper and style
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
        // (RFC-046 D1's contract).
        Some(VcsKind::Jujutsu) => ThirdSlot::Prose(jj_finish_hint(state, file_path)),
        // Handoff 065: no evidence either way — the pre-RFC-045 message,
        // generic and therefore not asserting anything that could be false,
        // rather than guessing a specific command that might be wrong.
        None => ThirdSlot::Prose(state.t("plain.resolve.unsupported").to_owned()),
    }
}

/// RFC-045 D2, Handoff 065: `Option<VcsKind>`, not a bare `VcsKind` — there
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

/// RFC-045 D2/D4: names the completing action with this row's own file
/// path — `jj resolve <path>`, not a generic sentence — in place of the
/// discarded `ProjectConflictDetail.note` (D1). `resolve` and `jj` are not
/// in `FORBIDDEN_EN`; extracted from the match arm that calls it so its
/// wording is a plain string comparison in tests rather than something only
/// checkable by rendering an `Element`.
fn jj_finish_hint(state: &AppState, file_path: &str) -> String {
    format!(
        "{} `jj resolve {file_path}`",
        state.t("plain.resolve.jj_finish_hint")
    )
}

/// RFC-067 R3, extended by Task 146: the disabled reason for "Stop this fix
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
/// (fetched alongside the conflict detail — Task 146 §4) decides: exactly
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

/// The Git operations Task 146's background load fetched for `project_id`,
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

/// Moved from `overlays/mod.rs` (RFC-037 Stage 6, `131` §5) — its only
/// caller is `resolve_panel`, above, in this same file. `mod.rs`'s own
/// Stage 1 doc comment mistakenly justified keeping it there as "used by
/// more than one overlay"; that was corrected in review `131` and the move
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
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::state::OperationOwner;
    use knotra_vcs::{
        ConflictStatus, RemoteStatus, RepositoryIdentity, WorkingTreeStatus, WorkspaceStatus,
    };

    /// RFC-073 handoff Amendment A3 §3: a two-line stderr — the first line
    /// carries the label, the second gets an indent of the same width, not
    /// the left edge.
    #[test]
    fn labelled_line_strings_indents_every_line_after_the_first() {
        let lines =
            labelled_line_strings("stderr: ", "error: failed to push\nhint: try fetch first");
        assert_eq!(
            lines,
            vec![
                "stderr: error: failed to push".to_owned(),
                "        hint: try fetch first".to_owned(),
            ]
        );
    }

    fn status_for(project_id: ProjectId, vcs_kind: VcsKind) -> knotra_vcs::ProjectStatus {
        knotra_vcs::ProjectStatus {
            project_id,
            identity: RepositoryIdentity {
                path: "/tmp".into(),
                vcs_kind,
            },
            context: None,
            remote: RemoteStatus::default(),
            working_tree: WorkingTreeStatus::default(),
            conflict: ConflictStatus::default(),
            refreshed_at: jiff::Timestamp::now(),
            read_error: None,
        }
    }

    fn state_with_status(vcs_kind: VcsKind) -> (AppState, ProjectId) {
        let mut state = AppState::new(AppConfig::default());
        let project_id = ProjectId::new();
        state.workspace_status = Some(WorkspaceStatus {
            projects: vec![status_for(project_id.clone(), vcs_kind)],
            last_refresh: None,
        });
        (state, project_id)
    }

    /// RFC-045 D2/R6: this is the coverage half — a Jujutsu project's own
    /// recorded `VcsKind` must actually reach `conflict_vcs_kind_for_project`
    /// as `Jujutsu`, not merely happen to pair correctly with whichever arm
    /// a broken lookup fell into (the same coverage-vs-pairing distinction
    /// `062` drew for `label_en`).
    #[test]
    fn conflict_vcs_kind_for_project_reports_jujutsu_for_a_jj_project() {
        let (state, project_id) = state_with_status(VcsKind::Jujutsu);
        assert_eq!(
            conflict_vcs_kind_for_project(&state, &project_id),
            Some(VcsKind::Jujutsu)
        );
    }

    /// The Git-side counterpart — R3 requires Git rows stay unchanged, which
    /// starts with this refactored lookup still resolving Git projects to
    /// `VcsKind::Git` exactly as the bool it replaced did.
    #[test]
    fn conflict_vcs_kind_for_project_reports_git_for_a_git_project() {
        let (state, project_id) = state_with_status(VcsKind::Git);
        assert_eq!(
            conflict_vcs_kind_for_project(&state, &project_id),
            Some(VcsKind::Git)
        );
    }

    /// Handoff 065: a project the workspace knows about, but whose on-disk
    /// path has neither a `.git` nor a `.jj` marker — exactly what
    /// `missing_projects` tracks (RFC-046, `!VcsAdapter::repo_exists`), not
    /// a hypothetical. No `workspace_status` entry either, so this drives
    /// the fallback's on-disk check through a real empty directory rather
    /// than asserting the `None` branch in isolation.
    #[test]
    fn conflict_vcs_kind_for_project_reports_none_with_neither_marker_present() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let mut state = AppState::new(AppConfig::default());
        let project = knotra_vcs::Project::new("svc", tmp.path().to_string_lossy());
        let project_id = project.id.clone();
        state.workspace = Some(knotra_vcs::Workspace {
            projects: vec![project],
            ..knotra_vcs::Workspace::new("Test")
        });

        assert_eq!(conflict_vcs_kind_for_project(&state, &project_id), None);
    }

    /// Handoff 065: a project absent from both `workspace_status` and
    /// `workspace.projects` — the other no-evidence case named in `154` §3.
    #[test]
    fn conflict_vcs_kind_for_project_reports_none_when_absent_from_both_sources() {
        let state = AppState::new(AppConfig::default());
        let project_id = ProjectId::new();

        assert_eq!(conflict_vcs_kind_for_project(&state, &project_id), None);
    }

    /// The content half: the jj hint names the completing action and this
    /// row's own file path, not a generic sentence — the thing `note`
    /// (RFC-046 D1, deleted here) used to say and nothing since replaced.
    #[test]
    fn jj_finish_hint_names_the_command_with_the_files_path() {
        let state = AppState::new(AppConfig::default());
        let hint = jj_finish_hint(&state, "src/lib.rs");
        assert_eq!(hint, "Finish with: `jj resolve src/lib.rs`");
    }

    /// RFC-054 D4/R7: the classification the whole RFC exists to make
    /// assertable. Without `ThirdSlot` as a value, "Git gets a button, jj
    /// and `None` get prose" is only checkable by rendering the panel,
    /// which nobody working on this project can do. `matches!` only checks
    /// the variant, not the inner content — the content itself
    /// (`plain.resolve.mark_done`'s label, the jj hint's exact text) is
    /// already covered by other tests; this one is purely about which kind
    /// each `Option<VcsKind>` produces.
    #[test]
    fn third_slot_is_a_button_for_git_and_prose_for_jujutsu_and_none() {
        let state = AppState::new(AppConfig::default());
        let tokens = &state.theme.tokens;
        let project_id = ProjectId::new();

        assert!(matches!(
            third_slot_for(
                &state,
                tokens,
                Some(VcsKind::Git),
                &project_id,
                "src/lib.rs",
                iced::widget::Id::new("test")
            ),
            ThirdSlot::Button(_)
        ));
        assert!(matches!(
            third_slot_for(
                &state,
                tokens,
                Some(VcsKind::Jujutsu),
                &project_id,
                "src/lib.rs",
                iced::widget::Id::new("test")
            ),
            ThirdSlot::Prose(_)
        ));
        assert!(matches!(
            third_slot_for(
                &state,
                tokens,
                None,
                &project_id,
                "src/lib.rs",
                iced::widget::Id::new("test")
            ),
            ThirdSlot::Prose(_)
        ));
    }

    fn at_step(op: knotra_vcs::GitOperation) -> knotra_vcs::OperationInProgress {
        knotra_vcs::OperationInProgress::new(op, knotra_vcs::OperationStage::AtStep)
    }

    fn between_steps(op: knotra_vcs::GitOperation) -> knotra_vcs::OperationInProgress {
        knotra_vcs::OperationInProgress::new(op, knotra_vcs::OperationStage::BetweenSteps)
    }

    /// Task 146 §4: exactly one Git operation in progress, idle — "Stop
    /// this fix attempt" can be pressed.
    #[test]
    fn stop_control_reason_is_none_with_exactly_one_operation_in_progress() {
        let state = AppState::new(AppConfig::default());
        assert_eq!(
            stop_control_reason(&state, &[at_step(knotra_vcs::GitOperation::Merge)]),
            None
        );
    }

    /// RFC-077 A1: exactly one operation, but between its steps — Stop is
    /// disabled, with its own reason, distinct from every other case.
    #[test]
    fn stop_control_reason_names_steps_already_committed_between_steps() {
        let state = AppState::new(AppConfig::default());
        assert_eq!(
            stop_control_reason(
                &state,
                &[between_steps(knotra_vcs::GitOperation::CherryPick)]
            ),
            Some(state.t("plain.resolve.stop_steps_committed"))
        );
    }

    /// Task 146 §4: more than one Git operation in progress — disabled,
    /// naming that knotra will not guess which to stop.
    #[test]
    fn stop_control_reason_names_more_than_one_operation_in_progress() {
        let state = AppState::new(AppConfig::default());
        assert_eq!(
            stop_control_reason(
                &state,
                &[
                    at_step(knotra_vcs::GitOperation::Rebase),
                    at_step(knotra_vcs::GitOperation::CherryPick)
                ]
            ),
            Some(state.t("plain.resolve.stop_multiple_in_progress"))
        );
    }

    /// Task 146 §4: no Git operation in progress — disabled, with its own
    /// reason, distinct from "more than one".
    #[test]
    fn stop_control_reason_names_nothing_in_progress() {
        let state = AppState::new(AppConfig::default());
        assert_eq!(
            stop_control_reason(&state, &[]),
            Some(state.t("plain.resolve.stop_nothing_in_progress"))
        );
    }

    /// RFC-067 R3: any operation holding the lock — not necessarily this
    /// panel's own — disables it with the standard busy reason, the same
    /// text `smart_pull.rs`'s own busy gate shows, even with exactly one
    /// operation in progress (busy wins over the count — see
    /// `stop_control_reason`'s own doc comment for why).
    #[test]
    fn stop_control_reason_is_busy_while_interlock_is_held() {
        let mut state = AppState::new(AppConfig::default());
        state
            .operation_interlock
            .try_acquire(OperationOwner::SmartPullExecution)
            .expect("acquire lease");

        assert_eq!(
            stop_control_reason(&state, &[at_step(knotra_vcs::GitOperation::Merge)]),
            Some(state.t("plain.activity.busy"))
        );
    }

    /// RFC-077 D2/RFC-080 D1: `git -C <folder> <operation> --continue` for
    /// each of the five, as a whole string — no operation's command is
    /// built, or guessed, from anything but this one method. The folder
    /// itself is quoted only on `PowerShell` (Amendment A1: `/repo` does
    /// not start with a letter or `-`/`--` then a letter, so it is not
    /// structurally safe to leave unquoted there, even though it holds no
    /// character `is_safe_unquoted` itself disallows).
    #[test]
    fn finish_command_is_continue_for_every_operation() {
        use knotra_vcs::GitOperation;
        let folder = if cfg!(windows) { "'/repo'" } else { "/repo" };
        assert_eq!(
            GitOperation::Merge.finish_command("/repo"),
            format!("git -C {folder} merge --continue")
        );
        assert_eq!(
            GitOperation::CherryPick.finish_command("/repo"),
            format!("git -C {folder} cherry-pick --continue")
        );
        assert_eq!(
            GitOperation::Revert.finish_command("/repo"),
            format!("git -C {folder} revert --continue")
        );
        assert_eq!(
            GitOperation::Rebase.finish_command("/repo"),
            format!("git -C {folder} rebase --continue")
        );
        assert_eq!(
            GitOperation::Am.finish_command("/repo"),
            format!("git -C {folder} am --continue")
        );
    }

    /// RFC-080 D1: a folder with both a space and a `'` must still produce
    /// one `git -C` line with neither `cd ` nor `&&` in it.
    #[test]
    fn finish_command_has_no_cd_or_double_ampersand() {
        use knotra_vcs::GitOperation;
        let command = GitOperation::Rebase.finish_command("it's a folder");
        assert!(command.starts_with("git -C"));
        assert!(!command.contains("cd "));
        assert!(!command.contains("&&"));
    }

    /// RFC-077 D4: one whole sentence per operation, naming which one, in
    /// both languages — read via `GitOperation::stopped_message_key` and
    /// the catalog, never from `GitOperation`'s own `Display` (that word
    /// is for logs).
    #[test]
    fn stopped_message_is_one_whole_sentence_per_operation_in_both_languages() {
        use knotra_vcs::GitOperation;

        let en = AppState::new(AppConfig::default());
        let mut ja = AppState::new(AppConfig::default());
        ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);

        let cases = [
            (
                GitOperation::Merge,
                "Stopped. The project is back where it was before the merge.",
                "中断しました。マージを始める前の状態に戻りました。",
            ),
            (
                GitOperation::CherryPick,
                "Stopped. The project is back where it was before the cherry-pick.",
                "中断しました。チェリーピックを始める前の状態に戻りました。",
            ),
            (
                GitOperation::Revert,
                "Stopped. The project is back where it was before the revert.",
                "中断しました。リバートを始める前の状態に戻りました。",
            ),
            (
                GitOperation::Rebase,
                "Stopped. The project is back where it was before the rebase.",
                "中断しました。リベースを始める前の状態に戻りました。",
            ),
            (
                GitOperation::Am,
                "Stopped. The project is back where it was before the patches were applied.",
                "中断しました。パッチを適用する前の状態に戻りました。",
            ),
        ];

        for (op, expected_en, expected_ja) in cases {
            let key = op.stopped_message_key();
            assert_eq!(en.t(key), expected_en, "{op:?}'s English Stopped sentence");
            assert_eq!(ja.t(key), expected_ja, "{op:?}'s Japanese Stopped sentence");
        }
    }

    fn done_state(outcome: crate::state::conflict_ops::ConflictOutcome) -> (AppState, ProjectId) {
        let (mut state, project_id) = state_with_status(VcsKind::Git);
        state.conflict_ops.phase = crate::state::conflict_ops::ConflictPhase::Done {
            project_id: project_id.clone(),
            outcome,
        };
        (state, project_id)
    }

    /// RFC-077 Review 350 F2: a successful Stop already undid the
    /// operation — there is nothing left to open, and nothing left to
    /// stop. The Stopped state draws its banner and Show details, never
    /// the file-list instruction or the Stop control.
    #[test]
    fn stopped_outcome_draws_neither_the_instruction_nor_stop() {
        let (state, project_id) = done_state(crate::state::conflict_ops::ConflictOutcome::Stopped(
            knotra_vcs::GitOperation::Rebase,
        ));

        let mut ui = crate::headless::simulator(
            resolve_panel(&state, &project_id),
            iced_test::core::Size::new(1200.0, 800.0),
        );
        assert!(
            ui.find(state.t("plain.resolve.instruction")).is_err(),
            "the Stopped state must not draw \"Open each file, choose the final version…\""
        );
        assert!(
            ui.find(state.t("plain.resolve.stop_attempt")).is_err(),
            "the Stopped state must not draw a disabled \"Stop this fix attempt\""
        );
        assert!(
            ui.find(state.t("plain.resolve.stopped.rebase")).is_ok(),
            "the Stopped banner itself must still be drawn"
        );
    }

    /// A failure is not the same as a successful Stop — the mutation
    /// itself failed, and the operation it was trying to finish may still
    /// be in progress, so both stay exactly as they were before this
    /// commit.
    #[test]
    fn failed_outcome_still_draws_both_the_instruction_and_stop() {
        let (state, project_id) = done_state(crate::state::conflict_ops::ConflictOutcome::Failed {
            message_key: "plain.resolve.failed",
            result: None,
        });

        let mut ui = crate::headless::simulator(
            resolve_panel(&state, &project_id),
            iced_test::core::Size::new(1200.0, 800.0),
        );
        assert!(
            ui.find(state.t("plain.resolve.instruction")).is_ok(),
            "a Failed outcome must still draw the file-list instruction"
        );
        assert!(
            ui.find(state.t("plain.resolve.stop_attempt")).is_ok(),
            "a Failed outcome must still draw \"Stop this fix attempt\""
        );
    }
}
