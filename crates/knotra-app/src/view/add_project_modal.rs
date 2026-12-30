//! RFC-0021 Phase 5 — Guided "Add project folder" dialog; RFC-076 stage 2
//! adds a third outcome.
//!
//! Step 1: Choose the folder that contains your project.
//! - If it is a project, Step 2: give it a display name.
//! - If it is not, the search: look inside it, show what was found, add
//!   what is ticked.
//!
//! The Browse button advances automatically once a folder is chosen (to
//! Step 2, or to the search); a typed path does the same on "Next" after
//! validation.

use iced::{
    Alignment, Element, Length,
    widget::{column, container, row, text},
};

use knotra_ui::widget::{
    checkbox_control, ghost_control, guided_field_focused,
    overlay::{OverlayWidth, SurfaceSize, dialog_footer, surface},
    primary_control_maybe, strong,
};

use crate::{
    message::{Message, WorkspaceMessage},
    state::{
        AddProjectStep, AppState,
        add_project_search::{SearchPhase, SearchStopReason},
    },
};

/// RFC-075 stage 3 §3: Add project's own entry per step. `None` while no
/// dialog is open.
///
/// RFC-076 stage 2 §6: while searching, entry goes to "Stop"; once its
/// list is shown, to "All" (its first control) — or, when nothing at all
/// was found, to "Back", since neither "All" nor any tick exists then.
pub fn entry_id(state: &AppState) -> Option<iced::widget::Id> {
    let dialog = state.add_project_dialog.as_ref()?;
    Some(match &dialog.step {
        AddProjectStep::ChooseFolder => crate::view::ids::add_project::path(),
        AddProjectStep::NameProject => crate::view::ids::add_project::name(),
        AddProjectStep::Search(search) => match &search.phase {
            SearchPhase::Running { .. } => crate::view::ids::add_project::stop(),
            SearchPhase::Done(outcome) if outcome.is_empty() => {
                crate::view::ids::add_project::back()
            }
            SearchPhase::Done(_) => crate::view::ids::add_project::all(),
        },
    })
}

/// RFC-076 stage 2 §7: "Numbers are composed, never part of a key" — the
/// catalog holds the full sentence per locale, with one literal `{n}`
/// token it is never otherwise used for English or Japanese punctuation).
/// A thin wrapper over `placeholders::fill`'s own general
/// named-placeholder set, kept under its established name rather than
/// rewriting the ~15 call sites already using it correctly.
pub(crate) fn compose_count(template: &str, n: u64) -> String {
    let n = crate::placeholders::group_thousands(n);
    crate::placeholders::fill(template, &[("n", n.as_str())])
}

/// RFC-076 Amendment A1: the list's folder column only
/// tells the user something when it differs from the row's own name — a
/// nested path (`team-a/api`), a name D5 widened on collision
/// (`api (team-a)`), or an already-added project whose workspace name
/// differs from its folder. `None` means "leave the cell blank", so a
/// plain row (name and folder identical, the common case) does not
/// repeat itself; the column itself stays (`Length::FillPortion` keeps
/// its share of the row's width either way), so nothing else shifts.
fn secondary_folder(name: &str, relative_path: &std::path::Path) -> Option<String> {
    let folder = relative_path.display().to_string();
    (folder != name).then_some(folder)
}

/// RFC-089 D1: a finished search keeps today's generic "nothing found"
/// text; one that stopped before finishing, with nothing found yet, says
/// so instead -- a stopped search is not the same as an exhaustive one
/// that truly found nothing. A plain function, not inlined at its one call
/// site, so a test can drive every `SearchStopReason` directly against a
/// hand-built [`crate::state::add_project_search::SearchOutcome`], without
/// a real scan or a rendered view.
fn nothing_found_text(
    state: &AppState,
    outcome: &crate::state::add_project_search::SearchOutcome,
) -> String {
    match outcome.stopped {
        None => state.t("plain.add_project.search.nothing_found").to_owned(),
        Some(SearchStopReason::User) => state
            .t("plain.add_project.search.nothing_found_stopped_user")
            .to_owned(),
        Some(SearchStopReason::Limit) => compose_count(
            state.t("plain.add_project.search.nothing_found_stopped_limit"),
            knotra_vcs::scan::ScanLimits::default().max_folders,
        ),
    }
}

/// RFC-089 D1: the "folders that could not be read" lines -- shared by the
/// branch that found something else too and the branch that found nothing
/// at all, so a stopped-and-empty search lists them exactly the same way a
/// stopped-and-not-empty one already did. Plain strings, not an
/// `Element`/`Column`, so a test can check exactly what this would show
/// without rendering anything; [`unreadable_lines_column`] below is the
/// one place that turns them into widgets.
fn unreadable_lines_text(
    state: &AppState,
    outcome: &crate::state::add_project_search::SearchOutcome,
) -> Vec<String> {
    if outcome.unreadable.is_empty() {
        return Vec::new();
    }
    let n = outcome.unreadable.len() as u64;
    let template = if n == 1 {
        state.t("plain.add_project.search.unreadable_singular")
    } else {
        state.t("plain.add_project.search.unreadable_plural")
    };
    let mut lines = vec![compose_count(template, n)];
    lines.extend(
        outcome
            .unreadable
            .iter()
            .map(|path| path.display().to_string()),
    );
    lines
}

/// [`unreadable_lines_text`], drawn.
fn unreadable_lines_column<'a>(
    state: &'a AppState,
    tokens: &'a snora::design::Tokens,
    outcome: &crate::state::add_project_search::SearchOutcome,
) -> iced::widget::Column<'a, Message> {
    let mut lines = column![].spacing(6);
    for line in unreadable_lines_text(state, outcome) {
        lines = lines.push(
            text(line)
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
        );
    }
    lines
}

/// Amendment A2: content now goes through `surface()`, so this
/// renders into `AppLayout::dialog` (`view.rs`) instead of its own centred
/// `iced::widget::stack` layer — the opaque surface, the full-window dim,
/// and the scrim's click-to-close all come from the engine now. The
/// header's own title and "✕" become `surface()`'s — its text is
/// unchanged (`plain.add_project.title`). `surface()`'s header has no
/// room for a second line, so the step label ("Step 1 of 2" /
/// "Step 2 of 2") moves into the body, as its own small line directly
/// above the step's instruction text — the same text, just relocated,
/// not reworded.
pub fn view(state: &AppState) -> Option<Element<'_, Message>> {
    let dialog = state.add_project_dialog.as_ref()?;
    let tokens = &state.theme.tokens;

    // RFC-071 Amendment A3 D14: kept `body_small` — a wizard-progress
    // indicator ("Step 1 of 2"), ambient orientation rather than content
    // read to act. RFC-076 stage 2: the search has no step counter of its
    // own (not one of the RFC's accepted texts), so this is `None` there.
    let step_label: Option<&str> = match &dialog.step {
        AddProjectStep::ChooseFolder => Some(state.t("plain.add_project.step1_of2")),
        AddProjectStep::NameProject => Some(state.t("plain.add_project.step2_of2")),
        AddProjectStep::Search(_) => None,
    };
    let step_label_line = step_label.map(|label| {
        text(label)
            .size(snora::design::style::text::body_small_size(tokens))
            .line_height(snora::design::style::text::body_small_line_height(tokens))
    });

    let (body, footer): (Element<'_, Message>, Element<'_, Message>) = match &dialog.step {
        // ------------------------------------------------------------------
        // Step 1 — Choose the folder
        // ------------------------------------------------------------------
        AddProjectStep::ChooseFolder => {
            let path_field = guided_field_focused(
                tokens,
                state.t("plain.add_project.folder_label"),
                state.t("plain.add_project.folder_hint"),
                &dialog.path,
                |s| Message::Workspace(WorkspaceMessage::AddProjectPathChanged(s)),
                dialog.error.as_deref(),
                crate::view::ids::add_project::path(),
            );

            let browse_btn = ghost_control(
                tokens,
                state.t("plain.add_project.browse"),
                Message::Workspace(WorkspaceMessage::BrowsePathRequested),
                crate::view::ids::add_project::browse(),
            );

            // R2: `dialog.error` (shown under the field above) is the one
            // reason when it is `Some` — this button never repeats it.
            let next_reason: Option<&str> = if dialog.error.is_some() {
                None
            } else if dialog.path.trim().is_empty() {
                Some(state.t("plain.add_project.reason_no_folder"))
            } else {
                None
            };
            // R3: the bare button, not `reasoned_control_maybe` — its
            // reason goes to `dialog_footer`'s own parameter instead, so
            // it never makes `next` alone taller than Cancel.
            let next = primary_control_maybe(
                tokens,
                state.t("plain.add_project.next"),
                (!dialog.path.trim().is_empty())
                    .then_some(Message::Workspace(WorkspaceMessage::AddProjectNextStep)),
                crate::view::ids::add_project::next(),
            );

            // RFC-033 Amendment A1: Cancel (`ghost`) and the one Primary
            // (`next`) sit together on the footer's right, Cancel first.
            let footer = dialog_footer(
                tokens,
                vec![],
                ghost_control(
                    tokens,
                    state.t("action.cancel"),
                    Message::Workspace(WorkspaceMessage::AddProjectCancelled),
                    crate::view::ids::add_project::cancel(),
                ),
                Some(next),
                next_reason,
            );

            (
                column![
                    step_label_line.expect("ChooseFolder always has a step label"),
                    text(state.t("plain.add_project.step1_instruction"))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                    path_field,
                    browse_btn,
                ]
                .spacing(14)
                .into(),
                footer,
            )
        }

        // ------------------------------------------------------------------
        // Step 2 — Name the project
        // ------------------------------------------------------------------
        AddProjectStep::NameProject => {
            // Show the chosen folder as a read-only confirmation.
            let folder_display = container(
                column![
                    // RFC-071 Amendment A3 D14: a field label — `body`.
                    text(state.t("plain.add_project.folder_chosen"))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                    text(&dialog.path)
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                ]
                .spacing(4),
            )
            .padding([10, 14]);

            let step_label_line = step_label_line.expect("NameProject always has a step label");
            let step_instruction = text(state.t("plain.add_project.step2_instruction"))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens));

            // RFC-076 D4: a folder already in the workspace offers no
            // "Add project" at all — the name field never even appears,
            // since there is nothing left to name.
            if dialog.already_in_workspace {
                // RFC-033 Amendment A1: "Back" is this step's Cancel —
                // alone on the right, no Primary to pair with (there is
                // nothing left to name).
                let footer = dialog_footer(
                    tokens,
                    vec![],
                    ghost_control(
                        tokens,
                        state.t("plain.add_project.back"),
                        Message::Workspace(WorkspaceMessage::AddProjectBack),
                        crate::view::ids::add_project::back(),
                    ),
                    None,
                    None,
                );

                (
                    column![
                        step_label_line,
                        step_instruction,
                        folder_display,
                        text(state.t("plain.add_project.name.already_in_workspace"))
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
                    ]
                    .spacing(14)
                    .into(),
                    footer,
                )
            } else {
                let name_field = guided_field_focused(
                    tokens,
                    state.t("plain.add_project.name_label"),
                    state.t("dialog.add_project.name_hint"),
                    &dialog.name,
                    |s| Message::Workspace(WorkspaceMessage::AddProjectNameChanged(s)),
                    dialog.error.as_deref(),
                    crate::view::ids::add_project::name(),
                );

                // R2: `dialog.error` (under the field above) is the one
                // reason when it is `Some` — this button never repeats it.
                let add_reason: Option<&str> = if dialog.error.is_some() {
                    None
                } else if dialog.name.trim().is_empty() {
                    Some(state.t("plain.add_project.reason_no_name"))
                } else {
                    None
                };
                // R3: the bare button — its reason goes to
                // `dialog_footer`'s own parameter.
                let add = primary_control_maybe(
                    tokens,
                    state.t("plain.add_project.add"),
                    (!dialog.name.trim().is_empty())
                        .then_some(Message::Workspace(WorkspaceMessage::AddProjectConfirmed)),
                    crate::view::ids::add_project::add(),
                );

                // RFC-033 Amendment A1: "Back" is this step's Cancel
                // (`ghost`); "Add" is its one Primary — together on the
                // right, Cancel first.
                let footer = dialog_footer(
                    tokens,
                    vec![],
                    ghost_control(
                        tokens,
                        state.t("plain.add_project.back"),
                        Message::Workspace(WorkspaceMessage::AddProjectBack),
                        crate::view::ids::add_project::back(),
                    ),
                    Some(add),
                    add_reason,
                );

                (
                    column![
                        step_label_line,
                        step_instruction,
                        folder_display,
                        name_field
                    ]
                    .spacing(14)
                    .into(),
                    footer,
                )
            }
        }

        // ------------------------------------------------------------------
        // RFC-076 stage 2 — the folder is not a project: search it
        // ------------------------------------------------------------------
        AddProjectStep::Search(search) => {
            let title_line = strong(
                text(state.t("plain.add_project.search.title"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
            );
            let cancel_btn = ghost_control(
                tokens,
                state.t("action.cancel"),
                Message::Workspace(WorkspaceMessage::AddProjectCancelled),
                crate::view::ids::add_project::cancel(),
            );

            match &search.phase {
                SearchPhase::Running { found_so_far } => {
                    let progress = compose_count(
                        state.t("plain.add_project.search.progress"),
                        *found_so_far as u64,
                    );
                    let stop_btn = ghost_control(
                        tokens,
                        state.t("plain.add_project.search.stop"),
                        Message::Workspace(WorkspaceMessage::AddProjectSearchStopRequested),
                        crate::view::ids::add_project::stop(),
                    );

                    // RFC-033 Amendment A1: Cancel alone, on the right —
                    // no Primary while the search is still running.
                    let footer = dialog_footer(tokens, vec![], cancel_btn, None, None);

                    (
                        column![
                            title_line,
                            text(state.t("plain.add_project.search.not_a_project"))
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens)),
                            text(progress)
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens)),
                            stop_btn,
                        ]
                        .spacing(14)
                        .into(),
                        footer,
                    )
                }

                SearchPhase::Done(outcome) if outcome.is_empty() => {
                    let back_btn = ghost_control(
                        tokens,
                        state.t("plain.add_project.back"),
                        Message::Workspace(WorkspaceMessage::AddProjectSearchBack),
                        crate::view::ids::add_project::back(),
                    );
                    // RFC-033 Amendment A1: "Back" is another action, on
                    // the left; Cancel sits alone on the right — nothing
                    // was found, so there is no Primary.
                    let footer = dialog_footer(tokens, vec![back_btn], cancel_btn, None, None);

                    (
                        column![
                            title_line,
                            text(nothing_found_text(state, outcome))
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens)),
                            unreadable_lines_column(state, tokens, outcome),
                        ]
                        .spacing(14)
                        .into(),
                        footer,
                    )
                }

                SearchPhase::Done(outcome) => {
                    let reassurance = text(state.t("plain.add_project.search.reassurance"))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens));

                    let all_checkbox = checkbox_control(
                        tokens,
                        state.t("plain.add_project.search.all"),
                        outcome.all_ticked(),
                        |_checked| Message::Workspace(WorkspaceMessage::AddProjectSearchAllToggled),
                        crate::view::ids::add_project::all(),
                    );

                    // RFC-076 stage 2, caught by a real GUI capture: the
                    // first version gave kind and "Already added" each
                    // their own column, and "Already added" itself
                    // rendered past the dialog's own right edge once a
                    // real row needed the list to scroll. Each row is
                    // three columns (name, folder, a trailing cell) with
                    // an explicit `width(Fill)` on the row itself — a
                    // `FillPortion` child divides whatever width the row
                    // actually claims, and without this, the row's own
                    // measured width did not match the dialog's real,
                    // narrower content box, so the shares it computed were
                    // too wide regardless of their ratio.
                    let mut rows_col = column![].spacing(10);
                    for found_row in &outcome.found {
                        let relative_path = found_row.relative_path.clone();
                        rows_col = rows_col.push(
                            row![
                                container(checkbox_control(
                                    tokens,
                                    &found_row.name,
                                    found_row.ticked,
                                    move |_checked| Message::Workspace(
                                        WorkspaceMessage::AddProjectSearchTickToggled(
                                            relative_path.clone()
                                        )
                                    ),
                                    crate::view::ids::add_project::search_tick(
                                        &found_row.relative_path
                                    ),
                                ))
                                .width(Length::FillPortion(2)),
                                // RFC-076 Amendment A1: secondary text, the
                                // same `body_small` style
                                // `dashboard/row.rs`'s own VCS-kind
                                // sub-line beside a project's name already
                                // uses — blank when the folder is just the
                                // name again.
                                text(
                                    secondary_folder(&found_row.name, &found_row.relative_path)
                                        .unwrap_or_default()
                                )
                                .size(snora::design::style::text::body_small_size(tokens))
                                .line_height(snora::design::style::text::body_small_line_height(
                                    tokens
                                ))
                                .width(Length::FillPortion(2)),
                                text(found_row.kind.to_string())
                                    .size(snora::design::style::text::body_size(tokens))
                                    .line_height(snora::design::style::text::body_line_height(
                                        tokens
                                    ))
                                    .width(Length::FillPortion(3)),
                            ]
                            .spacing(8)
                            .width(Length::Fill)
                            .align_y(Alignment::Center),
                        );
                    }
                    for added_row in &outcome.already_added {
                        // D3 names kind for a *found* row (D3's own first
                        // bullet); the "already added" bullet asks only
                        // for the name and the "Already added" mark — no
                        // kind, which the user cannot act on for a
                        // project already registered anyway. Dropping it
                        // also keeps this trailing cell's own text short
                        // enough to fit the dialog's narrowest real width
                        // (`OverlayWidth::Large`'s own 640px floor) —
                        // "<kind> · Already added" (tried first) did not,
                        // confirmed by this guard's own
                        // `add_project_search_controls_never_wrap_or_clamp`.
                        rows_col = rows_col.push(
                            row![
                                text(&added_row.name)
                                    .size(snora::design::style::text::body_size(tokens))
                                    .line_height(snora::design::style::text::body_line_height(
                                        tokens
                                    ))
                                    .width(Length::FillPortion(2)),
                                // RFC-076 Amendment A1: see the found row's
                                // own comment above — same secondary style,
                                // same blank-when-same rule.
                                text(
                                    secondary_folder(&added_row.name, &added_row.relative_path)
                                        .unwrap_or_default()
                                )
                                .size(snora::design::style::text::body_small_size(tokens))
                                .line_height(snora::design::style::text::body_small_line_height(
                                    tokens
                                ))
                                .width(Length::FillPortion(2)),
                                text(state.t("plain.add_project.search.already_added"))
                                    .size(snora::design::style::text::body_size(tokens))
                                    .line_height(snora::design::style::text::body_line_height(
                                        tokens
                                    ))
                                    .width(Length::FillPortion(3)),
                            ]
                            .spacing(8)
                            .width(Length::Fill)
                            .align_y(Alignment::Center),
                        );
                    }

                    let mut extra_lines = unreadable_lines_column(state, tokens, outcome);
                    if let Some(reason) = outcome.stopped {
                        let line = match reason {
                            SearchStopReason::User => {
                                state.t("plain.add_project.search.stopped_user").to_owned()
                            }
                            SearchStopReason::Limit => compose_count(
                                state.t("plain.add_project.search.stopped_limit"),
                                knotra_vcs::scan::ScanLimits::default().max_folders,
                            ),
                        };
                        extra_lines = extra_lines.push(
                            text(line)
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens)),
                        );
                    }

                    let ticked = outcome.ticked_count();
                    // RFC-081 D7: "every project found is already added"
                    // names why nothing can be ticked, instead of the
                    // generic "Choose at least one project." the button
                    // still shows whenever something could be.
                    let add_reason: Option<&str> = if outcome.all_already_added() {
                        Some(state.t("plain.add_project.search.all_added"))
                    } else {
                        (ticked == 0).then(|| state.t("plain.disabled.choose_one"))
                    };
                    let add_label =
                        compose_count(state.t("plain.add_project.search.add"), ticked as u64);
                    // R3: the bare button — its reason goes to
                    // `dialog_footer`'s own parameter.
                    let add_btn = primary_control_maybe(
                        tokens,
                        add_label,
                        (ticked > 0).then_some(Message::Workspace(
                            WorkspaceMessage::AddProjectSearchConfirmed,
                        )),
                        crate::view::ids::add_project::search_add(),
                    );
                    let back_btn = ghost_control(
                        tokens,
                        state.t("plain.add_project.back"),
                        Message::Workspace(WorkspaceMessage::AddProjectSearchBack),
                        crate::view::ids::add_project::back(),
                    );

                    // RFC-033 Amendment A1: "Back" is another action, on
                    // the left; Cancel and the one Primary (`add_btn`) sit
                    // together on the right, Cancel first.
                    let footer = dialog_footer(
                        tokens,
                        vec![back_btn],
                        cancel_btn,
                        Some(add_btn),
                        add_reason,
                    );

                    (
                        column![title_line, reassurance, all_checkbox, rows_col, extra_lines]
                            .spacing(14)
                            .into(),
                        footer,
                    )
                }
            }
        }
    };

    // RFC-076 stage 2: the search's own list is a real multi-column list
    // (name, folder, kind, and "Already added"), the same shape
    // `smart_pull.rs`/`freezer.rs`/`conflict.rs` already give
    // `OverlayWidth::Large` rather than `Standard` — found the hard way,
    // by a real GUI capture, when `Standard`'s own 600px ceiling left no
    // real room for four columns and "Already added" rendered past the
    // dialog's own right edge. Step 1 and 2 keep `Standard`, unchanged.
    let overlay_width = match &dialog.step {
        AddProjectStep::ChooseFolder | AddProjectStep::NameProject => OverlayWidth::Standard,
        AddProjectStep::Search(_) => OverlayWidth::Large,
    };

    Some(knotra_ui::widget::focus_by_id_window(
        surface(
            tokens,
            SurfaceSize {
                width: overlay_width.resolve(state.window_width),
                window_height: state.window_height,
            },
            state.t("plain.add_project.title"),
            Some(Message::Workspace(WorkspaceMessage::AddProjectCancelled)),
            crate::view::ids::add_project::close(),
            body,
            footer,
        ),
        &[],
    ))
}

#[cfg(test)]
mod tests;
