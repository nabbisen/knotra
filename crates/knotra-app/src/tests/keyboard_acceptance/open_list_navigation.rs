//! RFC-075 handoff "an open list can be used" §3 — every real list in the
//! app, driven by real single key presses (never the removed `keys()`
//! batching helper): ↓ reaches each item in turn, ↑ goes back, Home and End
//! go to the ends, Enter chooses the item that has focus and returns focus
//! to the button, Escape closes the list and changes nothing, and a click
//! on each item chooses it with a redraw between press and release.
//!
//! **One table drives every case** ([`list_cases`]) — [`run_case`] is the
//! one place any of the behaviour above is actually asserted, run once per
//! table entry inside [`every_list_responds_to_arrows_home_end_enter_escape_and_click`].
//! [`the_table_names_every_real_select_control_call_site`] is what makes the
//! table's own completeness provable by instrument rather than by eye: it
//! counts `select_control(` itself, in the two files that ever call it, and
//! fails if that count — not the handoff's own prose list — ever disagrees
//! with [`list_cases`]'s own length (by call site, not by named list: Theme
//! is one call site, `view::settings::theme_list_row`, used from two
//! places, so it is one of the 9 counted call sites and two of this
//! table's 10 rows).

use super::{Rig, SIZE, click_at, click_item, drive, find_text_bounds, focused_id, key, scroll_at};
use crate::config::{AppConfig, AppPaths, DashboardGrouping, DashboardSort};
use crate::message::{DashboardMessage, Message, SettingsMessage};
use crate::state::{AppState, ArrangeSelect, LoadPhase, Screen, SettingsSelect};
use crate::view::ids;
use iced::keyboard::key::Named;
use iced::widget::Id;
use iced_test::core::{Point, Rectangle};
use knotra_ui::ThemeChoice;
use knotra_ui::i18n::Locale;
use knotra_vcs::{Project, Workspace};

fn tmp_paths() -> (AppPaths, tempfile::TempDir) {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths {
        config_file: tmp.path().join("config.toml"),
        workspaces_dir: tmp.path().join("workspaces"),
        history_dir: tmp.path().join("history"),
    };
    (paths, tmp)
}

fn settings_screen_state() -> (AppState, tempfile::TempDir) {
    let (paths, tmp) = tmp_paths();
    let mut state = AppState::new_with_paths(AppConfig::default(), paths);
    state.screen = Screen::Settings;
    let ws = Workspace::new("Main");
    state.workspace = Some(ws.clone());
    state.all_workspaces = vec![ws];
    (state, tmp)
}

fn settings_screen_state_advanced_open() -> (AppState, tempfile::TempDir) {
    let (mut state, tmp) = settings_screen_state();
    state.settings_advanced_open = true;
    (state, tmp)
}

fn settings_screen_state_advanced_open_fs_watch_on() -> (AppState, tempfile::TempDir) {
    let (mut state, tmp) = settings_screen_state_advanced_open();
    state.config.fs_watch_enabled = true;
    (state, tmp)
}

/// Log size's own fixture: `operation_logs` already at the largest step
/// (1000), so every choice in [`LOG_SIZE_STEPS`][crate::config::LOG_SIZE_STEPS]
/// is a lowering, never a raise — raising re-reads the rest from disk as a
/// `Task::perform` (`app/misc.rs`'s own `SettingsMessage::
/// MaxLogEntriesChanged` arm), which needs a real Tokio reactor that
/// `drive`'s plain `futures::executor::block_on` does not provide; nothing
/// about *that* is what this list's own keyboard/click behaviour is
/// testing.
fn settings_screen_state_log_history_full() -> (AppState, tempfile::TempDir) {
    let (mut state, tmp) = settings_screen_state_advanced_open();
    state.operation_logs = (0..1000)
        .map(|_| {
            crate::tests::make_operation_log(
                knotra_vcs::model::operation::OperationKind::Fetch,
                Vec::new(),
            )
        })
        .collect();
    (state, tmp)
}

fn welcome_screen_state() -> (AppState, tempfile::TempDir) {
    let (paths, tmp) = tmp_paths();
    let mut state = AppState::new_with_paths(AppConfig::default(), paths);
    let workspace = Workspace::new("Main");
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = LoadPhase::Ready;
    (state, tmp)
}

fn dashboard_state_with_a_project() -> (AppState, tempfile::TempDir) {
    let (paths, tmp) = tmp_paths();
    let mut state = AppState::new_with_paths(AppConfig::default(), paths);
    let mut ws = Workspace::new("Main");
    ws.projects = vec![Project::new("Solo", "/tmp")];
    state.workspace = Some(ws.clone());
    state.all_workspaces = vec![ws];
    state.load_phase = LoadPhase::Ready;
    state.dashboard_arrange_open = true;
    (state, tmp)
}

fn tab_to(rig: &mut Rig, state: &mut AppState, target: &Id) -> bool {
    for _ in 0..60 {
        drive(
            rig,
            state,
            Message::Shortcut(crate::message::ShortcutMessage::FocusNext),
        );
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

/// One real list: everything [`run_case`] needs to open it, navigate it,
/// choose from it, and check the result — never the list's own values
/// directly (`Message` derives no `PartialEq`), always a small named
/// function per list that reads or matches the one real type involved.
struct ListCase {
    name: &'static str,
    trigger_id: fn() -> Id,
    /// Builds a fresh `AppState` with the trigger already reachable by Tab
    /// and nothing of this list's own open yet.
    build: fn() -> (AppState, tempfile::TempDir),
    /// Every item's own rendered label, in on-screen order — index `i` is
    /// what ↓ pressed `i + 1` times from a freshly opened list lands on.
    items: &'static [&'static str],
    is_open_message: fn(&Message) -> bool,
    is_closed_message: fn(&Message) -> bool,
    is_choice_message: fn(&Message, usize) -> bool,
    /// The label of whatever this list's own real value is right now —
    /// the same string one of `items` already is, read back off `state`
    /// rather than copied by hand, so "did choosing item i really apply"
    /// and "did Escape really change nothing" both reduce to one string
    /// comparison.
    current_label: fn(&AppState) -> String,
}

// `Message` derives no `PartialEq` (nothing in this crate has ever needed
// to compare two whole `Message` values), so every predicate below matches
// the one real variant and payload type each list actually uses, rather
// than comparing against a constructed `Message`.

fn is_locale_open_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::Locale,
            true
        ))
    )
}
fn is_locale_closed_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::Locale,
            false
        ))
    )
}
fn is_locale_choice(msg: &Message, i: usize) -> bool {
    let want = [Locale::En, Locale::Ja][i];
    matches!(msg, Message::Settings(SettingsMessage::LocaleChanged(v)) if *v == want)
}
fn locale_label(state: &AppState) -> String {
    match state.config.locale {
        Locale::En => "English",
        Locale::Ja => "日本語",
    }
    .to_owned()
}

const THEME_VALUES: [ThemeChoice; 5] = [
    ThemeChoice::System,
    ThemeChoice::Light,
    ThemeChoice::Dark,
    ThemeChoice::HighContrastLight,
    ThemeChoice::HighContrastDark,
];
const THEME_ITEMS: [&str; 5] = [
    "Same as system",
    "Light",
    "Dark",
    "High contrast light",
    "High contrast dark",
];

fn is_theme_open_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::Theme,
            true
        ))
    )
}
fn is_theme_closed_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::Theme,
            false
        ))
    )
}
fn is_theme_choice(msg: &Message, i: usize) -> bool {
    let want = THEME_VALUES[i];
    matches!(msg, Message::Settings(SettingsMessage::ThemeChanged(v)) if *v == want)
}
fn theme_label(state: &AppState) -> String {
    let i = THEME_VALUES
        .iter()
        .position(|v| *v == state.config.theme)
        .expect("state.config.theme is always one of THEME_VALUES");
    THEME_ITEMS[i].to_owned()
}

fn is_zoom_open_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::Zoom,
            true
        ))
    )
}
fn is_zoom_closed_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::Zoom,
            false
        ))
    )
}
fn is_zoom_choice(msg: &Message, i: usize) -> bool {
    let want = crate::config::ZOOM_STEPS[i];
    matches!(msg, Message::Settings(SettingsMessage::ZoomChanged(v)) if *v == want)
}
fn zoom_label(state: &AppState) -> String {
    format!("{} %", state.config.zoom_percent)
}

fn is_refresh_auto_open_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::RefreshAuto,
            true
        ))
    )
}
fn is_refresh_auto_closed_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::RefreshAuto,
            false
        ))
    )
}
fn is_refresh_auto_choice(msg: &Message, i: usize) -> bool {
    let want = crate::config::REFRESH_AUTO_STEPS[i];
    matches!(msg, Message::Settings(SettingsMessage::RefreshAutoChanged(v)) if *v == want)
}
fn refresh_auto_label(state: &AppState) -> String {
    match state.config.refresh_interval_secs {
        0 => "Off",
        30 => "Every 30 seconds",
        60 => "Every minute",
        300 => "Every 5 minutes",
        900 => "Every 15 minutes",
        _ => unreachable!("refresh_interval_secs is always one of REFRESH_AUTO_STEPS"),
    }
    .to_owned()
}

fn is_max_concurrent_open_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::MaxConcurrent,
            true
        ))
    )
}
fn is_max_concurrent_closed_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::MaxConcurrent,
            false
        ))
    )
}
fn is_max_concurrent_choice(msg: &Message, i: usize) -> bool {
    let want = crate::config::SIMULTANEOUS_READS_STEPS[i];
    matches!(msg, Message::Settings(SettingsMessage::MaxConcurrentChanged(v)) if *v == want)
}
fn max_concurrent_label(state: &AppState) -> String {
    state.config.max_concurrent_reads.to_string()
}

fn is_max_logs_open_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::MaxLogs,
            true
        ))
    )
}
fn is_max_logs_closed_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::MaxLogs,
            false
        ))
    )
}
fn is_max_logs_choice(msg: &Message, i: usize) -> bool {
    let want = crate::config::LOG_SIZE_STEPS[i];
    matches!(msg, Message::Settings(SettingsMessage::MaxLogEntriesChanged(v)) if *v == want)
}
fn max_logs_label(state: &AppState) -> String {
    state.config.max_log_entries.to_string()
}

fn is_fs_debounce_open_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::FsDebounce,
            true
        ))
    )
}
fn is_fs_debounce_closed_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Settings(SettingsMessage::SelectOpenChanged(
            SettingsSelect::FsDebounce,
            false
        ))
    )
}
fn is_fs_debounce_choice(msg: &Message, i: usize) -> bool {
    let want = crate::config::FS_DEBOUNCE_STEPS[i];
    matches!(msg, Message::Settings(SettingsMessage::FsDebounceSecs(v)) if *v == want)
}
fn fs_debounce_label(state: &AppState) -> String {
    format!("{} seconds", state.config.fs_debounce_secs)
}

fn is_group_open_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Dashboard(DashboardMessage::ArrangeSelectOpenChanged(
            ArrangeSelect::Group,
            true
        ))
    )
}
fn is_group_closed_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Dashboard(DashboardMessage::ArrangeSelectOpenChanged(
            ArrangeSelect::Group,
            false
        ))
    )
}
const GROUP_VALUES: [DashboardGrouping; 3] = [
    DashboardGrouping::Attention,
    DashboardGrouping::ProjectGroup,
    DashboardGrouping::None,
];
const GROUP_ITEMS: [&str; 3] = ["Needs help", "Project group", "None"];
fn is_group_choice(msg: &Message, i: usize) -> bool {
    let want = GROUP_VALUES[i];
    matches!(msg, Message::Dashboard(DashboardMessage::GroupingChanged(v)) if *v == want)
}
fn group_label(state: &AppState) -> String {
    let i = GROUP_VALUES
        .iter()
        .position(|v| *v == state.config.dashboard_grouping)
        .expect("state.config.dashboard_grouping is always one of GROUP_VALUES");
    GROUP_ITEMS[i].to_owned()
}

fn is_sort_open_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Dashboard(DashboardMessage::ArrangeSelectOpenChanged(
            ArrangeSelect::Sort,
            true
        ))
    )
}
fn is_sort_closed_msg(msg: &Message) -> bool {
    matches!(
        msg,
        Message::Dashboard(DashboardMessage::ArrangeSelectOpenChanged(
            ArrangeSelect::Sort,
            false
        ))
    )
}
const SORT_VALUES: [DashboardSort; 2] = [DashboardSort::Recommended, DashboardSort::NameAscending];
const SORT_ITEMS: [&str; 2] = ["Needs help first", "Name A-Z"];
fn is_sort_choice(msg: &Message, i: usize) -> bool {
    let want = SORT_VALUES[i];
    matches!(msg, Message::Dashboard(DashboardMessage::SortChanged(v)) if *v == want)
}
fn sort_label(state: &AppState) -> String {
    let i = SORT_VALUES
        .iter()
        .position(|v| *v == state.config.dashboard_sort)
        .expect("state.config.dashboard_sort is always one of SORT_VALUES");
    SORT_ITEMS[i].to_owned()
}

/// Every real list in the app (RFC-075 handoff §3's own named table) — 10
/// rows over 9 `select_control(` call sites: Theme is one call site
/// (`view::settings::theme_list_row`) used from two places, so it is two
/// rows here, one per trigger id. See
/// [`the_table_names_every_real_select_control_call_site`] for the
/// instrument that keeps this honest.
fn list_cases() -> Vec<ListCase> {
    vec![
        ListCase {
            name: "Language",
            trigger_id: ids::settings::locale,
            build: settings_screen_state,
            items: &["English", "日本語"],
            is_open_message: is_locale_open_msg,
            is_closed_message: is_locale_closed_msg,
            is_choice_message: is_locale_choice,
            current_label: locale_label,
        },
        ListCase {
            name: "Theme (Settings)",
            trigger_id: ids::settings::theme,
            build: settings_screen_state,
            items: &THEME_ITEMS,
            is_open_message: is_theme_open_msg,
            is_closed_message: is_theme_closed_msg,
            is_choice_message: is_theme_choice,
            current_label: theme_label,
        },
        ListCase {
            name: "Zoom",
            trigger_id: ids::settings::zoom,
            build: settings_screen_state,
            items: &["100 %", "115 %", "130 %", "150 %"],
            is_open_message: is_zoom_open_msg,
            is_closed_message: is_zoom_closed_msg,
            is_choice_message: is_zoom_choice,
            current_label: zoom_label,
        },
        ListCase {
            name: "Refresh automatically",
            trigger_id: ids::settings::refresh_auto,
            build: settings_screen_state,
            items: &[
                "Off",
                "Every 30 seconds",
                "Every minute",
                "Every 5 minutes",
                "Every 15 minutes",
            ],
            is_open_message: is_refresh_auto_open_msg,
            is_closed_message: is_refresh_auto_closed_msg,
            is_choice_message: is_refresh_auto_choice,
            current_label: refresh_auto_label,
        },
        ListCase {
            name: "Simultaneous reads",
            trigger_id: ids::settings::max_concurrent,
            build: settings_screen_state_advanced_open,
            items: &["2", "4", "8", "16"],
            is_open_message: is_max_concurrent_open_msg,
            is_closed_message: is_max_concurrent_closed_msg,
            is_choice_message: is_max_concurrent_choice,
            current_label: max_concurrent_label,
        },
        ListCase {
            name: "Log size",
            trigger_id: ids::settings::max_logs,
            build: settings_screen_state_log_history_full,
            items: &["100", "200", "500", "1000"],
            is_open_message: is_max_logs_open_msg,
            is_closed_message: is_max_logs_closed_msg,
            is_choice_message: is_max_logs_choice,
            current_label: max_logs_label,
        },
        ListCase {
            name: "the watch delay",
            trigger_id: ids::settings::fs_debounce,
            build: settings_screen_state_advanced_open_fs_watch_on,
            items: &["1 seconds", "2 seconds", "5 seconds"],
            is_open_message: is_fs_debounce_open_msg,
            is_closed_message: is_fs_debounce_closed_msg,
            is_choice_message: is_fs_debounce_choice,
            current_label: fs_debounce_label,
        },
        ListCase {
            name: "Group",
            trigger_id: ids::toolbar::arrange_group,
            build: dashboard_state_with_a_project,
            items: &GROUP_ITEMS,
            is_open_message: is_group_open_msg,
            is_closed_message: is_group_closed_msg,
            is_choice_message: is_group_choice,
            current_label: group_label,
        },
        ListCase {
            name: "Sort",
            trigger_id: ids::toolbar::arrange_sort,
            build: dashboard_state_with_a_project,
            items: &SORT_ITEMS,
            is_open_message: is_sort_open_msg,
            is_closed_message: is_sort_closed_msg,
            is_choice_message: is_sort_choice,
            current_label: sort_label,
        },
        ListCase {
            name: "Theme (welcome screen)",
            trigger_id: ids::empty::theme,
            build: welcome_screen_state,
            items: &THEME_ITEMS,
            is_open_message: is_theme_open_msg,
            is_closed_message: is_theme_closed_msg,
            is_choice_message: is_theme_choice,
            current_label: theme_label,
        },
    ]
}

/// Opens `case`'s own list from a closed, Tab-reached trigger — ↓ on a
/// closed, focused select opens it (RFC-075 §2) — and checks the real
/// `SelectOpenChanged` message this list publishes for that.
fn open_list(rig: &mut Rig, state: &mut AppState, case: &ListCase) {
    assert!(
        tab_to(rig, state, &(case.trigger_id)()),
        "{}: Tab must reach the trigger",
        case.name
    );
    key(rig, state, Named::ArrowDown);
    let opened = last_message(rig);
    assert!(
        (case.is_open_message)(&opened),
        "{}: expected the list's own open-change, got {opened:?}",
        case.name
    );
    drive(rig, state, opened);
}

/// Presses `named` `times` times, each a real, separate key press with its
/// own redraw (never the removed `keys()` batching helper) — RFC-075 §3's
/// own "one key, one redraw."
fn press_n(rig: &mut Rig, state: &AppState, named: Named, times: usize) {
    for _ in 0..times {
        key(rig, state, named);
    }
}

/// Runs every check RFC-075 handoff §3 lists, for one list.
fn run_case(case: &ListCase) {
    let n = case.items.len();

    // ↓ reaches each item in turn: for every item i, ↓ pressed i+1 times
    // from freshly opened lands on it, Enter chooses it, and focus
    // returns to the trigger.
    for i in 0..n {
        let (mut state, _tmp) = (case.build)();
        let mut rig = Rig::new(SIZE);
        open_list(&mut rig, &mut state, case);

        press_n(&mut rig, &state, Named::ArrowDown, i + 1);
        key(&mut rig, &state, Named::Enter);
        let chosen = last_message(&rig);
        assert!(
            (case.is_choice_message)(&chosen, i),
            "{}: ↓×{} then Enter must choose {:?}, got {chosen:?}",
            case.name,
            i + 1,
            case.items[i]
        );
        drive(&mut rig, &mut state, chosen);

        assert_eq!(
            (case.current_label)(&state),
            case.items[i],
            "{}: choosing {:?} must really apply it",
            case.name,
            case.items[i]
        );
        assert_eq!(
            focused_id(&mut rig, &state),
            Some((case.trigger_id)()),
            "{}: focus must return to the trigger after choosing {:?}",
            case.name,
            case.items[i]
        );
    }

    // ↑ goes back: ↑ pressed i+1 times from freshly opened lands on the
    // item i-from-the-end (wrapping past the first onto the last).
    for i in 0..n {
        let (mut state, _tmp) = (case.build)();
        let mut rig = Rig::new(SIZE);
        open_list(&mut rig, &mut state, case);

        press_n(&mut rig, &state, Named::ArrowUp, i + 1);
        key(&mut rig, &state, Named::Enter);
        let chosen = last_message(&rig);
        let want = n - 1 - i;
        assert!(
            (case.is_choice_message)(&chosen, want),
            "{}: ↑×{} then Enter must choose {:?}, got {chosen:?}",
            case.name,
            i + 1,
            case.items[want]
        );
        drive(&mut rig, &mut state, chosen);
        assert_eq!((case.current_label)(&state), case.items[want]);
    }

    // Home and End go to the ends — checked both from a freshly opened
    // list and after moving partway in, so the end really is reached
    // regardless of where focus already was.
    for named in [Named::Home, Named::End] {
        let want = if named == Named::Home { 0 } else { n - 1 };

        let (mut state, _tmp) = (case.build)();
        let mut rig = Rig::new(SIZE);
        open_list(&mut rig, &mut state, case);
        key(&mut rig, &state, named);
        key(&mut rig, &state, Named::Enter);
        let chosen = last_message(&rig);
        assert!(
            (case.is_choice_message)(&chosen, want),
            "{}: {named:?} from a freshly opened list must choose {:?}, got {chosen:?}",
            case.name,
            case.items[want]
        );

        if n > 1 {
            let (mut state, _tmp) = (case.build)();
            let mut rig = Rig::new(SIZE);
            open_list(&mut rig, &mut state, case);
            key(&mut rig, &state, Named::ArrowDown);
            key(&mut rig, &state, named);
            key(&mut rig, &state, Named::Enter);
            let chosen = last_message(&rig);
            assert!(
                (case.is_choice_message)(&chosen, want),
                "{}: {named:?} after moving in first must still choose {:?}, got {chosen:?}",
                case.name,
                case.items[want]
            );
        }
    }

    // Escape closes the list and changes nothing.
    {
        let (mut state, _tmp) = (case.build)();
        let mut rig = Rig::new(SIZE);
        let before = (case.current_label)(&state);
        open_list(&mut rig, &mut state, case);

        key(&mut rig, &state, Named::Escape);
        let closed = last_message(&rig);
        assert!(
            (case.is_closed_message)(&closed),
            "{}: Escape must publish only the list's own close, got {closed:?}",
            case.name
        );
        drive(&mut rig, &mut state, closed);

        assert_eq!(
            (case.current_label)(&state),
            before,
            "{}: Escape must not have chosen anything",
            case.name
        );
        assert_eq!(
            focused_id(&mut rig, &state),
            Some((case.trigger_id)()),
            "{}: Escape must return focus to the trigger",
            case.name
        );
    }

    // A click on each item chooses it, with a redraw between press and
    // release — `click_item` does the splitting.
    for (i, label) in case.items.iter().enumerate() {
        let (mut state, _tmp) = (case.build)();
        let mut rig = Rig::new(SIZE);
        open_list(&mut rig, &mut state, case);

        click_item(&mut rig, &state, label);
        let chosen = last_message(&rig);
        assert!(
            (case.is_choice_message)(&chosen, i),
            "{}: clicking {label:?} must choose it, got {chosen:?}",
            case.name
        );
        drive(&mut rig, &mut state, chosen);

        assert_eq!((case.current_label)(&state), *label);
        assert_eq!(
            focused_id(&mut rig, &state),
            Some((case.trigger_id)()),
            "{}: focus must return to the trigger after clicking {label:?}",
            case.name
        );
    }
}

#[test]
fn every_list_responds_to_arrows_home_end_enter_escape_and_click() {
    for case in list_cases() {
        run_case(&case);
    }
}

/// RFC-075 Amendment A2 §2: `snora`'s own open-list card is as wide as its
/// widest item, but each item's own clickable row is only as wide as its
/// own text plus the one fixed padding `skin.control` gives every row
/// alike — measured directly (`debug_print_item_bounds`, run once while
/// building this test, since deriving it from a prose description of
/// `snora_widgets::form::Select`'s own layout risked exactly the kind of
/// guess that produced two false failures on the Language list before
/// this margin was widened: that list's own two items measure only 6.4px
/// apart, well inside one row's own trailing padding, so a probe point
/// there was never on open ground at all). `GAP_MARGIN` sits above every
/// measured same-row false gap seen (the widest was 9.26px, "Refresh
/// automatically"'s own "Every 5 minutes") and below the smallest real
/// one (17.84px, "Group"'s own "Needs help") — skips a case with no real
/// gap at all, confirmed per-case by this margin rather than assumed from
/// the handoff's own named three. `GAP_FRACS` stays close to the far
/// edge, since the margin itself already proves it real, while the near
/// end of a gap this test did not itself measure is exactly where the
/// Language list's own two false failures sat.
///
/// Before the fix (checked directly: temporarily restoring
/// `select_control`'s own pre-wrap return and re-running every case
/// through `std::panic::catch_unwind`, so one case's own failure did not
/// stop the rest from being tried): this failed for "Theme (Settings)",
/// landing on Zoom's own trigger and opening it — the exact shape of
/// defect the handoff names. Group, Sort and "Refresh automatically" do
/// have a real measured gap by this same margin, yet passed even
/// unfixed: a leaked click still reaches whatever real control sits
/// under it, and in this test's own minimal fixtures nothing happens to
/// sit there — the technical leak the fix closes is real regardless (it
/// is the overlay's own `mouse_interaction`, read once for the whole
/// card, not a per-list difference), but this particular harness can
/// only *observe* it as a wrong message where something is underneath
/// to produce one. The live check in the report (§4) is what confirms
/// Group and Sort too, against the real app rather than this fixture.
const GAP_MARGIN: f32 = 16.0;
const GAP_FRACS: [f32; 2] = [0.85, 0.98];

fn run_gap_click_case(case: &ListCase) {
    let (mut state, _tmp) = (case.build)();
    let mut rig = Rig::new(SIZE);
    open_list(&mut rig, &mut state, case);

    let bounds: Vec<Rectangle> = case
        .items
        .iter()
        .map(|label| find_text_bounds(&mut rig, &state, label))
        .collect();
    let card_right = bounds
        .iter()
        .map(|b| b.x + b.width)
        .fold(f32::MIN, f32::max);

    for b in &bounds {
        let item_right = b.x + b.width;
        if item_right + GAP_MARGIN >= card_right {
            continue; // no gap wider than ordinary row padding here
        }
        for frac in GAP_FRACS {
            let x = item_right + frac * (card_right - item_right);
            let point = Point::new(x, b.center().y);

            let before = rig.messages().len();
            click_at(&mut rig, &state, point);
            assert_eq!(
                rig.messages().len(),
                before,
                "{}: a click at {point:?} — on the open card, past {:?}'s own \
                 text, but left of the card's own right edge at {card_right} — \
                 must change nothing, got {:?}",
                case.name,
                item_right,
                rig.messages().last(),
            );
        }
    }
}

#[test]
fn a_click_on_the_open_cards_own_empty_area_changes_nothing() {
    for case in list_cases() {
        run_gap_click_case(&case);
    }
}

/// RFC-075 Amendment A2 §3: the same gap that must not take a click must
/// also not take a wheel scroll — `NoLeakOverlay::mouse_interaction`
/// (`knotra-ui`'s own `select.rs`) is read once per `update()` call and
/// then used for every event in that batch (confirmed directly in
/// `iced_runtime::user_interface::UserInterface::update`), so the same
/// `Idle` answer that stops a click also keeps the page's own cursor
/// `Unavailable` for a wheel event — this test exists to prove that
/// holds for a real `WheelScrolled` event too, not just to repeat the
/// click test under another name.
#[test]
fn a_wheel_scroll_over_the_open_cards_own_empty_area_does_not_reach_the_page() {
    for case in list_cases() {
        let (mut state, _tmp) = (case.build)();
        let mut rig = Rig::new(SIZE);
        open_list(&mut rig, &mut state, &case);

        let bounds: Vec<Rectangle> = case
            .items
            .iter()
            .map(|label| find_text_bounds(&mut rig, &state, label))
            .collect();
        let card_right = bounds
            .iter()
            .map(|b| b.x + b.width)
            .fold(f32::MIN, f32::max);
        let Some(b) = bounds.iter().find(|b| b.x + b.width + 4.0 < card_right) else {
            continue; // no gap in this list — nothing to probe
        };
        let point = Point::new(card_right - 2.0, b.center().y);

        let before = rig.messages().len();
        scroll_at(&mut rig, &state, point);
        assert_eq!(
            rig.messages().len(),
            before,
            "{}: a wheel scroll over the open card's own empty area must not \
             reach the page",
            case.name
        );
    }
}

/// RFC-075 Amendment A2 §3: a click outside the open card entirely is
/// unaffected by the fix. Checked directly (not assumed): a click on the
/// window's own top-left corner, far outside every real list's own card,
/// publishes no message at all either way — confirmed by temporarily
/// reverting `select_control`'s own wrap and re-running this exact case,
/// which published the identical, empty set of new messages. So this
/// test's own job is only to keep that true, not to assert some specific
/// "closes it" message this codebase never actually publishes for an
/// outside click (that was this test's own first, wrong assumption,
/// caught by [`run_gap_click_case`]'s sibling check below failing on a
/// real control it had not meant to probe).
#[test]
fn a_click_outside_the_open_card_still_publishes_nothing_new() {
    for case in list_cases() {
        let (mut state, _tmp) = (case.build)();
        let mut rig = Rig::new(SIZE);
        open_list(&mut rig, &mut state, &case);

        let before = rig.messages().len();
        // The window's own top-left corner: every list's own card sits
        // well clear of it (confirmed directly: every item's own `x` is
        // at least 99.664, every `y` at least 233.2) — (1098, 898), the
        // far corner tried first, landed on a real control for at least
        // one case instead of on open page background.
        click_at(&mut rig, &state, Point::new(1.0, 1.0));
        assert_eq!(
            rig.messages().len(),
            before,
            "{}: a click outside the open card must publish nothing new",
            case.name
        );
    }
}

/// RFC-075 §3: "A test fails if a list exists that is not in it" — a
/// supplied list is not an enumeration, so this counts `select_control(`
/// itself, in the two files that ever call it, rather than trusting that
/// [`list_cases`] was kept in step with the view code by eye. 9 call
/// sites, 10 rows: Theme's own single call site
/// (`view::settings::theme_list_row`) is used from two places (Settings
/// and the welcome screen), the only list in this table that is not a
/// 1:1 call-site-to-row mapping.
#[test]
fn the_table_names_every_real_select_control_call_site() {
    let settings_rs = include_str!("../../view/settings.rs");
    let toolbar_rs = include_str!("../../view/dashboard/toolbar.rs");
    let call_sites = settings_rs.matches("select_control(").count()
        + toolbar_rs.matches("select_control(").count();
    assert_eq!(
        call_sites, 9,
        "a `select_control(` call site was added or removed in view/settings.rs or \
         view/dashboard/toolbar.rs — update list_cases() (and this count) to match, \
         never the other way around"
    );
    assert_eq!(
        list_cases().len(),
        10,
        "9 call sites, 10 rows: Theme's one call site is used from two places \
         (Settings and the welcome screen) — if this ever needs to change, it must be \
         because a list was genuinely added or removed, confirmed against the count \
         above first"
    );
}
