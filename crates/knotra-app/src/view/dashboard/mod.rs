//! Dashboard view module: grouping, sorting, filtering, and bulk selection.
//!
//! Split from a single `dashboard.rs` in RFC-035 Stage 2 commit 1 (move
//! only, byte-identical) into `toolbar`, `section`, `row`, and `empty`
//! submodules by render responsibility. This file keeps the module's
//! external entry point, `view`, plus the two functions (`view_header`,
//! `view_body`) that compose across submodules.
//!
//! **RFC-075 stage 2 §4**: `focus_order` retired — every control here is
//! a real Tab stop through its own `.id(...)` now (`view::ids`), reading
//! order by construction (D2), with nothing left to declare.

use std::rc::Rc;

use iced::widget::{Space, column, container, text};
use iced::{Alignment, Element, Length, Padding};

use knotra_ui::widget::{WIDE_CONTENT_WIDTH, strong};

use crate::{
    message::Message,
    state::{AppState, LoadPhase},
};

mod empty;
mod row;
mod section;
mod toolbar;
mod width_mode;

use empty::{empty_workspace, no_matches, view_without_workspace};
use section::view_section;
pub(crate) use toolbar::get_latest_button_visible;
use toolbar::view_toolbar;
pub(crate) use width_mode::WidthMode;

/// RFC-035 R22's card arrow-navigation (Handoff 032), RFC-075 D6: a coarser
/// traversal than Tab's own — row-name ids only, skipping section headers,
/// row checkboxes, and row actions, which is what makes arrow movement
/// worth having alongside Tab rather than a redundant copy of it. A
/// parallel walk of the same `state.dashboard_display().sections`
/// iteration every row's real id (`view::ids::row::name`) comes from.
///
/// Sections still respect `collapsed` for the same reason the old,
/// retired `focus_order` did: a collapsed section's rows were never in
/// `state.dashboard_display`'s visible entries to begin with, so they are
/// excluded for free, not by a separate check.
pub fn card_focus_ids(state: &AppState) -> Vec<iced::widget::Id> {
    let display = state.dashboard_display();
    let mut ids = Vec::new();

    for section in &display.sections {
        if section.collapsed {
            continue;
        }
        for entry in &section.entries {
            ids.push(crate::view::ids::row::name(&entry.project.id));
        }
    }

    ids
}

/// RFC-074 Stage 3 D5: every row currently showing its own "Get latest
/// safely" — `view.rs` reads this to decide which row ids join the
/// page's `reserved` list, the same shared-predicate discipline
/// `get_latest_button_visible` already uses for the toolbar's own button.
/// Same collapsed-section exclusion as [`card_focus_ids`], for the same
/// reason: a collapsed row is never drawn, so its id is never a candidate.
pub(crate) fn visible_row_get_latest_ids(state: &AppState) -> Vec<iced::widget::Id> {
    let display = state.dashboard_display();
    let mut ids = Vec::new();

    for section in &display.sections {
        if section.collapsed {
            continue;
        }
        for entry in &section.entries {
            if row::would_get_latest(state, &entry.project.id, entry.status) {
                ids.push(crate::view::ids::row::get_latest(&entry.project.id));
            }
        }
    }

    ids
}

/// RFC-033 Amendment A9 §1: the real body column's own `.spacing(...)` —
/// the gap the mode decision must count between every piece it sums, and
/// between every piece the guard's own probe column sums the same way.
/// One named constant, read by both `view.rs::app_view` (the column it
/// actually draws) and `squeeze_guard.rs` (the probe column it measures),
/// so neither can drift from the other the way the hand-summed decision
/// drifted from the real column's spacing before this amendment (Review
/// 367 L1).
pub(crate) const BODY_SPACING: f32 = 4.0;

/// RFC-071 Amendment A3 D14's status message, as a standalone element —
/// used by [`pieces`] (the real, mode-aware body, RFC-033 Amendment A7).
fn status_line(state: &AppState) -> Element<'_, Message> {
    let message = state.status_bar.as_ref().expect("caller checked Some");
    container(
        text(message)
            .size(snora::design::style::text::body_size(&state.theme.tokens))
            .line_height(snora::design::style::text::body_line_height(
                &state.theme.tokens,
            )),
    )
    .width(Length::Fill)
    .padding([3, 12])
    .into()
}

/// A piece of the dashboard body that can be built more than once: once
/// to measure its own natural size (RFC-033 Amendment A7 §2/§3, through
/// [`super::measured_responsive`]), and again — a fresh `Element` each
/// time — for the real, drawn tree. `Rc`, not `Box`: [`pieces`] hands out
/// clones of each piece to both the probe list and the final layout
/// closure built from the same [`Pieces`] value.
pub(crate) type Piece<'a> = Rc<dyn Fn() -> Element<'a, Message> + 'a>;

/// The dashboard body's own chrome, as independently-buildable pieces,
/// for `view.rs::app_view` to combine with the selection bar and the
/// activity strip (modules outside this one) and lay out itself —
/// RFC-033 Amendment A6's own separation of concerns, preserved: this
/// module still knows nothing about `selection_bar`/`activity_strip`.
///
/// `list_min` is a *separate* piece from `list_content`, not a derived
/// number: with at least one real row, it is a bare `BUTTON_HEIGHT`-tall
/// [`Space`] (a row's own fixed height, `row.rs`'s own
/// `Length::Fixed(BUTTON_HEIGHT)`, needs no measuring); with none (the
/// welcome, empty-workspace, or no-matches block), it calls the exact
/// same `view_body` as `list_content` does, since Amendment A7 §2 says
/// that block never shrinks below its own natural height at all —
/// probing the real block, rather than a constant, is what keeps that
/// promise correct for any locale or zoom without this module re-deriving
/// its text layout by hand. Unlike `list_content`, though, it calls
/// `view_body` *without* the `Length::Fill` + center wrapper
/// `list_content` adds for the real render (Amendment A10 §1, Review 368
/// N1) — that wrapper, probed, reports an unbounded height; bare, it
/// reports the block's own content height.
pub(crate) struct Pieces<'a> {
    pub(crate) header: Piece<'a>,
    pub(crate) banner: Option<Piece<'a>>,
    pub(crate) toolbar: Option<Piece<'a>>,
    pub(crate) list_content: Piece<'a>,
    pub(crate) list_min: Piece<'a>,
    pub(crate) status: Option<Piece<'a>>,
}

pub(crate) fn pieces(state: &AppState, mode: WidthMode) -> Pieces<'_> {
    let header: Piece<'_> = Rc::new(move || view_header(state));

    let banner: Option<Piece<'_>> = super::startup_banner::view(state).is_some().then(|| {
        let piece: Piece<'_> =
            Rc::new(move || super::startup_banner::view(state).expect("checked Some above"));
        piece
    });

    let toolbar: Option<Piece<'_>> = (!has_no_projects(state)).then(|| {
        let piece: Piece<'_> = Rc::new(move || view_toolbar(state, mode));
        piece
    });

    // RFC-033 Amendment A7 §2: a real row's own minimum is its fixed
    // `BUTTON_HEIGHT`, not whatever the *whole* list's natural height
    // happens to be — probing `list_content` itself here would measure
    // every row at once, not one.
    let has_rows = state.workspace.is_some()
        && !has_no_projects(state)
        && !state.dashboard_display().sections.is_empty();

    // RFC-033 Amendment A10 §1 (Review 368 N1): with no rows, `view_body`
    // draws one of the three empty blocks in `empty.rs` — each now its
    // own natural (`Shrink`) height, with no self-centering (see that
    // module's own doc comment for why). `list_content` (the real render)
    // centers it in the real list area itself, here, the one place that
    // now does — `list_min` (the one piece `measured_responsive` actually
    // probes, in `view.rs`) calls the exact same `view_body(state, mode)`
    // *without* that wrapper, so what it measures is the block's own
    // content height, never a stretched one. Neither can drift from what
    // the other draws/measures, since both call the same function.
    let list_content: Piece<'_> = if has_rows {
        Rc::new(move || view_body(state, mode))
    } else {
        Rc::new(move || {
            container(view_body(state, mode))
                .width(Length::Fill)
                .center(Length::Fill)
                .into()
        })
    };
    let list_min: Piece<'_> = if has_rows {
        Rc::new(|| {
            Space::new()
                .width(Length::Shrink)
                .height(Length::Fixed(knotra_ui::widget::BUTTON_HEIGHT))
                .into()
        })
    } else {
        Rc::new(move || view_body(state, mode))
    };

    let status: Option<Piece<'_>> = state.status_bar.is_some().then(|| {
        let piece: Piece<'_> = Rc::new(move || status_line(state));
        piece
    });

    Pieces {
        header,
        banner,
        toolbar,
        list_content,
        list_min,
        status,
    }
}

/// RFC-071 D8: the dashboard's own "Check now" (and its "Checking…" status
/// swap) is gone — the shell header's own refresh control (D10) is now the
/// only "Check now" on screen, visible from every screen rather than only
/// here. This leaves the header as a plain title, the same shape History's
/// and Settings' own headers already use (RFC-034 R13/R14: the workspace
/// name lives in the shell switcher, not repeated here).
fn view_header(state: &AppState) -> Element<'_, Message> {
    let tokens = &state.theme.tokens;
    iced::widget::row![strong(
        text(state.t("nav.dashboard")).size(snora::design::style::text::heading_size(tokens))
    )]
    .spacing(12)
    .align_y(Alignment::Center)
    .padding(Padding::new(12.0))
    .into()
}

/// RFC-073 D1: true with no active workspace, or a workspace with no
/// projects yet — the two cases `view_body` itself already distinguishes
/// to pick a welcome screen, collapsed here into the single "is there
/// nothing to filter, arrange, or search over" question `view` and
/// `focus_order` ask before drawing the toolbar.
fn has_no_projects(state: &AppState) -> bool {
    state
        .workspace
        .as_ref()
        .is_none_or(|workspace| workspace.projects.is_empty())
}

fn view_body(state: &AppState, mode: WidthMode) -> Element<'_, Message> {
    if state.workspace.is_none() {
        return view_without_workspace(state);
    }

    if has_no_projects(state) {
        return empty_workspace(state);
    }

    let display = state.dashboard_display();
    let mut content: Vec<Element<'_, Message>> = Vec::new();
    match &state.load_phase {
        // RFC-071 Amendment A3 D14: a status — `body`.
        LoadPhase::Startup | LoadPhase::Refreshing => content.push(
            container(
                text(state.t("plain.status.checking"))
                    .size(snora::design::style::text::body_size(&state.theme.tokens))
                    .line_height(snora::design::style::text::body_line_height(
                        &state.theme.tokens,
                    )),
            )
            .width(Length::Fill)
            .padding([5, 12])
            .into(),
        ),
        LoadPhase::Ready => {}
    }

    // RFC-033 Amendment A11 §1 (Review 369 P1): kept separate from
    // `display.sections.is_empty()` itself below, since this also decides
    // which return path the no-matches case takes — see the comment on
    // `content_column`'s own early return for why.
    let no_matches_case = display.sections.is_empty();
    if no_matches_case {
        content.push(no_matches(state));
    } else {
        for section in display.sections {
            content.push(view_section(state, section, mode));
        }
    }
    // RFC-033 Amendment A11 §1/§2 (Review 369 P1): the no-matches block is
    // an empty state, not a row list — like the other three empty blocks
    // (`view_without_workspace`/`empty_workspace`, returned directly
    // above, before `mode` ever matters), it is centred in the *full*
    // available width, not left-aligned inside a `WIDE_CONTENT_WIDTH`-
    // wide sub-column the way `WidthMode::Wide`'s own branch below draws
    // a real row list (RFC-071 D7 — correct for rows, wrong for a single
    // centred message). Returned here, before that branch and *without*
    // `content_column`'s own padding just below (the real row list's own
    // `top: 4.0, bottom: 16.0` is deliberately asymmetric, RFC-071 D8 —
    // centring a padded box that asymmetrically would leave the block
    // itself a few pixels off true centre, same wrong-by-a-constant shape
    // as A11 §2's own vertical check first caught it by), with its own
    // `.align_x(Center)` so the block centres correctly even when the
    // "checking" status text above it (this same `content`, built above)
    // also makes this column's own resolved width `Fill` — a `Shrink`
    // sibling in a `Fill`-resolved column does not centre itself without
    // this. `pieces()`'s own wrapper around this whole function's return
    // (`list_content`, in `dashboard/mod.rs`) still does the *vertical*
    // centring, same as the other three blocks; this is the one axis it
    // cannot reach past `WidthMode::Wide`'s own fixed-width branch.
    if no_matches_case {
        return column(content)
            .spacing(state.theme.tokens.spacing.lg)
            .width(Length::Fill)
            .align_x(Alignment::Center)
            .into();
    }

    // RFC-071 D8: the gap above a group header (between one section and
    // the next) is `tokens.spacing.lg` — "section spacing" by the scale's
    // own naming — deliberately larger than the gap between a header and
    // its own rows (`view_section`'s `tokens.spacing.sm`) and larger still
    // than the ~0px between rows themselves (D8a's hairline, no spacing of
    // its own), so a header reads as a heading rather than just another
    // row.
    let content_column = column(content)
        .spacing(state.theme.tokens.spacing.lg)
        .padding(Padding {
            top: 4.0,
            right: 12.0,
            bottom: 16.0,
            left: 12.0,
        });

    match mode {
        // RFC-071 D7: content left-aligned, at most `WIDE_CONTENT_WIDTH` —
        // bounding the column itself to a fixed width and aligning that
        // within the full available width to the left edge (the toolbar's
        // own edge above it), rather than centring it. Tracks still do not
        // grow indefinitely, same reasoning as the centred version this
        // replaces; only the alignment changed.
        WidthMode::Wide => container(content_column.width(Length::Fixed(WIDE_CONTENT_WIDTH)))
            .align_left(Length::Fill)
            .into(),
        WidthMode::Compact | WidthMode::Standard => content_column.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use knotra_vcs::{
        ConflictStatus, Project, ProjectStatus, RemoteStatus, RepositoryIdentity, VcsKind,
        WorkingTreeStatus, Workspace, WorkspaceStatus,
    };

    /// A project with no `WorkspaceStatus` entry classifies as
    /// `NeedsHelp`/`StatusUnknown` (`state/dashboard.rs::classify`'s `else`
    /// branch) — the one tier never collapsed regardless of config, so this
    /// alone is enough for a visible card.
    fn needs_help_project(name: &str) -> Project {
        Project::new(name, "/tmp")
    }

    /// A clean status (no conflict, no relevant counts) classifies as
    /// `AllSet` — collapsed by default (`AppConfig::default()`'s
    /// `dashboard_all_set_collapsed: true`).
    fn clean_status(project_id: knotra_vcs::ProjectId) -> ProjectStatus {
        ProjectStatus {
            project_id,
            identity: RepositoryIdentity {
                path: "/tmp".into(),
                vcs_kind: VcsKind::Git,
            },
            context: None,
            remote: RemoteStatus::default(),
            working_tree: WorkingTreeStatus::default(),
            conflict: ConflictStatus::default(),
            refreshed_at: jiff::Timestamp::now(),
            read_error: None,
        }
    }

    #[test]
    fn card_focus_ids_contains_only_row_name_ids_in_display_order() {
        let mut state = AppState::new(AppConfig::default());
        let a = needs_help_project("alpha");
        let b = needs_help_project("beta");
        let (a_id, b_id) = (a.id.clone(), b.id.clone());
        state.workspace = Some(Workspace {
            projects: vec![a, b],
            ..Workspace::new("Test")
        });

        let ids = card_focus_ids(&state);
        assert_eq!(
            ids,
            vec![
                crate::view::ids::row::name(&a_id),
                crate::view::ids::row::name(&b_id),
            ],
            "only the two row-name ids, in display order — no checkboxes, \
             section headers, or row actions"
        );
    }

    #[test]
    fn card_focus_ids_skips_rows_in_a_collapsed_all_set_section() {
        let mut state = AppState::new(AppConfig::default());
        // Asserted explicitly so this test fails loudly if the default ever
        // changes, rather than silently passing for the wrong reason.
        assert!(state.config.dashboard_all_set_collapsed);

        let needs_help = needs_help_project("alpha");
        let all_set = needs_help_project("beta");
        let needs_help_id = needs_help.id.clone();
        let all_set_id = all_set.id.clone();
        state.workspace = Some(Workspace {
            projects: vec![needs_help, all_set],
            ..Workspace::new("Test")
        });
        state.workspace_status = Some(WorkspaceStatus {
            projects: vec![clean_status(all_set_id)],
            last_refresh: None,
        });

        let ids = card_focus_ids(&state);
        assert_eq!(
            ids,
            vec![crate::view::ids::row::name(&needs_help_id)],
            "the AllSet-tier project sits in a collapsed section and must \
             be excluded"
        );
    }
}
