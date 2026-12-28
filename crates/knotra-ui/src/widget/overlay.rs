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
    /// above the window's actual width (R4), including the conflicted-file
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

/// Margin reserved outside the dialog's own column -- the raised card's
/// outer padding plus a small inset, so the
/// dialog's edge never touches the window's. This is the function's own
/// fixed chrome, known exactly; it is not where the old `BODY_MAX_HEIGHT`
/// went wrong, which guessed a single value for the *body* that only held
/// at 100% zoom. The body itself is never capped by a guessed number here
/// any more -- see [`surface`]'s own body.
const OUTER_MARGIN: f32 = 48.0;

/// `sized`'s own id, so a test can read the dialog's real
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

/// `surface()`'s own body scrollable, by instrument (RFC-033 Amendment A1
/// §4) — so `tab_stop_guard.rs` can tell which of a dialog's own Tab stops
/// actually sit inside the scrolling body and which (the header's close
/// control, any future header/footer stop) do not, instead of assuming
/// every stop in a "dialog: " scene is equally exempt from the window's
/// own bottom edge. The header and footer are this scrollable's own
/// siblings in `surface()`'s `column![header, bounded_body, footer]`,
/// never inside it, regardless of scene.
const CARD_BODY_SCROLL_ID: &str = "knotra_ui.surface.card_body_scroll";

/// [`CARD_BODY_SCROLL_ID`], as a real `iced::widget::Id`.
#[must_use]
pub fn surface_card_body_scroll_id() -> iced::widget::Id {
    iced::widget::Id::new(CARD_BODY_SCROLL_ID)
}

/// The gap `surface()`'s own `column![header, bounded_body, footer]` puts
/// between each of its three children -- named so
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

/// The ceiling on the dialog **body**'s own height (real measurement
/// replaced a `Length::Fixed` on the whole column that made every dialog
/// as tall as the window, short content included):
/// the window's current height in logical pixels, less [`OUTER_MARGIN`],
/// the header ([`header_height`]), the footer ([`footer_height`]), and the
/// two [`CONTENT_SPACING`] gaps the column puts around the body -- floored
/// at [`MIN_BODY_HEIGHT`]. `window_height` is already zoom-divided before
/// `surface()` ever sees it -- see `AppState::window_height`'s own doc
/// comment for the instrument that confirmed this.
fn max_body_height(tokens: &Tokens, window_height: f32, has_close: bool) -> f32 {
    let budget = window_height
        - OUTER_MARGIN
        - header_height(tokens, has_close)
        - footer_height(tokens)
        - CONTENT_SPACING * 2.0;
    budget.max(MIN_BODY_HEIGHT)
}

/// `surface()`'s width and the window's own height, bundled into one
/// parameter so the function stays at seven parameters rather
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
/// **The dialog's own height follows its content, never the other way
/// round.** The column (`header`/`bounded_body`/
/// `footer`) is `Shrink`, and only `bounded_body`'s own container carries a
/// `max_height`, from [`max_body_height`] — never `Fill` and never
/// `Fixed` anywhere in this function. A `Fixed`/`Fill` column, or a `Fill`
/// body, both failed in practice: `Fixed` at the window's height stretched
/// every dialog to the window regardless of content (the defect found —
/// a two-line confirmation filled the window); `Fill` would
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
/// `size.window_height` is the window's own current height in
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
    use iced::widget::{column, container, row, scrollable, text};

    // RFC-071 D1: every dialog's title is `strong` — it is the one line
    // that names what the whole window is, so it outranks the window's own
    // body text.
    //
    // RFC-033 "every Tab stop can be seen" handoff §1/§2: found live by the
    // walk, not assumed — at a narrow enough window, a long enough title
    // (confirmed in Japanese, "リストから削除"/"停止して編集を破棄") left no
    // room for the close control's own `Length::Fixed(BUTTON_HEIGHT)`
    // square, and iced's flex still compressed it below that fixed size
    // rather than leaving it alone (the close control is `every dialog's
    // own "Close"`, per its own comment below — so every dialog shared the
    // one defect). `Length::Fill` here, not a trailing `Space::Fill`
    // spacer: the title now claims whatever width the close control (and
    // the row's own spacing) leaves it, and `text`'s own default
    // `Wrapping::Word` wraps it onto a second line the moment that is not
    // enough — the header row is `Shrink`-height, so it simply grows
    // taller, the way Amendment A6 already asks a scrollable body to give
    // way instead of squeezing a neighbour; nothing here before this fix
    // ever gave the close control's own fixed square a reason to shrink.
    let mut header = row![strong(
        text(title.into())
            .size(snora::design::style::text::title_size(tokens))
            .width(Length::Fill)
            // RFC-033 Amendment A1 §2: `Wrapping::Word` alone has nothing to
            // break on in a title with no spaces (a 60-letter project name,
            // say) — it still overflows past the close control on the
            // right, because a word that does not fit on its own line is
            // simply not wrapped. `WordOrGlyph` wraps at word boundaries
            // first, exactly as before for an ordinary title, and only
            // falls back to breaking inside the word when that single word
            // alone is wider than the space `Length::Fill` above gives it.
            .wrapping(iced::advanced::text::Wrapping::WordOrGlyph)
    )]
    .align_y(iced::Alignment::Center)
    .spacing(8);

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
    // This body was first bounded with
    // `max_height(BODY_MAX_HEIGHT)`, a single guessed pixel value that
    // only held at 100% zoom; it was then replaced with `Length::Fill`
    // inside an outer column fixed to the window's own height — which
    // fixed the guessed-pixel defect but introduced a new one: a dialog
    // whose content is far shorter than the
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
    let bounded_body = container(
        scrollable(body)
            .height(Length::Shrink)
            .width(Length::Fill)
            .id(surface_card_body_scroll_id()),
    )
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
/// *every* real dialog, while the one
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
/// match: the exact defect found before,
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
mod tests;
