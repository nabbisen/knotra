use super::*;
use crate::config::AppConfig;
use crate::state::AppState;

// RFC-035 R22's "most annoying and least obvious"
// regression — `j`/`k`/`↓`/`↑` must not move card focus out from under
// the search field — moved to `focus_ops::advance_card_focus` itself
// (RFC-075 D6: it now queries real focus, so a plain `AppState` value
// can no longer stand in for "the search field is focused" the way
// this test's `state.dashboard_focus` did). Covered by the acceptance
// tests in `keyboard_acceptance.rs` instead, which drive the real
// search field through the harness.

fn released(key: keyboard::Key) -> keyboard::Event {
    keyboard::Event::KeyReleased {
        key,
        modified_key: keyboard::Key::Unidentified,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
    }
}

fn pressed(key: keyboard::Key, modifiers: keyboard::Modifiers) -> keyboard::Event {
    keyboard::Event::KeyPressed {
        key,
        modified_key: keyboard::Key::Unidentified,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: None,
        repeat: false,
    }
}

/// RFC-066 Amendment A2. **Seen to fail first**, against the fallback
/// this replaced: the old subscription closure ended `Message::Tick`
/// for anything that was not `Event::KeyPressed` at all, so a release
/// — reconstructed here exactly as the baseline handled it — mapped to
/// `Tick`, not nothing.
#[test]
fn a_key_release_produces_no_shortcut() {
    let event = released(keyboard::Key::Named(keyboard::key::Named::Tab));
    assert_eq!(shortcut_for_event(event), None);
}

#[test]
fn a_modifiers_change_produces_no_shortcut() {
    let event = keyboard::Event::ModifiersChanged(keyboard::Modifiers::SHIFT);
    assert_eq!(shortcut_for_event(event), None);
}

#[test]
fn a_letter_that_is_not_a_shortcut_produces_none() {
    let event = pressed(
        keyboard::Key::Character("x".into()),
        keyboard::Modifiers::empty(),
    );
    assert_eq!(shortcut_for_event(event), None);
}

#[test]
fn a_real_shortcut_still_maps_through_filter_map() {
    let event = pressed(
        keyboard::Key::Named(keyboard::key::Named::Escape),
        keyboard::Modifiers::empty(),
    );
    assert_eq!(shortcut_for_event(event), Some(ShortcutMessage::Close));
}

/// RFC-066 D7/R7: the sheet's rows — RFC D7's original nine, plus
/// RFC-071 stage 4 D11's three zoom rows — each with an example `(Key,
/// Modifiers)` and the `ShortcutMessage` it must produce through
/// `shortcut_for`. A row whose "Keys" column lists more than one key
/// (e.g. "Tab / Shift+Tab") is exercised at every key it lists, not
/// just one — the point of "an example per row" is that the sheet
/// cannot lie, and a sheet that shows a key this test never checks
/// could still lie about it. RFC-075 §2/§3: row 1 ("Enter / Space") is
/// an exception — true, but no longer reached through `shortcut_for`
/// at all: every real `snora::design::Control` presses itself on
/// Enter/Space while it holds focus, before the keyboard subscription
/// could ever produce a message for this function to map
/// (`ShortcutMessage::ActivateFocused` retired with it).
#[test]
fn every_sheet_row_maps_through_shortcut_for_and_every_shortcut_message_has_a_row() {
    use keyboard::key::Named;
    let ctrl = keyboard::Modifiers::CTRL;
    let none = keyboard::Modifiers::empty();
    let shift = keyboard::Modifiers::SHIFT;

    // (row index into `shortcuts_overlay::BINDINGS`, the key pressed,
    // its modifiers, the message `shortcut_for` must produce for it).
    let cases: &[(usize, keyboard::Key, keyboard::Modifiers, ShortcutMessage)] = &[
        (
            0,
            keyboard::Key::Named(keyboard::key::Named::Tab),
            none,
            ShortcutMessage::FocusNext,
        ),
        (
            0,
            keyboard::Key::Named(keyboard::key::Named::Tab),
            shift,
            ShortcutMessage::FocusPrevious,
        ),
        (
            2,
            keyboard::Key::Named(Named::Escape),
            none,
            ShortcutMessage::Close,
        ),
        (
            3,
            keyboard::Key::Named(Named::ArrowUp),
            none,
            ShortcutMessage::ArrowUp,
        ),
        (
            3,
            keyboard::Key::Named(Named::ArrowDown),
            none,
            ShortcutMessage::ArrowDown,
        ),
        (
            4,
            keyboard::Key::Character("j".into()),
            none,
            ShortcutMessage::CardFocusNext,
        ),
        (
            4,
            keyboard::Key::Character("k".into()),
            none,
            ShortcutMessage::CardFocusPrevious,
        ),
        (
            5,
            keyboard::Key::Character("/".into()),
            none,
            ShortcutMessage::FocusSearchBare,
        ),
        (
            5,
            keyboard::Key::Character("/".into()),
            ctrl,
            ShortcutMessage::FocusSearch,
        ),
        (
            6,
            keyboard::Key::Character("r".into()),
            ctrl,
            ShortcutMessage::Refresh,
        ),
        (
            7,
            keyboard::Key::Character("k".into()),
            ctrl,
            ShortcutMessage::OpenContextOps,
        ),
        (
            8,
            keyboard::Key::Character("t".into()),
            ctrl,
            ShortcutMessage::OpenFreezer,
        ),
        (
            9,
            keyboard::Key::Character("+".into()),
            ctrl,
            ShortcutMessage::ZoomIn,
        ),
        (
            9,
            keyboard::Key::Character("=".into()),
            ctrl,
            ShortcutMessage::ZoomIn,
        ),
        (
            10,
            keyboard::Key::Character("-".into()),
            ctrl,
            ShortcutMessage::ZoomOut,
        ),
        (
            11,
            keyboard::Key::Character("0".into()),
            ctrl,
            ShortcutMessage::ZoomReset,
        ),
    ];

    assert_eq!(
        crate::view::shortcuts_overlay::BINDINGS.len(),
        12,
        "RFC D7's nine rows, plus stage 4 D11's three zoom rows — \
         update `cases` above if this changes"
    );

    let mut covered: Vec<ShortcutMessage> = Vec::new();
    for (row, key, modifiers, expected) in cases {
        let row_label = crate::view::shortcuts_overlay::BINDINGS[*row].keys;
        assert_eq!(
            shortcut_for(key, *modifiers),
            Some(expected.clone()),
            "row {row} ({row_label}): {key:?} with {modifiers:?} must map to {expected:?}"
        );
        covered.push(expected.clone());
    }

    let all_producible = [
        ShortcutMessage::Refresh,
        ShortcutMessage::OpenContextOps,
        ShortcutMessage::OpenFreezer,
        ShortcutMessage::FocusSearch,
        ShortcutMessage::Close,
        ShortcutMessage::FocusNext,
        ShortcutMessage::FocusPrevious,
        ShortcutMessage::FocusSearchBare,
        ShortcutMessage::CardFocusNext,
        ShortcutMessage::CardFocusPrevious,
        ShortcutMessage::ArrowDown,
        ShortcutMessage::ArrowUp,
        ShortcutMessage::ZoomIn,
        ShortcutMessage::ZoomOut,
        ShortcutMessage::ZoomReset,
    ];
    for message in &all_producible {
        assert!(
            covered.contains(message),
            "{message:?} is producible by shortcut_for but has no row"
        );
    }
}

/// RFC-051 R2: `window_width` and `width_mode` are both set on the same
/// line in `Message::WindowResized`'s handler, so they cannot drift in
/// that handler today — but the only way they *could* drift is someone
/// editing exactly that line later, which is exactly when nobody
/// re-checks a property that was true "by construction". Drives the
/// real `update()` dispatch rather than re-deriving the pairing by
/// hand, so this fails the moment the handler actually stops setting
/// them together, not only when a hand-written duplicate of the
/// invariant would.
#[test]
fn window_resized_keeps_window_width_and_width_mode_paired() {
    let mut state = AppState::new(AppConfig::default());

    let _ = update(
        &mut state,
        Message::WindowResized(iced::Size::new(900.0, 700.0)),
    );

    assert_eq!(state.window_width, 900.0);
    assert_eq!(
        state.width_mode,
        crate::view::dashboard::WidthMode::from_width(state.window_width)
    );
    // window_height is set on the same line, for the same
    // reason window_width is a real state field rather than
    // `responsive`'s own closure argument.
    assert_eq!(state.window_height, 700.0);
}

// ---------------------------------------------------------------------------
// RFC-087 stage 3: no light flash at the start
// ---------------------------------------------------------------------------

fn state_with_theme(theme: knotra_ui::ThemeChoice) -> AppState {
    AppState::new(AppConfig {
        theme,
        ..AppConfig::default()
    })
}

// `KnotraTheme` derives only `Debug`/`Clone` (RFC-033 D7's own token bundle has no reason to be
// compared for equality in production code) — `Debug` text stands in for equality in these tests.
fn theme_fingerprint(theme: &knotra_ui::KnotraTheme) -> String {
    format!("{theme:?}")
}

/// `mundy::Preferences` is `#[non_exhaustive]`: built from `Default`, then its own `pub` fields
/// assigned directly, since a struct-expression with `..Default::default()` is still refused for
/// a non-exhaustive type from outside its crate (E0639).
fn mundy_prefs(color_scheme: mundy::ColorScheme, contrast: mundy::Contrast) -> mundy::Preferences {
    let mut prefs = mundy::Preferences::default();
    prefs.color_scheme = color_scheme;
    prefs.contrast = contrast;
    prefs
}

/// Every non-`System` choice must never call `read` at all — the answer would never be used.
#[test]
fn only_system_asks_the_system() {
    for theme in [
        knotra_ui::ThemeChoice::Light,
        knotra_ui::ThemeChoice::Dark,
        knotra_ui::ThemeChoice::HighContrastLight,
        knotra_ui::ThemeChoice::HighContrastDark,
    ] {
        let mut state = state_with_theme(theme);
        let before = (state.system_appearance, theme_fingerprint(&state.theme));
        apply_startup_system_appearance(&mut state, || {
            panic!("read must not be called for {theme:?}")
        });
        assert_eq!(
            (state.system_appearance, theme_fingerprint(&state.theme)),
            before,
            "{theme:?} changed state even though read was never called"
        );
    }
}

#[test]
fn system_asks_and_applies_a_real_answer() {
    let mut state = state_with_theme(knotra_ui::ThemeChoice::System);
    let answered = snora::system::SystemAppearance::default()
        .with_scheme(snora::design::Scheme::Dark)
        .with_contrast(snora::system::SystemContrast::NoPreference);

    apply_startup_system_appearance(&mut state, || Some(answered));

    assert_eq!(state.system_appearance, answered);
    assert_eq!(
        theme_fingerprint(&state.theme),
        theme_fingerprint(&knotra_ui::KnotraTheme::from_choice(
            knotra_ui::ThemeChoice::System,
            answered
        ))
    );
}

/// No answer (a timeout, or a system that cannot say): the default already in `state` — set by
/// `AppState::new_with_paths` before this ever runs — stands untouched. No banner, nothing saved:
/// this function touches only `system_appearance` and `theme`, and only when `read` answers.
#[test]
fn no_answer_leaves_the_default_standing() {
    let mut state = state_with_theme(knotra_ui::ThemeChoice::System);
    let before = (state.system_appearance, theme_fingerprint(&state.theme));

    apply_startup_system_appearance(&mut state, || None);

    assert_eq!(
        (state.system_appearance, theme_fingerprint(&state.theme)),
        before
    );
}

/// An answer that resolves to the same theme the default already produces changes nothing a
/// person would see — `resolve`'s own idempotence at this call site, not new logic here.
#[test]
fn the_same_answer_twice_changes_nothing_on_screen() {
    let mut state = state_with_theme(knotra_ui::ThemeChoice::System);
    let before_theme = theme_fingerprint(&state.theme);
    let no_preference = snora::system::SystemAppearance::default();

    apply_startup_system_appearance(&mut state, || Some(no_preference));
    assert_eq!(theme_fingerprint(&state.theme), before_theme);

    apply_startup_system_appearance(&mut state, || Some(no_preference));
    assert_eq!(theme_fingerprint(&state.theme), before_theme);
}

/// `mundy::Preferences` -> `SystemAppearance`, kept in step with snora's own (private)
/// `scheme_from`/`contrast_from`: every `ColorScheme` and every `Contrast` variant, each case.
#[test]
fn mundy_mapping_matches_snora_s_own_case_by_case() {
    let prefs = mundy_prefs;

    assert_eq!(
        system_appearance_from_mundy(prefs(
            mundy::ColorScheme::Light,
            mundy::Contrast::NoPreference
        ))
        .scheme,
        Some(snora::design::Scheme::Light)
    );
    assert_eq!(
        system_appearance_from_mundy(prefs(
            mundy::ColorScheme::Dark,
            mundy::Contrast::NoPreference
        ))
        .scheme,
        Some(snora::design::Scheme::Dark)
    );
    assert_eq!(
        system_appearance_from_mundy(prefs(
            mundy::ColorScheme::NoPreference,
            mundy::Contrast::NoPreference
        ))
        .scheme,
        None,
        "no preference must never become a guessed scheme"
    );

    assert_eq!(
        system_appearance_from_mundy(prefs(
            mundy::ColorScheme::NoPreference,
            mundy::Contrast::More
        ))
        .contrast,
        snora::system::SystemContrast::More
    );
    assert_eq!(
        system_appearance_from_mundy(prefs(
            mundy::ColorScheme::NoPreference,
            mundy::Contrast::NoPreference
        ))
        .contrast,
        snora::system::SystemContrast::NoPreference
    );
}
