//! Dashboard empty/error states: no workspace, no projects, a load error,
//! no filter matches. The remove-project confirmation moved to
//! `view::remove_project_dialog` (RFC-066 D6) — it is a real dialog over
//! any screen now, not a dashboard-only inline block.

use iced::widget::{column, container, text};
use iced::{Alignment, Element};
use knotra_ui::widget::{Tokens, primary_control, secondary_control};

use crate::{
    message::{FilterMessage, Message, WorkspaceMessage},
    state::AppState,
    view::ids,
};

// RFC-033 Amendment A10 §1 (Review 368 N1): each block below used to end
// its own container chain with `.center(Length::Fill)` — which, since
// `Container::center` sets *both* width and height to the `Length` it is
// given (chaining `center_x`/`center_y`), silently overwrote the
// `.height(Length::Fixed(_))` call just above it with `Length::Fill`
// again. That made every one of these blocks `Length::Fill` in both axes
// despite the `Fixed` call's own appearance — harmless at a real, bounded
// window height (a `Fill` block just fills whatever real space it is
// given, centering its own content, which looks identical to a `Fixed`
// block centered in that same space), but fatal to a *measurement*:
// `measured_responsive`'s own probe limits are `(0, available.width) ×
// (0, f32::INFINITY)` (`measured_responsive.rs`'s own module doc) — a
// `Fill`-height block probed there reports its height as `available`
// itself, i.e. unbounded (`squeeze_guard.rs`'s own bounded 6000px probe
// window turned that into a concrete, reproducible `6000`).
//
// Fixed by removing the Fill/center entirely here — each block below is
// now its own natural (`Shrink`) height, exactly its text and its button
// with the column's own `spacing`, nothing more. Centering the block
// within the real list area is now `dashboard::mod.rs::pieces()`'s own
// job: its `list_content` piece wraps whichever one of these three is
// current in a `Length::Fill` + `.center(Length::Fill)` container (doing
// externally what each block used to do to itself), while its `list_min`
// piece — the one `measured_responsive` actually probes — calls the same
// block *without* that wrapper, so it measures the content's own natural
// height, not a stretched one. Both pieces call the exact same function
// here, so neither can drift from what the other draws/measures.
//
// RFC-033 Amendment A11 §1 (Review 369 P1): that external wrapper only
// ever reaches what `view::dashboard::view_body` *returns* — true for
// `view_without_workspace`/`empty_workspace` (both early returns, so the
// wrapper's child is exactly one of these blocks), but `no_matches` is
// instead one child pushed into `view_body`'s own content column, which
// (built for a real, possibly left-aligned row list, RFC-071 D7) is what
// `view_body` actually returns in the no-matches case too — leaving the
// wrapper centring that whole column, not the narrower block inside it.
// Fixed in `view_body` itself (not here): the no-matches case now carries
// its own `Length::Fill` + `Alignment::Center` on that same content
// column, so it centres correctly regardless of width mode, independent
// of `pieces()`'s own (still present, still doing the *vertical* half)
// wrapper. All four blocks below now share `ids::empty::block()` on
// their own outer wrapper, purely so `squeeze_guard.rs` can read the
// *whole block's* own bounds back — distinct from any one control inside
// it, since a block is not always centred the same way its own button is
// (A11 §2).

pub(super) fn view_without_workspace(state: &AppState) -> Element<'_, Message> {
    placeholder(&state.theme.tokens, state.t("plain.status.checking"))
}

pub(super) fn empty_workspace(state: &AppState) -> Element<'_, Message> {
    let tokens = &state.theme.tokens;
    // RFC-073 Amendment A2: `primary` — the sole action on this screen
    // (RFC-071 D5's "one filled button per area"). RFC-075 stage 2 §3
    // (Review 298 inventory §2d): now reachable by Tab, where it was not
    // before.
    container(
        column![
            text(state.t("plain.empty.welcome_title"))
                .size(snora::design::style::text::heading_size(tokens)),
            text(state.t("plain.empty.welcome_body"))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
            primary_control(
                tokens,
                state.t("plain.empty.add_first"),
                Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
                ids::empty::add_first_project(),
            ),
        ]
        .spacing(14)
        .align_x(Alignment::Center),
    )
    .id(ids::empty::block())
    .into()
}

pub(super) fn no_matches(state: &AppState) -> Element<'_, Message> {
    let tokens = &state.theme.tokens;
    // RFC-073 Amendment A2/D8: matching the toolbar's own
    // `clear_filters_button` in both style and size, since it is the same
    // action. RFC-075 stage 2 §3 (Review 298 inventory §2d): now reachable
    // by Tab, with its own id distinct from the toolbar's own Clear
    // filters (`view::ids::empty::clear_filters`).
    container(
        column![
            text(state.t("plain.empty.no_match"))
                .size(snora::design::style::text::title_size(tokens)),
            secondary_control(
                tokens,
                state.t("dashboard.clear_filters"),
                Message::Filter(FilterMessage::AllFiltersCleared),
                ids::empty::clear_filters(),
            ),
        ]
        .spacing(10)
        .align_x(Alignment::Center),
    )
    .id(ids::empty::block())
    .into()
}

fn placeholder<'a>(tokens: &Tokens, message: &'a str) -> Element<'a, Message> {
    container(
        text(message)
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens)),
    )
    .id(ids::empty::block())
    .into()
}
