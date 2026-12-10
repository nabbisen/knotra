//! Overlay host surface builder (RFC-034 R8).
//!
//! Builds the opaque, bounded surface every modal dialog renders inside:
//! header (title + close), scrollable body, footer (Cancel + at most one
//! primary action). This module only builds the **surface** — an
//! `Element` with an opaque background, not a transparent container.
//!
//! Registering that surface with `snora::AppLayout::dialog` (so the engine
//! supplies the full-window scrim, input blocking, and `on_close_modals`
//! dispatch) is the application's job, done at the `view.rs` composition
//! point (RFC-034 stage 3). `knotra-ui` has no `Message` type of its own to
//! wire a close dispatch beyond the header close button passed in here, and
//! no `AppState` to read a stacking/focus-return decision from.

use snora::design::Tokens;

use super::buttons::{REASON_SPACING, centered_button_row};
use super::icon;
use super::layout::{BUTTON_HEIGHT, Element, Length, strong};

/// Width tokens for the overlay surface (RFC-034 R8.2: small ~400px,
/// standard ~520px, large ~680px). The exact pixel value is approximate by
/// design — it constrains an inner content wrapper, and the opaque card
/// styling around it adds its own token padding on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayWidth {
    /// Short confirmations, single-field dialogs.
    Small,
    /// The common case: named-field forms (create/rename/delete workspace).
    Standard,
    /// Richer content (plans, previews, multi-field forms).
    Large,
}

impl OverlayWidth {
    /// RFC-051 D2: a fraction of `available` (the window width), clamped to
    /// a per-variant floor and ceiling. The fractions reproduce the pre-RFC-051
    /// fixed constants (400 / 520 / 680) within a fraction of a pixel at
    /// `INITIAL_WINDOW_SIZE` (1100px, R3) — `400/1100`, `520/1100`,
    /// `680/1100`, rounded to four decimal places, so the default window
    /// looks unchanged. Floors keep every variant usable at the
    /// application's 800px minimum window width; ceilings stop `Large`
    /// becoming an unreadable line length on a very wide display. Floors
    /// are all comfortably below 800, so a clamp can never push a result
    /// above the window's actual width (R4) — see the Handoff 070 review
    /// request for the per-variant reasoning, including the conflicted-file
    /// row arithmetic that set `Large`'s floor.
    fn pixels(self, available: f32) -> f32 {
        let (fraction, floor, ceiling) = match self {
            OverlayWidth::Small => (0.3636, 320.0, 460.0),
            OverlayWidth::Standard => (0.4727, 420.0, 600.0),
            OverlayWidth::Large => (0.6182, 640.0, 900.0),
        };
        (fraction * available).clamp(floor, ceiling)
    }

    /// RFC-053 D2: the only route to a [`ResolvedWidth`] — resolves this
    /// variant against `available` (the window width) via the same private
    /// `pixels`, unchanged. A call site chooses `Small`/`Standard`/`Large`
    /// and passes the window width; it cannot construct a `ResolvedWidth`
    /// any other way, since that type's field is private to this module.
    /// This is what let `surface()` drop back to seven parameters (RFC-053
    /// D3) without losing the enforcement RFC-051 D3 chose the
    /// eight-parameter shape for in the first place.
    #[must_use]
    pub fn resolve(self, available: f32) -> ResolvedWidth {
        ResolvedWidth(self.pixels(available))
    }
}

/// RFC-053 D2: an overlay width already resolved against the window — the
/// only way to build one is [`OverlayWidth::resolve`], since the field is
/// private to this module. A call site can hold, pass, and return a
/// `ResolvedWidth`, but cannot construct one from an arbitrary `f32` in
/// place of a real `OverlayWidth` choice — the same enforcement property
/// `surface()`'s previous `width: OverlayWidth, available: f32` pair had,
/// without the extra parameter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedWidth(f32);

/// Margin reserved outside the dialog's own column (Task 143, Review 347
/// W2) -- the raised card's outer padding plus a small inset, so the
/// dialog's edge never touches the window's. This is the function's own
/// fixed chrome, known exactly; it is not where the old `BODY_MAX_HEIGHT`
/// went wrong, which guessed a single value for the *body* that only held
/// at 100% zoom. The body itself is never capped by a guessed number here
/// any more -- see [`surface`]'s own body.
const OUTER_MARGIN: f32 = 48.0;

/// Review 356 F2: `sized`'s own id, so a test can read the dialog's real
/// bounds directly, instead of inferring its height from the footer
/// action's own bottom edge — the inference a reverted-and-restored
/// `.height(Length::Fixed(window_height - OUTER_MARGIN))` column defeated
/// (the footer stays at the top of a window-tall card, so its own bottom
/// edge never moves). Fixed, not per-call: only one `surface()` is ever
/// in the live tree at a time (`ActiveModal`'s own invariant), the same
/// assumption every dialog's own footer-action ids already rely on.
const CARD_ID: &str = "knotra_ui.surface.card";

/// [`CARD_ID`], as a real `iced::widget::Id` — so a `knotra-app` guard can
/// find a real dialog's own card by instrument, the same way every
/// dialog's footer-action id already does, rather than duplicating the
/// private string literal across the crate boundary (RFC-033 Amendment
/// A2, H1).
#[must_use]
pub fn surface_card_id() -> iced::widget::Id {
    iced::widget::Id::new(CARD_ID)
}

/// The gap `surface()`'s own `column![header, bounded_body, footer]` puts
/// between each of its three children (Task 145 §2) -- named so
/// [`max_body_height`] subtracts the exact value the column itself uses,
/// rather than a second, independently-drifting literal.
const CONTENT_SPACING: f32 = 16.0;

/// A floor under [`max_body_height`], so an extreme window/zoom
/// combination is never asked to lay out a negative or zero body height.
const MIN_BODY_HEIGHT: f32 = 80.0;

/// The header row's own natural height: the title's line height, or
/// [`BUTTON_HEIGHT`] when a close control is also in the row (the taller of
/// the two governs, since `header` aligns both at `Alignment::Center`
/// without a fixed height of its own).
fn header_height(tokens: &Tokens, has_close: bool) -> f32 {
    let title = tokens.typography.title;
    let title_px = title.size * title.line_height;
    if has_close {
        title_px.max(BUTTON_HEIGHT)
    } else {
        title_px
    }
}

/// The footer row's own worst-case height: [`BUTTON_HEIGHT`] plus room for
/// one `reasoned_control_maybe` reason line beneath it ([`REASON_SPACING`]
/// plus the `body` role's line height), reserved whether or not the footer
/// actually has a reason line. Reserving it unconditionally keeps this
/// function the same for every dialog -- `surface()` has no way to inspect
/// the footer `Element` a caller already built -- at the cost of a little
/// slack on footers that never show a reason; that slack never breaks a
/// test, because the body is capped at a ceiling, not stretched to fill it
/// (see [`max_body_height`]).
fn footer_height(tokens: &Tokens) -> f32 {
    let body = tokens.typography.body;
    let reason_px = body.size * body.line_height;
    BUTTON_HEIGHT + REASON_SPACING + reason_px
}

/// The ceiling on the dialog **body**'s own height (Task 145 §2, Review 352
/// F1 -- real measurement replaced a `Length::Fixed` on the whole column
/// that made every dialog as tall as the window, short content included):
/// the window's current height in logical pixels, less [`OUTER_MARGIN`],
/// the header ([`header_height`]), the footer ([`footer_height`]), and the
/// two [`CONTENT_SPACING`] gaps the column puts around the body -- floored
/// at [`MIN_BODY_HEIGHT`]. `window_height` is already zoom-divided before
/// `surface()` ever sees it -- see `AppState::window_height`'s own doc
/// comment for the instrument that confirmed this (Task 143 §2).
fn max_body_height(tokens: &Tokens, window_height: f32, has_close: bool) -> f32 {
    let budget = window_height
        - OUTER_MARGIN
        - header_height(tokens, has_close)
        - footer_height(tokens)
        - CONTENT_SPACING * 2.0;
    budget.max(MIN_BODY_HEIGHT)
}

/// `surface()`'s width and the window's own height, bundled into one
/// parameter (Task 143) so the function stays at seven parameters rather
/// than crossing clippy's `too_many_arguments` floor — see `surface()`'s
/// own doc comment on `size.width`/`size.window_height` for why.
#[derive(Debug, Clone, Copy)]
pub struct SurfaceSize {
    pub width: ResolvedWidth,
    pub window_height: f32,
}

/// Build the opaque overlay surface: header (title + optional close) /
/// scrollable body / footer.
///
/// **The dialog's own height follows its content (Task 145 §2, Review 352
/// F1), never the other way round.** The column (`header`/`bounded_body`/
/// `footer`) is `Shrink`, and only `bounded_body`'s own container carries a
/// `max_height`, from [`max_body_height`] — never `Fill` and never
/// `Fixed` anywhere in this function. A `Fixed`/`Fill` column, or a `Fill`
/// body, both failed in practice: `Fixed` at the window's height stretched
/// every dialog to the window regardless of content (the defect Review 352
/// F1 found — a two-line confirmation filled the window); `Fill` would
/// have reintroduced exactly that for the body alone, since `Fill` always
/// claims its parent's whole available space rather than only as much as
/// its content needs. `Shrink` with a capped `max_height` avoids both: a
/// short body renders at its own natural size, and only a body taller than
/// the ceiling is clipped into a scrolling viewport — the header and
/// footer, both plain `Shrink` with no cap of their own, always render in
/// full either way.
///
/// `on_close` is `None` when the surface has no independent close affordance
/// beyond the caller's own footer buttons — e.g. a non-cancellable
/// in-progress state — in which case no header close button is rendered.
/// Every dialog this RFC migrates passes `Some`; RFC-034 R8.4/security review
/// requires at least one keyboard route to close except where a
/// non-cancellable operation deliberately owns the surface.
///
/// `close_id` is the close button's own real `iced::widget::Id` (RFC-075
/// stage 3) — a real `snora::design::control`, drawing its own ring from
/// real keyboard focus directly; ignored when `on_close` is `None`, since
/// there is no close button to give it to.
///
/// `size.width` (RFC-053 D2/D3) is a [`ResolvedWidth`] — a window width
/// already resolved against a chosen `OverlayWidth` variant via
/// [`OverlayWidth::resolve`], its only constructor. This is what lets
/// `surface()` take a plain, single width field instead of the pair
/// `width: OverlayWidth, available: f32` RFC-051 D3 introduced: a call site
/// still cannot pass an arbitrary, unenforced pixel value there, because
/// nothing outside this module can build a `ResolvedWidth` any other way.
///
/// `size.window_height` (Task 143) is the window's own current height in
/// logical pixels — plainly, unlike `width`, since there is no per-dialog
/// variant to choose for height the way `OverlayWidth` offers for width;
/// every dialog bounds its height from the same window value the same
/// way. Both fields travel together in [`SurfaceSize`], not as two
/// separate parameters: `surface()` was already at `OverlayWidth`
/// D2/D3's own seven-parameter floor, and a bare ninth positional `f32`
/// would have crossed clippy's `too_many_arguments` lint the exact way
/// `width` alone used to before `ResolvedWidth` existed — the same
/// discipline `knotra_ui::widget::field`'s `FieldFocus`/
/// `FieldAnnotations` bundling holds this crate to elsewhere, rather than
/// adding a second suppression to the project's own frozen allow-list
/// (`suppressions_guard.rs`). Every call site already has both
/// `state.window_width` and `state.window_height` in scope.
///
/// **RFC-058 D3: this function's `border` is load-bearing when the result
/// is passed to a snora `Sheet`, not decorative.** `raised_card` below
/// (`snora::design::card::raised`) draws fill and a 1px border from
/// `tokens.palette.surface_raised` and `tokens.palette.border` — `theme.rs`'s
/// `border_meets_the_wcag_1_4_11_boundary_floor_against_every_surface_in_both_themes`
/// keeps that border at or above the 3:1 SC 1.4.11 floor against every
/// surface it can neighbour, `background` (the `Sheet`'s own fill)
/// included. `Sheet` has no style hook of its own (see the comment on
/// `view.rs`'s `ActiveModal::Resolve` arm, its only call site — not cited
/// by line number here, which drifts on every edit above it) and draws an
/// edge that measures 1.29–1.35:1 — under the floor. `surface()`'s content
/// is the resolve panel's *only* compliant, perceivable edge. Restyling
/// this function onto a borderless container, or passing a `Sheet` some
/// other content that draws no border of its own, would remove that edge
/// silently — every gate in this repo would still pass, because none of
/// them can see inside a `Sheet`.
#[must_use]
pub fn surface<'a, Message: Clone + 'a>(
    tokens: &Tokens,
    size: SurfaceSize,
    title: impl Into<String>,
    on_close: Option<Message>,
    close_id: iced::widget::Id,
    body: impl Into<Element<'a, Message>>,
    footer: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    use iced::widget::{Space, column, container, row, scrollable, text};

    // RFC-071 D1: every dialog's title is `strong` — it is the one line
    // that names what the whole window is, so it outranks the window's own
    // body text.
    let mut header = row![strong(
        text(title.into()).size(snora::design::style::text::title_size(tokens))
    )]
    .align_y(iced::Alignment::Center)
    .spacing(8)
    .push(Space::new().width(Length::Fill));

    let has_close = on_close.is_some();
    if let Some(close_msg) = on_close {
        let t = tokens.clone();
        // RFC-073 D8: `BUTTON_HEIGHT`, the standard icon-only control
        // sizing — every dialog's close control routes through here, so
        // fixing it once fixes every dialog. RFC-075 stage 3: a real
        // `snora::design::control`, with its own id — every window's own
        // "Close" is the same control, drawn here once.
        header = header.push(
            snora::design::control(
                tokens,
                centered_button_row(row![icon::icon_element(&icon::close())]),
            )
            .height(Length::Fixed(BUTTON_HEIGHT))
            .width(Length::Fixed(BUTTON_HEIGHT))
            .id(close_id)
            .on_press(close_msg)
            .style(move |_theme, status| super::buttons::style::ghost(&t, status)),
        );
    }

    // RFC-076 stage 2: `scrollable`'s own default width is `Length::
    // Shrink` (`iced_widget::scrollable`) — found directly, not assumed,
    // chasing a real GUI capture of `add_project_modal`'s own search list
    // rendering past this dialog's right edge. `.height(Shrink)` is
    // already set explicitly, deliberately overriding only that one
    // axis; width was never addressed, because no dialog's own content
    // before this one was ever wide enough inside to expose the default
    // doing something different from `Fill` — a `FillPortion`-sized row
    // inside the body is exactly what exposes it, since `Shrink` reports
    // the content's own unconstrained preferred width rather than the
    // real width this dialog actually resolved to.
    // Task 143 (Review 347 W2) first bounded the body with
    // `max_height(BODY_MAX_HEIGHT)`, a single guessed pixel value that
    // only held at 100% zoom; it was then replaced with `Length::Fill`
    // inside an outer column fixed to the window's own height — which
    // fixed the guessed-pixel defect but introduced a new one (Review 352
    // F1, Task 145 §2): a dialog whose content is far shorter than the
    // window was stretched to the window's height anyway, since the outer
    // column's height was `Fixed`, not merely bounded.
    //
    // This container caps the body instead of filling it:
    // `max_height(max_body_height(...))`, a real ceiling computed from
    // design tokens (never measured by eye — see that function's own doc
    // comment). A container with a `max_height` but no explicit `.height()`
    // defaults to `Length::Shrink` for its content's own hint, so a body
    // shorter than the ceiling renders at its own natural size — avoiding
    // the "body stretches to the ceiling" failure mode a `Fill` body would
    // have reintroduced here. `scrollable`'s own `.height(Shrink)` is
    // unrelated and untouched — see the comment above it; it is what lets
    // this container's `max_height` actually create a scrolling viewport
    // once the body's natural size exceeds the ceiling, rather than a cap
    // iced can silently ignore.
    let bounded_body = container(scrollable(body).height(Length::Shrink).width(Length::Fill))
        .max_height(max_body_height(tokens, size.window_height, has_close));

    // The column is `Shrink` (iced's own default — no `.height()` call),
    // never `Fill` and never `Fixed`: with the body already capped above,
    // the whole dialog now shrinks to its own content and only grows as
    // large as that content, up to the window. A `Fill`/`Fixed` column
    // here would reintroduce exactly the "short content still fills the
    // window" defect `bounded_body`'s cap exists to avoid, just one level
    // up — see the module-level failure-mode note above.
    let content = column![header, bounded_body, footer.into()].spacing(CONTENT_SPACING);

    let sized = container(content)
        .width(Length::Fixed(size.width.0))
        .id(iced::widget::Id::new(CARD_ID));

    raised_card(tokens, sized)
}

/// A raised, opaque card surface — thin wrapper around
/// `snora::design::card::raised`. Used for [`surface`] above and for
/// free-standing floating content (e.g. a dropdown menu, a tooltip) that
/// needs the same opaque, elevated treatment without the header/body/footer
/// structure.
#[must_use]
pub fn raised_card<'a, Message: 'a>(
    tokens: &Tokens,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    snora::design::card::raised(tokens, content)
}

/// RFC-033 Amendment A1: one footer order, for every dialog.
///
/// `leading` actions (Show details, Copy, Back, …) sit on the left.
/// `cancel` and `primary` sit together on the right, Cancel first — the
/// same order in both languages, since knotra has no right-to-left
/// language (Amendment A1). `primary: None` draws `cancel` alone on the
/// right, for a dialog that only reports — its "Cancel"-shaped slot is
/// then really a Close, built by the caller with its own close message
/// and `ghost_control`/`ghost_control_maybe` (Amendment A1: Cancel, and
/// Close in a dialog that only reports, are both plain text/ghost).
///
/// This function only places the controls the caller already built — it
/// has no opinion on their style beyond their position, so a `leading`
/// action keeps whatever style (`primary_control`, `ghost_control`, …)
/// its own call site chose; only `cancel`'s style is prescribed, by the
/// caller's own choice of helper, not by this function.
///
/// The right-hand group (Cancel, then Primary) is built as its own
/// `.wrap()`-ed row (iced 0.14's `Row::wrap`), nested inside a regular,
/// `Length::Fill`-width outer row — never the other way around. A single
/// outer `.wrap()` was tried first and rejected: `Wrapping::layout`
/// (`iced_widget::row`) gives every child `limits.loose()` — the
/// *natural* size, deliberately never more — so a
/// `Space::new().width(Length::Fill)` inside a wrapping row never
/// receives any space to expand into and collapses to zero, leaving
/// Cancel and Primary sitting flush left, right after `leading`, in the
/// ordinary (non-overflow) case — caught directly, not assumed, before
/// anything built on that shape was committed.
///
/// **RFC-033 Amendment A2 (H1): the push to the right is this `Space`,
/// in the regular outer row — never `right`'s own `align_x`.** `right`
/// carries no `Length::Fill` of its own. A first version gave `right`
/// itself `Length::Fill` and right-aligned it with `.align_x`, reasoning
/// that the outer row's own `flex::resolve` — a plain `Row`, never
/// wrapped — would hand a `Length::Fill` child the real remaining space.
/// That much is true, but it missed where `Wrapping::layout` computes
/// its *own* alignment: against `intrinsic_size.width`, the natural
/// width of its own widest line, worked out *before* `right`'s own
/// `Length::Fill` is ever resolved against the space the outer row gave
/// it (`iced_widget::row::Wrapping::layout`'s alignment pass runs, then
/// `limits.resolve` runs after). So the translation `right` applied to
/// right-align its own lines was computed against its own small,
/// pre-resolve intrinsic width, never against the much larger space it
/// actually received — a no-op. Cancel and Primary landed flush left in
/// *every* real dialog (Review 360 H1), while the one
/// `knotra-ui` unit test built to catch exactly this
/// (`dialog_footer_places_cancel_left_of_primary_both_in_the_right_half`
/// below) kept passing anyway, purely because its own chosen `leading`
/// label happens to be wide enough on its own to push Cancel's right
/// edge past the card's midpoint without any real push at all — found by
/// a headless probe directly on a real dialog (see the request), not by
/// reading the layout code alone.
///
/// With `right` left `Length::Shrink`, its resolved width *is* that same
/// intrinsic figure, so `.align_x(Right)` now aligns against the figure
/// it actually renders at — a real alignment, not a no-op — and a
/// `Space::new().width(Length::Fill)` placed in `outer`, directly before
/// `right`, is what the outer row's own `flex::resolve` genuinely gives
/// the real remaining space to, pushing every child after it (`right`
/// alone, here) flush against the row's own trailing edge.
///
/// The right-hand group still needs its own wrap, independent of the
/// outer row's: at the dialog's own narrowest real width, a long dynamic
/// `primary` label (e.g. "Add projects (N)", whose count can push it
/// past a short "Cancel") can need more room than is left after
/// `leading`'s own width — found directly, not assumed, by
/// `label_overflow_guard.rs`'s pre-existing
/// `add_project_search_controls_never_wrap_or_clamp`, which this
/// amendment's own reorder made fail without it. `right`'s own
/// `align_x` (`Horizontal::Right`) keeps it flush against the right edge
/// on *every* line it wraps to, not just its first — Cancel and Primary
/// still never split onto different lines from each other, since a
/// `Wrapping` row only breaks a line *between* children, and this one
/// has only the two.
/// `reason` (Amendment A1 §2 R3) is the *one* reason for the *one*
/// control this footer disables today, if any — never a per-control
/// column built by the caller (`reasoned_control_maybe` or a hand-rolled
/// equivalent would wrap just that control, making it alone taller than
/// its siblings and so, under this row's own `Alignment::Center`,
/// pushing every other control's centre — Cancel's included — down to
/// match: the exact defect `task-142/a/06`–`a/09`/`task-145/b/02` found,
/// 20–30px of drift with nothing to explain it). Rendered once, under
/// the *whole* row, so no sibling's position ever depends on whether
/// one control happens to carry a reason today. Callers pass the bare
/// `*_control_maybe` here (not `reasoned_control_maybe`) and hand its
/// own reason string to this parameter instead — `footer_height()`
/// above already reserves exactly this one line's own height,
/// unconditionally, whichever shape produced it.
#[must_use]
pub fn dialog_footer<'a, Message: Clone + 'a>(
    tokens: &Tokens,
    leading: Vec<Element<'a, Message>>,
    cancel: Element<'a, Message>,
    primary: Option<Element<'a, Message>>,
    reason: Option<&str>,
) -> Element<'a, Message> {
    use iced::widget::{Space, column, row, text};

    let mut right = row![cancel].spacing(8).align_y(iced::Alignment::Center);
    if let Some(primary) = primary {
        right = right.push(primary);
    }
    // No `Length::Fill` here (RFC-033 Amendment A2, H1 — see this
    // function's own doc comment above): `right` stays `Length::Shrink`,
    // so its resolved width is its own intrinsic (natural) size — the
    // same figure `.align_x` aligns its own lines against — and it
    // still wraps onto a second line, each line right-aligned, whenever
    // the room `outer` actually has left for it is too narrow for one
    // line.
    let right: Element<'a, Message> = right
        .wrap()
        .align_x(iced::alignment::Horizontal::Right)
        .into();

    // `outer` is `Length::Fill` so the `Space` below is a genuine flex
    // spacer: `layout::flex::resolve` gives a plain (never wrapped)
    // row's own `Length::Fill` child the real remaining space, pushing
    // every child after it — `right` alone, here — to the row's own
    // trailing edge (RFC-033 Amendment A2, H1).
    let mut outer = row![]
        .spacing(8)
        .align_y(iced::Alignment::Center)
        .width(Length::Fill);
    for action in leading {
        outer = outer.push(action);
    }
    let outer: Element<'a, Message> = outer
        .push(Space::new().width(Length::Fill))
        .push(right)
        .into();

    match reason {
        Some(r) => column![
            outer,
            text(r.to_owned())
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
        ]
        .spacing(REASON_SPACING)
        .into(),
        None => outer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window width `AppState` seeds `window_width` from
    /// (`state.rs::INITIAL_WINDOW_SIZE`) — duplicated here as a literal
    /// rather than imported, since `knotra-ui` does not and should not
    /// depend on `knotra-app`. R3's tolerance is checked against this
    /// value, not derived from it.
    const DEFAULT_WINDOW_WIDTH: f32 = 1100.0;
    /// The application's minimum window width (`main.rs`'s `min_size`).
    const MIN_WINDOW_WIDTH: f32 = 800.0;
    /// A generously wide display, well beyond any realistic laptop/desktop
    /// monitor, to exercise the ceiling.
    const WIDE_WINDOW_WIDTH: f32 = 2560.0;

    /// RFC-051 R3: at the default window width, each variant lands within
    /// 1px of its pre-RFC-051 fixed constant (400 / 520 / 680) — the actual
    /// deviation is under 0.05px (the fractions are `400/520/680 ÷ 1100`,
    /// rounded to four decimal places), so 1px is a deliberately generous
    /// tolerance, not a loose one: it is sub-pixel at any real display scale
    /// factor, chosen to make the assertion legible rather than to just
    /// barely pass.
    #[test]
    fn default_window_width_reproduces_the_pre_rfc_051_constants_within_a_pixel() {
        let cases = [
            (OverlayWidth::Small, 400.0),
            (OverlayWidth::Standard, 520.0),
            (OverlayWidth::Large, 680.0),
        ];
        for (width, expected) in cases {
            let actual = width.pixels(DEFAULT_WINDOW_WIDTH);
            assert!(
                (actual - expected).abs() <= 1.0,
                "{width:?} at {DEFAULT_WINDOW_WIDTH}px: expected within 1px of \
                 {expected}, got {actual}"
            );
        }
    }

    /// RFC-051 R4, the floor half: at the application's minimum window
    /// width, every variant's natural fraction is below its floor (by
    /// construction — the floors were chosen well under 800px precisely so
    /// this holds), so the floor governs and each result is comfortably
    /// less than `MIN_WINDOW_WIDTH` itself — an overlay can never be wider
    /// than the window that contains it, at the narrowest window the
    /// application allows.
    #[test]
    fn minimum_window_width_clamps_to_each_variants_floor_and_never_exceeds_the_window() {
        let cases = [
            (OverlayWidth::Small, 320.0),
            (OverlayWidth::Standard, 420.0),
            (OverlayWidth::Large, 640.0),
        ];
        for (width, floor) in cases {
            let actual = width.pixels(MIN_WINDOW_WIDTH);
            assert_eq!(actual, floor, "{width:?} at {MIN_WINDOW_WIDTH}px");
            assert!(
                actual < MIN_WINDOW_WIDTH,
                "{width:?}'s floor ({actual}) must stay below the window's own \
                 minimum width ({MIN_WINDOW_WIDTH})"
            );
        }
    }

    /// RFC-051 R4, the ceiling half: on a very wide display, every
    /// variant's natural fraction exceeds its ceiling, so the ceiling
    /// governs rather than letting `Large` in particular grow into an
    /// unreadable line length.
    #[test]
    fn wide_window_width_clamps_to_each_variants_ceiling() {
        let cases = [
            (OverlayWidth::Small, 460.0),
            (OverlayWidth::Standard, 600.0),
            (OverlayWidth::Large, 900.0),
        ];
        for (width, ceiling) in cases {
            let actual = width.pixels(WIDE_WINDOW_WIDTH);
            assert_eq!(actual, ceiling, "{width:?} at {WIDE_WINDOW_WIDTH}px");
        }
    }

    /// Task 143 §3 (Review 347 W2): `surface()`'s own footer must stay
    /// inside whatever `window_height` it is given, regardless of how
    /// long the body is — tested directly against `surface()`, not
    /// through the application's `Dialog` host, so this is a test of the
    /// one mechanism this task changed (the body's own height bound), not
    /// entangled with how the host happens to position a dialog that is
    /// already taller than its window.
    ///
    /// Proven to fail against the pre-fix body construction and pass
    /// against this commit's: the body/content block below was reverted
    /// to the old `BODY_MAX_HEIGHT`-only shape (a plain, temporary `Edit`,
    /// restored immediately after — never `git stash`/`reset` in this
    /// shared checkout) and this exact test run both ways. Pre-fix, a
    /// 40-row body at `window_height: 400.0` fails here (the footer
    /// button's bottom edge lands past 300px, since the old body cap was
    /// a fixed 420px with no relation at all to the window); post-fix it
    /// passes, because the body's own bound now comes from `window_height`
    /// itself.
    #[test]
    fn footer_stays_inside_window_height_regardless_of_body_length() {
        use iced::widget::{Space, column, row, text};

        let tokens = crate::theme::KnotraTheme::light().tokens;
        let action_id = iced::widget::Id::new("probe.action");

        // 400.0 is the smallest logical height any real knotra window
        // reaches — the application's 600px minimum window height at its
        // own 150% zoom ceiling (`logical_size_at_zoom`'s own arithmetic
        // in `knotra-app`'s `headless.rs`) — so every case below is a
        // size `surface()` can actually be asked to fit into; a shorter
        // one would only exercise `MIN_DIALOG_HEIGHT`'s own floor, a
        // separate, deliberate trade-off at window sizes this application
        // never actually reaches.
        for &window_height in &[400.0_f32, 480.0, 600.0, 720.0] {
            let mut body = column![];
            for i in 0..40 {
                body = body.push(text(format!("row {i}")));
            }
            let footer = row![
                crate::widget::ghost_control(&tokens, "Action", (), action_id.clone()),
                Space::new().width(Length::Fill),
            ];

            let element: Element<'_, ()> = surface(
                &tokens,
                SurfaceSize {
                    width: OverlayWidth::Standard.resolve(900.0),
                    window_height,
                },
                "Probe",
                None,
                iced::widget::Id::new("probe.close"),
                body,
                footer,
            );

            let mut ui = iced_test::Simulator::with_size(
                iced_test::core::Settings::default(),
                iced::Size::new(900.0, window_height.max(700.0)),
                element,
            );
            let bounds = ui
                .find(action_id.clone())
                .expect("the footer action must still be in the tree")
                .bounds();

            assert!(
                bounds.y + bounds.height <= window_height + 0.5,
                "window_height={window_height}: footer action bottom \
                 ({}) must not exceed window_height ({window_height})",
                bounds.y + bounds.height
            );
        }
    }

    /// Builds a `surface()` with the given body and a plain, reason-less
    /// footer (an action row, same shape `footer_stays_inside_window_
    /// height_regardless_of_body_length` uses), simulated at `window_height`
    /// with a generous window width so wrapping never confounds height.
    ///
    /// Review 356 F2: returns `sized`'s own bounds (found by [`CARD_ID`]),
    /// not the footer action's own bottom edge — the footer stays at the
    /// top of a window-tall card, so reading its own bottom edge never
    /// caught a card that still fills the window regardless of body
    /// length (the original defect's own exact shape; see the test
    /// below's own doc comment).
    fn probe_surface_bounds(body: Element<'_, ()>, window_height: f32) -> iced::Rectangle {
        use iced::widget::{Space, row};

        let tokens = crate::theme::KnotraTheme::light().tokens;
        let footer = row![
            crate::widget::ghost_control(
                &tokens,
                "Action",
                (),
                iced::widget::Id::new("probe.action"),
            ),
            Space::new().width(Length::Fill),
        ];

        let element: Element<'_, ()> = surface(
            &tokens,
            SurfaceSize {
                width: OverlayWidth::Standard.resolve(900.0),
                window_height,
            },
            "Probe",
            None,
            iced::widget::Id::new("probe.close"),
            body,
            footer,
        );

        let mut ui = iced_test::Simulator::with_size(
            iced_test::core::Settings::default(),
            iced::Size::new(900.0, window_height.max(1300.0)),
            element,
        );
        ui.find(iced::widget::Id::new(CARD_ID))
            .expect("the card must still be in the tree")
            .bounds()
    }

    /// **New (Task 145 §2): a short body.** A two-line body must not stretch
    /// the dialog to the window — the defect Review 352 F1 found, where
    /// `overlay.rs`'s old `Length::Fixed(window_height - 48)` column made a
    /// two-line confirmation fill the window. The dialog's own total height
    /// (Review 356 F2: `sized`'s own bounds, by [`CARD_ID`] — not inferred
    /// from the footer action's own bottom edge, which stays at the top of
    /// a window-tall card and so never catches this regression; see
    /// `probe_surface_bounds`'s own doc comment) must be the *same* at
    /// window heights 400 and 1200 — a body this short never reaches
    /// either window's ceiling, so only the content, never the window,
    /// should decide the result — and that height must be well under the
    /// 400 window's own ceiling (`window_height - OUTER_MARGIN` = 352.0),
    /// not merely under 400 itself.
    ///
    /// Proven to fail against the pre-fix `Length::Fixed` column in a
    /// temporary, reverted-and-restored `overlay.rs` edit (never `git
    /// stash`/`reset` in this shared checkout) — twice: Task 145's own
    /// mutation (reverting `bounded_body`'s cap) failed here as before;
    /// Review 356 F2's own mutation, putting the *column* itself back to
    /// `.height(Length::Fixed(window_height - OUTER_MARGIN))` while
    /// leaving `bounded_body` alone, passed the *old* footer-bottom
    /// assertion (the regression F2 names) but fails this one, since the
    /// card's own height still visibly tracks the window
    /// (400.0 - OUTER_MARGIN vs. 1200.0 - OUTER_MARGIN) rather than the
    /// two-line body. See the review request for both transcripts.
    #[test]
    fn a_short_body_does_not_stretch_the_dialog_to_the_window() {
        use iced::widget::{column, text};

        let short_body =
            || -> Element<'static, ()> { column![text("Line one."), text("Line two.")].into() };

        let at_400 = probe_surface_bounds(short_body(), 400.0).height;
        let at_1200 = probe_surface_bounds(short_body(), 1200.0).height;

        assert!(
            (at_400 - at_1200).abs() <= 0.5,
            "a two-line body must give the same dialog height at window \
             heights 400 and 1200, got {at_400} vs {at_1200}"
        );

        let window_400_ceiling = 400.0 - OUTER_MARGIN;
        assert!(
            at_400 < window_400_ceiling,
            "a two-line body's dialog height ({at_400}) must be less than \
             the 400 window's own ceiling ({window_400_ceiling})"
        );
    }

    /// **New (Task 145 §2): the ceiling follows the footer.** A footer with
    /// a reason line beneath its action (the real
    /// `knotra_ui::widget::buttons::reasoned_control_maybe` composition —
    /// built directly here since this module cannot depend on
    /// `knotra-app`'s call sites) must still leave the action wholly inside
    /// the window at `window_height: 400.0` — proving [`footer_height`]'s
    /// reserved room for the reason line is real, not merely declared.
    ///
    /// Found by its own label text, `"Action"`, not its `Id`: a disabled
    /// control (`reasoned_control_maybe` only shows its reason when
    /// `on_press` is `None`, i.e. disabled) is not reachable by `Id`-based
    /// `find` at all — confirmed directly here first (it reports
    /// `SelectorNotFound`), matching `dialog_footer_guard.rs`'s own
    /// documented gotcha ("the button is still in the tree and still fully
    /// drawn, disabled... `ui.find` on the button's own `Id` report[s]
    /// `SelectorNotFound`"). The text selector walks the rendered tree by
    /// content instead, unaffected by focusability.
    #[test]
    fn the_ceiling_follows_the_footer_reason_line() {
        use iced::widget::{Space, column, row, text};

        let tokens = crate::theme::KnotraTheme::light().tokens;

        let footer = row![
            super::super::buttons::reasoned_control_maybe::<()>(
                &tokens,
                "Action",
                None,
                Some("Disabled for a short, one-line reason."),
                super::super::buttons::style::ghost,
                iced::widget::Id::new("probe.action.reasoned"),
            ),
            Space::new().width(Length::Fill),
        ];

        let mut body = column![];
        for i in 0..40 {
            body = body.push(text(format!("row {i}")));
        }

        let element: Element<'_, ()> = surface(
            &tokens,
            SurfaceSize {
                width: OverlayWidth::Standard.resolve(900.0),
                window_height: 400.0,
            },
            "Probe",
            None,
            iced::widget::Id::new("probe.close"),
            body,
            footer,
        );

        let mut ui = iced_test::Simulator::with_size(
            iced_test::core::Settings::default(),
            iced::Size::new(900.0, 700.0),
            element,
        );
        let bounds = ui
            .find("Action")
            .expect("the footer action's own label must still be in the tree")
            .bounds();

        assert!(
            bounds.width > 0.0 && bounds.height > 0.0,
            "the reasoned footer action must have real, non-degenerate \
             bounds, got {bounds:?}"
        );
        assert!(
            bounds.y + bounds.height <= 400.0 + 0.5,
            "with a reason line under the footer action, the action's \
             bottom ({}) must not exceed window_height (400.0)",
            bounds.y + bounds.height
        );
    }

    /// **New (RFC-033 Amendment A2 H4): the ceiling against a real,
    /// wrapping reason.** [`footer_height`]'s own budget reserves room
    /// for exactly one line of reason text (`body.size * body.line_height`,
    /// no multiplier) — [`the_ceiling_follows_the_footer_reason_line`]
    /// only ever proved that budget real against a short, deliberately
    /// one-line synthetic string. A real dialog title and a real
    /// `dialog_footer` reason can each be much longer: the longest real
    /// title across every `surface()` call site
    /// (`plain.remove.title`, 「このプロジェクトを削除しますか？」, found
    /// by reading every title literal passed to `surface(` under
    /// `knotra-app/src/view/`) and the longest real reason across every
    /// `dialog_footer` call site's own reason slot
    /// (`plain.resolve.stop_steps_committed`, conflict.rs's
    /// `stop_control_reason`, 「一部の手順はすでにコミット済みのため、
    /// knotra では安全に取り消せません。お使いの Git ツールで完了させる
    /// か、止めてください。」, found the same way), at the narrowest real
    /// window this handoff's own matrix uses, 533×400 (zoom 150% on the
    /// 800×600 floor) — real enough to wrap onto more than one line at
    /// the card's own width, unlike the existing test's short string.
    ///
    /// This does **not** currently overflow the window: `max_body_height`
    /// floors the body at [`MIN_BODY_HEIGHT`] rather than driving it
    /// negative, and the footer itself is never clamped, so a footer
    /// taller than its own one-line budget simply makes the whole dialog
    /// taller than `footer_height`'s estimate — not taller than the real
    /// ceiling, since nothing in `max_body_height`'s own arithmetic
    /// forces the *total* column to fit inside `window_height` once the
    /// body has already hit its floor. Measured directly below rather
    /// than assumed, matching this handoff's own standing rule that a
    /// pixel claim needs a drawn, measured instrument: the card's own
    /// bottom edge, at this exact title/reason pair and window, still
    /// lands inside the window with real room to spare (measured: a
    /// 193.4px card against a 352px ceiling (`400.0 - OUTER_MARGIN`) at
    /// this real 533×400 window — confirmed not a vacuous pass by a
    /// temporary, reverted mutation of this test's own `window.height`
    /// down to 150.0 and 80.0: the measured card height responds, to
    /// 126.0 and 56.0 respectively, so the assertion is exercising a
    /// real, responsive measurement, not a tautology).
    #[test]
    fn the_ceiling_holds_the_longest_real_title_and_reason_at_533x400() {
        use iced::widget::text;

        let tokens = crate::theme::KnotraTheme::light().tokens;

        const LONGEST_REAL_TITLE: &str = "このプロジェクトを削除しますか？";
        const LONGEST_REAL_REASON: &str = "一部の手順はすでにコミット済みのため、knotra では安全に取り消せません。お使いの Git ツールで完了させるか、止めてください。";

        let cancel: Element<'_, ()> = super::super::buttons::ghost_control(
            &tokens,
            "Cancel",
            (),
            iced::widget::Id::new("probe.cancel"),
        );
        let primary: Element<'_, ()> = super::super::buttons::danger_control_maybe(
            &tokens,
            "Stop",
            None,
            iced::widget::Id::new("probe.primary"),
        );
        let footer = dialog_footer(
            &tokens,
            vec![],
            cancel,
            Some(primary),
            Some(LONGEST_REAL_REASON),
        );

        let window = iced::Size::new(533.0, 400.0);
        let element: Element<'_, ()> = surface(
            &tokens,
            SurfaceSize {
                width: OverlayWidth::Standard.resolve(window.width),
                window_height: window.height,
            },
            LONGEST_REAL_TITLE,
            None,
            iced::widget::Id::new("probe.close"),
            text("Body"),
            footer,
        );

        let mut ui =
            iced_test::Simulator::with_size(iced_test::core::Settings::default(), window, element);
        let card = ui
            .find(iced::widget::Id::new(CARD_ID))
            .expect("the card must still be in the tree")
            .bounds();

        assert!(
            card.y + card.height <= window.height + 0.5,
            "the card's own bottom edge ({}) must not exceed the \
             533×400 window's own height ({}) with the longest real \
             title ({LONGEST_REAL_TITLE:?}) and the longest real \
             dialog_footer reason ({LONGEST_REAL_REASON:?})",
            card.y + card.height,
            window.height
        );
    }

    /// RFC-033 Amendment A1 §1: `dialog_footer`'s own position
    /// guarantee, checked once here rather than once per caller, since
    /// every one of the real call sites (`dialog_footer_guard.rs`'s own
    /// enumeration) only ever assembles its footer through this one
    /// function (D3 item 3's "do it once, where the footer is built").
    /// A `leading` action sits on the left; Cancel and Primary sit
    /// together on the right, Cancel first and never past Primary's own
    /// left edge; both land in the footer's own right half.
    ///
    /// Proven to fail on the pre-amendment shape: temporarily swapping
    /// the two pushes in this function's own `right` row (`primary` then
    /// `cancel`, instead of the reverse) made this test's first
    /// assertion fail — `cancel`'s left edge landed right of, not left
    /// of, `primary`'s — confirmed directly, then reverted (never `git
    /// stash`/`reset` in the shared checkout).
    #[test]
    fn dialog_footer_puts_cancel_and_primary_flush_right_with_a_short_leading_label() {
        // RFC-033 Amendment A3: this test's own previous name and
        // assertions ("both lie in the right half") were A2's own stand-in
        // for the real rule, not the rule itself — see `cases()`'s own
        // doc comment above. It also used to pass on the pre-fix `right`
        // shape for the wrong reason: its own `leading` label ("Show
        // details") happened to be wide enough on its own to push
        // Cancel's right edge past the card's midpoint with zero real
        // push from `dialog_footer` itself. This rewrite uses a
        // deliberately short `leading` label ("Info") instead, so a
        // reintroduced version of the original bug (`right.width(Fill)`,
        // aligned before resolve) cannot hide behind it — confirmed
        // directly: this version fails on that shape, the old one did
        // not.
        let tokens = crate::theme::KnotraTheme::light().tokens;

        let leading_id = iced::widget::Id::new("probe.leading");
        let cancel_id = iced::widget::Id::new("probe.cancel");
        let primary_id = iced::widget::Id::new("probe.primary");

        let leading: Element<'_, ()> =
            super::super::buttons::ghost_control(&tokens, "Info", (), leading_id.clone());
        let cancel: Element<'_, ()> =
            super::super::buttons::ghost_control(&tokens, "Cancel", (), cancel_id.clone());
        let primary: Element<'_, ()> = super::super::buttons::primary_control(
            &tokens,
            "Add projects (12)",
            (),
            primary_id.clone(),
        );

        // Through the real `surface()`, not a bare synthetic container —
        // a `dialog_footer` row given to a plain `container`/`column` at
        // this test's own direct width never receives that width at
        // layout (confirmed directly: both wrappings left `Space::Fill`
        // with nothing to expand into, Cancel sitting at x=0 right after
        // `leading`). `surface()`'s own header row is what actually
        // carries a real `Length::Fill` down through `content`'s column
        // to every sibling, footer included — the same structure every
        // real dialog in this crate renders through.
        let footer_width = 900.0;
        let footer = dialog_footer(&tokens, vec![leading], cancel, Some(primary), None);
        let element: Element<'_, ()> = surface(
            &tokens,
            SurfaceSize {
                width: OverlayWidth::Standard.resolve(footer_width),
                window_height: 400.0,
            },
            "Probe",
            None,
            iced::widget::Id::new("probe.close"),
            iced::widget::text("Body"),
            footer,
        );

        let mut ui = iced_test::Simulator::with_size(
            iced_test::core::Settings::default(),
            iced::Size::new(footer_width, 700.0),
            element,
        );
        let leading_bounds = ui
            .find(leading_id)
            .expect("the leading action must still be in the tree")
            .bounds();
        let cancel_bounds = ui
            .find(cancel_id)
            .expect("Cancel must still be in the tree")
            .bounds();
        let primary_bounds = ui
            .find(primary_id)
            .expect("Primary must still be in the tree")
            .bounds();

        // RFC-033 Amendment A3 §2, first bullet (Cancel and Primary share
        // a line here — nothing wraps at this probe's own width): Primary
        // flush with the card's own right edge; Cancel's right edge left
        // of Primary's left edge with the gap between them equal to the
        // footer's own spacing (8px), nothing else between them.
        //
        // The card's own real bounds, by instrument (`surface_card_id`),
        // not the `OverlayWidth` formula recomputed by hand — confirmed
        // directly that the two differ here by more than this check's own
        // tolerance, so only the real, rendered card bounds are trustworthy.
        let card_bounds = ui
            .find(surface_card_id())
            .expect("the card itself must be in the tree")
            .bounds();
        let card_right_edge = card_bounds.x + card_bounds.width;
        let primary_right_edge = primary_bounds.x + primary_bounds.width;
        assert!(
            (primary_right_edge - card_right_edge).abs() <= 0.5,
            "Primary's right edge ({primary_right_edge}) must sit within 0.5px of the card's \
             own right edge ({card_right_edge}), card={card_bounds:?}"
        );
        let cancel_right_edge = cancel_bounds.x + cancel_bounds.width;
        let gap = primary_bounds.x - cancel_right_edge;
        assert!(
            (gap - 8.0).abs() <= 0.5,
            "the gap between Cancel's right edge ({cancel_right_edge}) and Primary's left edge \
             ({}) must equal the footer's own spacing (8px, within 0.5px) — found {gap}px",
            primary_bounds.x
        );
        assert!(
            leading_bounds.x + leading_bounds.width <= cancel_bounds.x + 0.5,
            "the leading action's right edge ({}) must lie left of Cancel's left edge ({})",
            leading_bounds.x + leading_bounds.width,
            cancel_bounds.x
        );
    }
}
