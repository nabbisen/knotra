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

use super::buttons::centered_button_row;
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

/// A floor under [`max_dialog_height`], so an extreme window/zoom
/// combination is never asked to lay out a negative or zero height.
const MIN_DIALOG_HEIGHT: f32 = 160.0;

/// The dialog's own column never grows taller than this: the window's
/// current height in logical pixels, less [`OUTER_MARGIN`], floored at
/// [`MIN_DIALOG_HEIGHT`]. `window_height` is already zoom-divided before
/// `surface()` ever sees it -- see `AppState::window_height`'s own doc
/// comment for the instrument that confirmed this (Task 143 §2).
fn max_dialog_height(window_height: f32) -> f32 {
    (window_height - OUTER_MARGIN).max(MIN_DIALOG_HEIGHT)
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
    // Task 143 (Review 347 W2): the body's own bound used to be
    // `max_height(BODY_MAX_HEIGHT)`, a single guessed pixel value that
    // only held at 100% zoom. Now the OUTER column below is
    // `Length::Fixed` at the window's own actual height, and this
    // container takes `Length::Fill` of that fixed budget — iced's flex
    // layout gives `header`/`footer` (both `Shrink`) their natural size
    // first, so they always render in full, and whatever is left over
    // goes to this container, clipping (and letting `scrollable` scroll)
    // only the body. `scrollable`'s own `.height(Shrink)` is unrelated and
    // untouched — see the comment above it.
    let bounded_body =
        container(scrollable(body).height(Length::Shrink).width(Length::Fill)).height(Length::Fill);

    let content = column![header, bounded_body, footer.into()]
        .spacing(16)
        .height(Length::Fixed(max_dialog_height(size.window_height)));

    let sized = container(content).width(Length::Fixed(size.width.0));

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
}
