//! RFC-087 stage 2 "the first screen asks for the theme" §4 — the
//! welcome screen's own Theme list: `view::settings::theme_list_row`,
//! the exact same function Settings calls, so these tests exercise one
//! real function's real behaviour through a second real id
//! (`ids::empty::theme()`), not a hand-rolled copy of Settings' own
//! coverage.

use super::{Rig, SIZE, drive, focused_id, key};
use crate::config::AppConfig;
use crate::message::{Message, SettingsMessage, ShortcutMessage};
use crate::state::{AppState, LoadPhase, Screen, SettingsSelect};
use crate::view::ids;
use iced::keyboard::key::Named;
use knotra_ui::ThemeChoice;
use knotra_vcs::Workspace;

fn tmp_paths() -> (crate::config::AppPaths, tempfile::TempDir) {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = crate::config::AppPaths {
        config_file: tmp.path().join("config.toml"),
        workspaces_dir: tmp.path().join("workspaces"),
        history_dir: tmp.path().join("history"),
    };
    (paths, tmp)
}

/// A workspace that exists, with zero projects — `empty_workspace`'s own
/// reachable cause, the same shape `squeeze_guard::fixtures`' own
/// `dashboard_empty_workspace_scene` builds (private there, so rebuilt
/// here rather than reused across a module boundary it was never made
/// to cross).
fn empty_workspace_state_with_paths() -> (AppState, tempfile::TempDir) {
    let (paths, tmp) = tmp_paths();
    let mut state = AppState::new_with_paths(AppConfig::default(), paths);
    let workspace = Workspace::new("Main");
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = LoadPhase::Ready;
    (state, tmp)
}

fn tab_to(rig: &mut Rig, state: &mut AppState, target: &iced::widget::Id) -> bool {
    for _ in 0..30 {
        drive(rig, state, Message::Shortcut(ShortcutMessage::FocusNext));
        if focused_id(rig, state) == Some(target.clone()) {
            return true;
        }
    }
    false
}

fn last_message(rig: &Rig) -> Message {
    rig.messages()
        .last()
        .cloned()
        .expect("the key press must have published a message")
}

/// `stage4_settings_tab_and_selects.rs`'s own `keys` helper, copied
/// rather than shared across a module boundary neither file was built
/// to cross: several presses must land in one real `UserInterface`
/// before its own redraw, or `knotra_ui::widget::keyed`'s focus-by-id
/// reconciliation pulls focus back to the select's own trigger between
/// every single press, landing on the open list's first item every
/// time regardless of how many presses were sent.
fn keys(rig: &mut Rig, state: &AppState, presses: &[Named]) {
    let mut ui = super::rebuild(rig, state);
    for &named in presses {
        let events = [iced_test::simulator::press_key(named, None)];
        let _ = ui.update(
            &events,
            rig.cursor,
            &mut rig.renderer,
            &mut super::clipboard::Null,
            &mut rig.messages,
        );
    }
    super::redraw(rig, &mut ui);
    rig.cache = ui.into_cache();
}

/// RFC-087 stage 2 §1: "Add project folder" stays the only filled
/// button and first in Tab order; the theme list is next.
#[test]
fn welcome_screen_tab_order_reaches_add_project_then_theme() {
    let (mut state, _tmp) = empty_workspace_state_with_paths();
    let mut rig = Rig::new(SIZE);

    // The shell's own nav tabs come first in page-wide Tab order (RFC-075
    // stage 2 §3) — "Add project folder" is only first *within the
    // welcome screen's own block* (§1's own words), not page-wide first.
    assert!(
        tab_to(&mut rig, &mut state, &ids::empty::add_first_project()),
        "\"Add project folder\" must still be reachable by Tab"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::empty::theme()),
        "the Tab stop right after \"Add project folder\" must be the welcome \
         screen's own Theme list"
    );
}

/// RFC-087 stage 2 §1/§4: choosing by keyboard applies at once, saves,
/// closes the list, and leaves focus on it — the same real behaviour
/// Settings' own `theme_select_open_arrow_down_enter_focus_survives_the_
/// theme_swap` proves for `ids::settings::theme()`, proven again here
/// through `ids::empty::theme()` since both are the same real function.
#[test]
fn choosing_a_theme_on_the_welcome_screen_applies_saves_closes_and_keeps_focus() {
    let (mut state, _tmp) = empty_workspace_state_with_paths();
    let mut rig = Rig::new(SIZE);
    assert_eq!(
        state.config.theme,
        ThemeChoice::System,
        "sanity: default theme (RFC-087 stage 2 D2)"
    );

    assert!(tab_to(&mut rig, &mut state, &ids::empty::theme()));

    key(&mut rig, &state, Named::ArrowDown);
    let opened = last_message(&rig);
    assert!(matches!(
        opened,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::Theme,
            true
        ))
    ));
    drive(&mut rig, &mut state, opened);
    assert_eq!(state.settings_select_open, Some(SettingsSelect::Theme));

    // System (index 0), Light (index 1), Dark (index 2) — three more
    // downs from the freshly opened list (which starts with nothing
    // highlighted) lands on Dark, the same count Settings' own
    // `theme_select_open_arrow_down_enter_focus_survives_the_theme_swap`
    // uses for the identical list.
    keys(
        &mut rig,
        &state,
        &[
            Named::ArrowDown,
            Named::ArrowDown,
            Named::ArrowDown,
            Named::Enter,
        ],
    );
    let chosen = last_message(&rig);
    assert!(
        matches!(
            chosen,
            Message::Settings(SettingsMessage::ThemeChanged(ThemeChoice::Dark))
        ),
        "expected ThemeChanged(Dark), got {chosen:?}"
    );
    drive(&mut rig, &mut state, chosen);

    assert_eq!(state.config.theme, ThemeChoice::Dark);
    assert_eq!(
        state.theme.tokens,
        knotra_ui::KnotraTheme::dark().tokens,
        "the drawn theme must switch too, not only the saved choice"
    );
    assert_eq!(state.settings_select_open, None);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::empty::theme()),
        "focus must stay on the select, by id, across the real rebuild the theme swap triggers"
    );

    let saved = std::fs::read_to_string(&state.paths.config_file).expect("config.toml written");
    assert!(
        saved.contains("theme = \"dark\""),
        "choosing a theme on the welcome screen must save it: {saved:?}"
    );
}

/// RFC-087 D3, re-proven for the welcome screen's own starting point: a
/// brand-new installation (no settings file at all, `ThemeChoice::
/// default()` now `System`) that then receives a system answer writes
/// nothing to disk — only an explicit choice does.
#[test]
fn starting_and_receiving_a_system_answer_writes_no_settings_file() {
    let (mut state, _tmp) = empty_workspace_state_with_paths();
    assert!(
        !state.paths.config_file.exists(),
        "sanity: no settings file exists yet"
    );

    let mut rig = Rig::new(SIZE);
    drive(
        &mut rig,
        &mut state,
        Message::SystemAppearanceChanged(
            snora::system::SystemAppearance::default().with_scheme(snora::design::Scheme::Dark),
        ),
    );

    assert!(
        !state.paths.config_file.exists(),
        "receiving a system answer must not create a settings file"
    );
}

/// RFC-087 stage 2 §1: "it is drawn whenever the welcome screen is...
/// nowhere else on the Dashboard" — a workspace with a real project
/// draws `view_body`'s own list instead of `empty_workspace`, so neither
/// the theme line nor its own id exists anywhere in the tree.
#[test]
fn a_project_in_the_workspace_hides_the_welcome_screens_theme_line() {
    use knotra_vcs::Project;

    let (mut state, _tmp) = empty_workspace_state_with_paths();
    let mut workspace = state.workspace.clone().expect("workspace set above");
    workspace.projects = vec![Project::new("Solo", "/tmp")];
    state.workspace = Some(workspace.clone());
    state.all_workspaces = vec![workspace];

    let mut probe = crate::tests::headless::simulator(crate::view::app_view(&state), SIZE);
    assert!(
        probe.find(ids::empty::theme()).is_err(),
        "the welcome screen's own Theme list must not be drawn once a project exists"
    );
}

/// RFC-087 stage 2 §1's own fix: `Message::Navigate` only closes
/// `settings_select_open` on a real screen change — pressing the
/// shell's still-visible, already-active "Dashboard" nav tab while the
/// welcome screen's own list is open must not silently close it.
#[test]
fn renavigating_the_already_active_dashboard_tab_leaves_the_open_list_open() {
    let (mut state, _tmp) = empty_workspace_state_with_paths();
    let mut rig = Rig::new(SIZE);
    assert_eq!(
        state.screen,
        Screen::Dashboard,
        "sanity: starts on Dashboard"
    );

    assert!(tab_to(&mut rig, &mut state, &ids::empty::theme()));
    key(&mut rig, &state, Named::ArrowDown);
    let opened = last_message(&rig);
    drive(&mut rig, &mut state, opened);
    assert_eq!(state.settings_select_open, Some(SettingsSelect::Theme));

    drive(&mut rig, &mut state, Message::Navigate(Screen::Dashboard));
    assert_eq!(
        state.settings_select_open,
        Some(SettingsSelect::Theme),
        "re-navigating to the already-active screen must not close the list"
    );

    // A genuine screen change still closes it — the fix narrows the
    // condition, it does not remove it.
    drive(&mut rig, &mut state, Message::Navigate(Screen::Settings));
    assert_eq!(
        state.settings_select_open, None,
        "actually leaving the screen that opened the list must still close it"
    );
}

/// Same mechanism Settings' own
/// `escape_with_a_settings_select_open_closes_only_the_select` proves
/// for `ids::settings::theme()` — Escape closes the welcome screen's
/// own open list alone, never navigates away or drops focus off it.
#[test]
fn escape_closes_the_welcome_screens_open_theme_list_alone() {
    let (mut state, _tmp) = empty_workspace_state_with_paths();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::empty::theme()));
    key(&mut rig, &state, Named::ArrowDown);
    let opened = last_message(&rig);
    drive(&mut rig, &mut state, opened);
    assert_eq!(state.settings_select_open, Some(SettingsSelect::Theme));

    key(&mut rig, &state, Named::Escape);
    let closed = last_message(&rig);
    assert!(
        matches!(
            closed,
            Message::Settings(SettingsMessage::SelectOpenChanged(
                SettingsSelect::Theme,
                false
            ))
        ),
        "Escape must publish only the select's own close, got {closed:?}"
    );
    drive(&mut rig, &mut state, closed);

    assert_eq!(
        state.settings_select_open, None,
        "Escape must close the select"
    );
    assert_eq!(
        state.screen,
        Screen::Dashboard,
        "Escape must not navigate away from the welcome screen"
    );
    assert_eq!(
        state.config.theme,
        ThemeChoice::System,
        "Escape must not have chosen anything"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::empty::theme()),
        "Escape must return focus to the select's own trigger, not leave the page"
    );
}
