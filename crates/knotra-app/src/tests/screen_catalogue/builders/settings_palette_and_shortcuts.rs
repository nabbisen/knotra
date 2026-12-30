//! RFC-084 §3's Settings, Palette and Shortcuts rows.

use crate::state::{AppState, Screen, SettingsSelect};
use crate::tests::screen_catalogue::entry::Entry;

fn settings_top() -> AppState {
    let mut state = crate::tests::make_state();
    state.screen = Screen::Settings;
    state
}

fn settings_scrolled_to_end() -> AppState {
    settings_top()
}

fn settings_advanced_open() -> AppState {
    let mut state = settings_top();
    state.settings_advanced_open = true;
    state
}

fn settings_theme_list_open() -> AppState {
    let mut state = settings_top();
    state.settings_select_open = Some(SettingsSelect::Theme);
    state
}

fn palette_highlighted() -> AppState {
    let mut state = crate::tests::make_state();
    crate::tests::install_dashboard_projects(&mut state);
    state.palette.open = true;
    state.palette.query = "settings".to_owned();
    crate::state::palette::update_results(&mut state);
    state.palette.highlighted = Some(0);
    state
}

/// RFC-089 Amendment A1 §4: a project, a workspace and an action
/// together, one of them unavailable — no picture showed D6's new icons
/// before this. Built by hand (`stage3_highlight_cursors.rs`'s own
/// precedent), not through `update_results`'s own query matching, so the
/// three kinds and the one disabled reason are exact rather than
/// incidental to whatever a query happens to match.
fn palette_mixed_kinds() -> AppState {
    use crate::state::{PaletteEntry, PaletteEntryKind};

    let mut state = crate::tests::make_state();
    crate::tests::install_dashboard_projects(&mut state);
    state.palette.open = true;
    let project_label = format!("{}: {}", state.t("palette.kind.project"), "Alpha");
    let workspace_label = format!("{}: {}", state.t("palette.kind.workspace"), "Main");
    let action_label = state.t("plain.save_release_point").to_owned();
    state.palette.results = vec![
        PaletteEntry {
            kind: PaletteEntryKind::Project,
            label: project_label,
            payload: "project-alpha".to_owned(),
            disabled_reason_key: None,
        },
        PaletteEntry {
            kind: PaletteEntryKind::Workspace,
            label: workspace_label,
            payload: "workspace-main".to_owned(),
            disabled_reason_key: Some("palette.disabled.already_open"),
        },
        PaletteEntry {
            kind: PaletteEntryKind::Action,
            label: action_label,
            payload: "action.tag_selected".to_owned(),
            disabled_reason_key: None,
        },
    ];
    state.palette.highlighted = Some(0);
    state
}

fn palette_no_result() -> AppState {
    let mut state = crate::tests::make_state();
    state.palette.open = true;
    state.palette.query = "zzz-matches-nothing".to_owned();
    crate::state::palette::update_results(&mut state);
    state
}

fn shortcuts_sheet() -> AppState {
    let mut state = crate::tests::make_state();
    state.keyboard.cheat_sheet_open = true;
    state
}

pub(in crate::tests::screen_catalogue) fn entries() -> Vec<Entry> {
    vec![
        Entry::new("settings-top", settings_top),
        Entry::scrolled("settings-scrolled-to-end", settings_scrolled_to_end),
        Entry::scrolled("settings-advanced-open", settings_advanced_open),
        Entry::new("settings-theme-list-open", settings_theme_list_open),
        Entry::new("palette-highlighted", palette_highlighted),
        Entry::new("palette-mixed-kinds", palette_mixed_kinds),
        Entry::new("palette-no-result", palette_no_result),
        Entry::new("shortcuts-sheet", shortcuts_sheet),
    ]
}
