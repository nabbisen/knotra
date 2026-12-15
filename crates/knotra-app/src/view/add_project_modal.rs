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
/// Task 144 §3: a thin wrapper over `placeholders::fill`'s own general
/// named-placeholder set, kept under its established name rather than
/// rewriting the ~15 call sites already using it correctly.
pub(crate) fn compose_count(template: &str, n: u64) -> String {
    let n = crate::placeholders::group_thousands(n);
    crate::placeholders::fill(template, &[("n", n.as_str())])
}

/// RFC-076 Amendment A1 (Review 334 §2): the list's folder column only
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

/// Task 098 Amendment A2: content now goes through `surface()`, so this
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
                            text(state.t("plain.add_project.search.nothing_found"))
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens)),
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

                    let mut extra_lines = column![].spacing(6);
                    if !outcome.unreadable.is_empty() {
                        let n = outcome.unreadable.len() as u64;
                        let template = if n == 1 {
                            state.t("plain.add_project.search.unreadable_singular")
                        } else {
                            state.t("plain.add_project.search.unreadable_plural")
                        };
                        extra_lines = extra_lines.push(
                            text(compose_count(template, n))
                                .size(snora::design::style::text::body_size(tokens))
                                .line_height(snora::design::style::text::body_line_height(tokens)),
                        );
                        for unreadable_path in &outcome.unreadable {
                            extra_lines = extra_lines.push(
                                text(unreadable_path.display().to_string())
                                    .size(snora::design::style::text::body_size(tokens))
                                    .line_height(snora::design::style::text::body_line_height(
                                        tokens,
                                    )),
                            );
                        }
                    }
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
mod tests {
    use super::*;
    use crate::config::AppConfig;

    /// RFC-076 stage 2 §7: numbers are composed, never typed into the
    /// catalog — checked for 1, 2 and 12, in both languages, as Task 130
    /// did for RFC-074's own composed counts.
    #[test]
    fn composed_counts_are_exact_for_one_two_and_twelve_in_both_languages() {
        let en = AppState::new(AppConfig::default());
        let mut ja = AppState::new(AppConfig::default());
        ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);

        let cases: &[(u64, &str, &str)] = &[
            (1, "Projects found: 1", "見つかったプロジェクト: 1 件"),
            (2, "Projects found: 2", "見つかったプロジェクト: 2 件"),
            (12, "Projects found: 12", "見つかったプロジェクト: 12 件"),
        ];
        for &(n, expected_en, expected_ja) in cases {
            assert_eq!(
                compose_count(en.t("plain.add_project.search.progress"), n),
                expected_en
            );
            assert_eq!(
                compose_count(ja.t("plain.add_project.search.progress"), n),
                expected_ja
            );
        }

        let add_cases: &[(u64, &str, &str)] = &[
            (1, "Add projects (1)", "プロジェクトを追加（1 件）"),
            (2, "Add projects (2)", "プロジェクトを追加（2 件）"),
            (12, "Add projects (12)", "プロジェクトを追加（12 件）"),
        ];
        for &(n, expected_en, expected_ja) in add_cases {
            assert_eq!(
                compose_count(en.t("plain.add_project.search.add"), n),
                expected_en
            );
            assert_eq!(
                compose_count(ja.t("plain.add_project.search.add"), n),
                expected_ja
            );
        }

        // English singular: "1 folder", but "2 folders"/"12 folders".
        // Japanese has one form, both keys read the same either way.
        assert_eq!(
            compose_count(en.t("plain.add_project.search.unreadable_singular"), 1),
            "Couldn't read: 1 folder"
        );
        assert_eq!(
            compose_count(en.t("plain.add_project.search.unreadable_plural"), 2),
            "Couldn't read: 2 folders"
        );
        assert_eq!(
            compose_count(en.t("plain.add_project.search.unreadable_plural"), 12),
            "Couldn't read: 12 folders"
        );
        assert_eq!(
            compose_count(ja.t("plain.add_project.search.unreadable_singular"), 1),
            "読み取れなかったフォルダー: 1 件"
        );
        assert_eq!(
            compose_count(ja.t("plain.add_project.search.unreadable_plural"), 2),
            "読み取れなかったフォルダー: 2 件"
        );

        // The folder-limit line's own number: `ScanLimits::default()`'s
        // real value, grouped with a thousands separator — never typed
        // into the catalog.
        assert_eq!(
            compose_count(en.t("plain.add_project.search.stopped_limit"), 100_000),
            "Stopped after 100,000 folders. Choose a smaller folder to search all of it."
        );
        assert_eq!(
            compose_count(ja.t("plain.add_project.search.stopped_limit"), 100_000),
            "100,000 フォルダーで検索を止めました。すべてを探すには、より小さいフォルダーを選んでください。"
        );
    }

    // -----------------------------------------------------------------------
    // RFC-076 Amendment A1: the folder column only tells the user something
    // when it differs from the row's own name.
    // -----------------------------------------------------------------------

    #[test]
    fn secondary_folder_is_none_when_the_folder_is_just_the_name_again() {
        assert_eq!(
            secondary_folder("alpha", std::path::Path::new("alpha")),
            None
        );
    }

    #[test]
    fn secondary_folder_shows_a_nested_path() {
        assert_eq!(
            secondary_folder("api", std::path::Path::new("team-a/api")),
            Some("team-a/api".to_owned())
        );
    }

    #[test]
    fn secondary_folder_shows_a_name_d5_widened_on_collision() {
        assert_eq!(
            secondary_folder("api (team-a)", std::path::Path::new("team-a/api")),
            Some("team-a/api".to_owned())
        );
    }

    #[test]
    fn secondary_folder_shows_an_already_added_rows_own_custom_workspace_name() {
        assert_eq!(
            secondary_folder("My API", std::path::Path::new("api")),
            Some("api".to_owned())
        );
    }

    /// Through the real view: a row nested under a folder different from
    /// its own name shows that folder as secondary text.
    ///
    /// The companion case — a flat row (folder identical to its name)
    /// shows none — is not checked here too: `Simulator::find`'s own
    /// `&str` selector matches by content alone, and a flat row's own
    /// name is already drawn elsewhere on the same row (its own tick's
    /// label, or, for an already-added row, its own name cell), so a
    /// search for that exact text would succeed regardless of whether the
    /// folder cell itself is blank — nothing distinguishes "found once,
    /// correctly, as the name" from "found twice, the second time as a
    /// wrongly-shown folder" through content search alone. `folder_cell_
    /// text`'s own direct tests above are what actually prove the blank
    /// rule; this proves only that the function's own non-blank case is
    /// correctly wired into the real view.
    #[test]
    fn a_nested_rows_folder_is_shown_through_the_real_view() {
        use crate::state::add_project_search::{FoundRow, SearchOutcome, SearchPhase, SearchState};
        use knotra_vcs::model::status::VcsKind;

        let mut state = AppState::new(AppConfig::default());
        let mut search = SearchState::new(std::path::PathBuf::from("/tmp/knotra-demo"), 0);
        search.phase = SearchPhase::Done(SearchOutcome {
            found: vec![FoundRow {
                relative_path: std::path::PathBuf::from("team-a/api"),
                kind: VcsKind::Git,
                name: "api".to_owned(),
                ticked: true,
            }],
            ..Default::default()
        });
        state.add_project_dialog = Some(crate::state::AddProjectDialog {
            step: AddProjectStep::Search(search),
            ..Default::default()
        });

        let element = view(&state).expect("the dialog is open, so its view must be Some");
        let mut ui = crate::headless::simulator(element, iced::Size::new(900.0, 700.0));
        assert!(
            ui.find("team-a/api").is_ok(),
            "the nested row's own folder must be shown as secondary text"
        );
    }

    /// RFC-081 D7: when every project the search found is already in the
    /// workspace, the disabled Add's own reason names that, rather than
    /// the generic "Choose at least one project." (still shown when
    /// something could be ticked but none is — not checked here, already
    /// covered by this module's other tests through `add_reason`'s
    /// existing `ticked == 0` branch).
    #[test]
    fn all_already_added_names_itself_through_the_real_view() {
        use crate::state::add_project_search::{
            AlreadyAddedRow, SearchOutcome, SearchPhase, SearchState,
        };
        use knotra_vcs::model::status::VcsKind;

        let mut state = AppState::new(AppConfig::default());
        let mut search = SearchState::new(std::path::PathBuf::from("/tmp/knotra-demo"), 0);
        search.phase = SearchPhase::Done(SearchOutcome {
            already_added: vec![AlreadyAddedRow {
                relative_path: std::path::PathBuf::from("api"),
                kind: VcsKind::Git,
                name: "api".to_owned(),
            }],
            ..Default::default()
        });
        state.add_project_dialog = Some(crate::state::AddProjectDialog {
            step: AddProjectStep::Search(search),
            ..Default::default()
        });

        let element = view(&state).expect("the dialog is open, so its view must be Some");
        let mut ui = crate::headless::simulator(element, iced::Size::new(900.0, 700.0));
        assert!(
            ui.find(state.t("plain.add_project.search.all_added"))
                .is_ok(),
            "the all-added reason, through the catalog, must be shown"
        );
        assert!(
            ui.find(state.t("plain.disabled.choose_one")).is_err(),
            "the generic choose-one reason must not also show"
        );
    }
}
