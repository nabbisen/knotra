use super::*;

/// The window width `AppState` seeds `window_width` from
/// (`state.rs::INITIAL_WINDOW_SIZE`) — duplicated here as a literal
/// rather than imported, since `knotra-ui` does not and should not
/// depend on `knotra-app`. RFC-051 R3's tolerance is checked against
/// this value, not derived from it.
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

/// `surface()`'s own footer must stay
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
/// Returns `sized`'s own bounds (found by [`CARD_ID`]),
/// not the footer action's own bottom edge — the footer stays at the
/// top of a window-tall card, so reading its own bottom edge never
/// caught a card that still fills the window regardless of body
/// length (the original defect's own exact shape; see the test
/// below's own doc comment).
fn probe_surface_bounds(body: Element<'_, ()>, window_height: f32) -> iced::Rectangle {
    use iced::widget::{Space, row};

    let tokens = crate::theme::KnotraTheme::light().tokens;
    let footer = row![
        crate::widget::ghost_control(&tokens, "Action", (), iced::widget::Id::new("probe.action"),),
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

/// **New: a short body.** A two-line body must not stretch
/// the dialog to the window — the defect found, where
/// `overlay.rs`'s old `Length::Fixed(window_height - 48)` column made a
/// two-line confirmation fill the window. The dialog's own total height
/// (`sized`'s own bounds, by [`CARD_ID`] — not inferred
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
/// stash`/`reset` in this shared checkout) — twice: one
/// mutation (reverting `bounded_body`'s cap) failed here as before;
/// a second mutation, putting the *column* itself back to
/// `.height(Length::Fixed(window_height - OUTER_MARGIN))` while
/// leaving `bounded_body` alone, passed the *old* footer-bottom
/// assertion (the named regression) but fails this one, since the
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

/// **New: the ceiling follows the footer.** A footer with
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

/// RFC-033 Amendment A1 §2: a 60-letter, no-space title (the shape a real
/// project name takes — `view::overlays::conflict`'s own resolve dialog is
/// the one real window that interpolates a project name into its title,
/// surveyed directly across every `surface(` call site under
/// `knotra-app/src/view/`) must still leave the close control at its own
/// full, unsquezed size, and must wrap rather than overflow past it.
///
/// **The instrument.** Neither the title text nor the header row carries
/// an `iced::widget::Id` of its own (`text` has none in iced 0.14; adding
/// one to the header row just for this probe would mean a second,
/// test-only id on a production widget tree, the thing `CARD_ID`'s own
/// doc already explains this crate avoids). What is addressable, and
/// enough to prove the point structurally rather than assert it: the
/// close control's own `close_id` (must stay `BUTTON_HEIGHT` square — a
/// title that pushed past it, pre-`WordOrGlyph`, squeezed this exact
/// control, the defect `header`'s own doc comment names), and
/// [`CARD_ID`]'s own total height, which a `Shrink`-height header
/// genuinely grows by when its title lays out onto a second line — not a
/// number this test invents, but a real comparison against the *same*
/// `surface()` with a short title at the *same* width, so the delta is
/// the header's own extra line and nothing else (body and footer are
/// identical, minimal, and empty in both builds).
///
/// Found red on macOS CI, confirmed not a regression: `iced_test::
/// Simulator::with_size(Settings::default(), ...)` here (not this
/// crate's own `test_support::Harness`) falls back to `Fira Sans`
/// (`iced_test`'s own default), installed only on the Linux CI runner —
/// the same gap `checkbox::tests`/`link::tests`' own sibling pixel tests
/// already name and skip elsewhere in this font-dependent, never on
/// macOS/Windows where some other substitute face's own real glyph
/// widths make a 60-`W` title wrap by a different, untested amount.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "measures a real line-wrap by rendered height — `Fira Sans` (`iced_test`'s own \
              default font) is installed only on the Linux CI runner, `checkbox::tests`/`link::\
              tests`'s own precedent; the growth this measures would be some other font's on \
              macOS/Windows"
)]
fn a_60_letter_no_space_title_wraps_inside_the_word_and_never_squeezes_close() {
    use iced::widget::{Space, row, text};

    let tokens = crate::theme::KnotraTheme::light().tokens;
    let close_id = iced::widget::Id::new("probe.close");
    // Narrow enough that even a real, shorter title would have little
    // slack beside a `BUTTON_HEIGHT` close control — `OverlayWidth::
    // Standard` at the application's own minimum window width
    // (`MIN_WINDOW_WIDTH`, duplicated at the top of this file).
    let width = OverlayWidth::Standard.resolve(MIN_WINDOW_WIDTH);
    let window_height = 600.0;

    let build = |title: &str| -> f32 {
        let footer = row![Space::new().width(Length::Fill)];
        let element: Element<'_, ()> = surface(
            &tokens,
            SurfaceSize {
                width,
                window_height,
            },
            title.to_owned(),
            Some(()),
            close_id.clone(),
            text(""),
            footer,
        );
        let mut ui = iced_test::Simulator::with_size(
            iced_test::core::Settings::default(),
            iced::Size::new(width.0.max(900.0), window_height),
            element,
        );
        let close_bounds = ui
            .find(close_id.clone())
            .expect("the close control must still be in the tree")
            .bounds();
        assert!(
            (close_bounds.width - BUTTON_HEIGHT).abs() <= 0.5
                && (close_bounds.height - BUTTON_HEIGHT).abs() <= 0.5,
            "title={title:?}: close control must stay {BUTTON_HEIGHT}x{BUTTON_HEIGHT}, found \
             {close_bounds:?}"
        );
        ui.find(surface_card_id())
            .expect("the card itself must be in the tree")
            .bounds()
            .height
    };

    let short_card_height = build("Resolve conflict");
    // "W" — one of the widest Latin glyphs — so 60 of them in one run
    // cannot possibly fit this width even generously; a narrower letter
    // repeated the same 60 times could still fit on one line at some
    // widths, which would prove nothing about the fallback path.
    let long_title = "W".repeat(60);
    let long_card_height = build(&long_title);

    // One extra title line, at minimum, once a 60-letter word no longer
    // fits beside the close control at this width — `header_height`'s
    // own single-line estimate gives the per-line height to compare the
    // real growth against (never the growth itself: that must come from
    // the live, `Shrink`-measured card, not a second hand computation of
    // the same number this test is trying to check).
    let title = tokens.typography.title;
    let min_extra_line = title.size * title.line_height * 0.5;
    assert!(
        long_card_height > short_card_height + min_extra_line,
        "a 60-letter, no-space title must wrap onto a second line, growing the card past a \
         short title's own height by at least half a title line ({min_extra_line}px) — short \
         title height={short_card_height}, long title height={long_card_height}"
    );
}
