//! RFC-087 handoff "Same as system" §4: the three state-level rules D3
//! describes, each a real round trip through `crate::app::update` (never
//! a plain function call) — "a new answer changes the theme only when
//! the choice is Same as system", "choosing Same as system applies the
//! last answer at once", and "'Read again' keeps the answer". D2's own
//! table and "every other choice ignores every answer" are
//! `knotra-ui/src/theme/tests.rs`'s own `system_choice_draws_each_cell_
//! of_d2s_table`/`every_non_system_choice_ignores_every_system_answer` —
//! a pure function of `(ThemeChoice, SystemAppearance)`, with no
//! `AppState` of its own to drive here.

use super::*;
use crate::message::StartupBannerMessage;

fn dark_answer() -> snora::system::SystemAppearance {
    snora::system::SystemAppearance::default().with_scheme(snora::design::Scheme::Dark)
}

/// D3: any choice but `System` ignores a new system answer entirely —
/// `state.theme` is bit-for-bit unchanged, though the answer is still
/// stored (for whenever the choice becomes `System`).
#[test]
fn system_appearance_changed_leaves_the_theme_untouched_for_a_non_system_choice() {
    let mut state = make_state();
    state.config.theme = knotra_ui::ThemeChoice::Dark;
    state.theme = knotra_ui::KnotraTheme::from_choice(state.config.theme, state.system_appearance);
    let before = state.theme.tokens.clone();

    dispatch(&mut state, Message::SystemAppearanceChanged(dark_answer()));

    assert_eq!(
        state.theme.tokens, before,
        "a choice other than System must ignore the new answer"
    );
    assert_eq!(
        state.system_appearance,
        dark_answer(),
        "the answer is still stored, for whenever the choice becomes System"
    );
}

/// D3: with the choice already `System`, a new answer does rebuild the
/// theme — the other half of "only when the choice is Same as system".
#[test]
fn system_appearance_changed_rebuilds_the_theme_when_the_choice_is_system() {
    let mut state = make_state();
    state.config.theme = knotra_ui::ThemeChoice::System;

    dispatch(&mut state, Message::SystemAppearanceChanged(dark_answer()));

    assert_eq!(state.theme.tokens, knotra_ui::KnotraTheme::dark().tokens);
}

/// D3: "choosing Same as system applies the last answer at once" — the
/// subscription has already reported dark *before* the choice changes;
/// choosing System in Settings must draw dark immediately, with no
/// further `SystemAppearanceChanged` needed.
#[test]
fn choosing_same_as_system_applies_the_already_known_answer_at_once() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    let mut state = make_state_with_paths(paths);
    // RFC-087 stage 2 D2 made `System` the default — set an explicit
    // non-System choice here so the test still exercises "not yet System"
    // before "chosen", rather than starting already-System by coincidence
    // of the new default.
    state.config.theme = knotra_ui::ThemeChoice::Light;
    state.theme = knotra_ui::KnotraTheme::from_choice(state.config.theme, state.system_appearance);

    dispatch(&mut state, Message::SystemAppearanceChanged(dark_answer()));
    assert_eq!(
        state.theme.tokens,
        knotra_ui::KnotraTheme::light().tokens,
        "sanity: still Light while the choice is Light, not System"
    );

    dispatch(
        &mut state,
        Message::Settings(SettingsMessage::ThemeChanged(
            knotra_ui::ThemeChoice::System,
        )),
    );

    assert_eq!(
        state.theme.tokens,
        knotra_ui::KnotraTheme::dark().tokens,
        "choosing System must apply the already-known answer immediately"
    );
}

/// D3: "'Read again' keeps the answer" — re-reading `config.toml` must
/// not reset `state.system_appearance` to "no preference"; the rebuilt
/// theme must use the answer the subscription already reported, not a
/// fresh default.
#[test]
fn read_again_keeps_the_system_answer() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
    std::fs::write(&paths.config_file, "theme = \"system\"\n").expect("config.toml");
    let mut state = make_state_with_paths(paths);
    // RFC-087 stage 2 D2 made `System` the default, so `make_state_with_
    // paths`'s own `AppConfig::default()` no longer demonstrates "the
    // file has not been read yet" on its own (it would already match the
    // file's own `theme = "system"` by coincidence) — set an explicit
    // non-System in-memory choice instead, so "Read again" below has an
    // actual change to prove.
    state.config.theme = knotra_ui::ThemeChoice::Light;
    state.theme = knotra_ui::KnotraTheme::from_choice(state.config.theme, state.system_appearance);

    dispatch(&mut state, Message::SystemAppearanceChanged(dark_answer()));
    assert_eq!(
        state.theme.tokens,
        knotra_ui::KnotraTheme::light().tokens,
        "sanity: still Light while the in-memory choice is Light, before Read \
         again reads the file"
    );

    dispatch(
        &mut state,
        Message::StartupBanner(StartupBannerMessage::ReadAgainRequested),
    );

    assert_eq!(
        state.config.theme,
        knotra_ui::ThemeChoice::System,
        "sanity: the file's own theme = \"system\" was read"
    );
    assert_eq!(
        state.system_appearance,
        dark_answer(),
        "Read again must not reset the system's last answer to \"no preference\""
    );
    assert_eq!(
        state.theme.tokens,
        knotra_ui::KnotraTheme::dark().tokens,
        "the rebuilt theme must use the kept answer, not a fresh default"
    );
}
