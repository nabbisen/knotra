use super::{Rig, SIZE, drive, focused_id, key};
use crate::config::AppConfig;
use crate::message::{
    DashboardMessage, FilterMessage, Message, SelectionMessage, ShortcutMessage, StatusFilter,
};
use crate::state::{AppState, ArrangeSelect, Screen};
use crate::view::ids;
use iced::keyboard::key::Named;
use iced::widget::Id;
use knotra_vcs::model::status::{RepositoryIdentity, VcsKind, WorkingTreeStatus};
use knotra_vcs::{Project, ProjectId, ProjectStatus, Workspace, WorkspaceStatus};

fn tab(rig: &mut Rig, state: &mut AppState) {
    drive(rig, state, Message::Shortcut(ShortcutMessage::FocusNext));
}

fn make_project_status(id: ProjectId) -> ProjectStatus {
    ProjectStatus {
        project_id: id,
        identity: RepositoryIdentity {
            path: "/tmp".into(),
            vcs_kind: VcsKind::Git,
        },
        context: None,
        remote: Default::default(),
        working_tree: WorkingTreeStatus::default(),
        conflict: Default::default(),
        refreshed_at: jiff::Timestamp::now(),
        read_error: None,
    }
}

/// One workspace, one project only, in the NeedsHelp tier (its own
/// folder marked missing — RFC-073 A8 handoff D21 moved "no status
/// registered at all" to its own calm `Loading` tier, which carries
/// no row action, so a genuine `NeedsHelp` cause is needed here
/// instead) — small enough that every id in the page's full Tab
/// sequence can be named and checked, which is this table row's own
/// requirement ("the full sequence by id").
fn one_project_state() -> (AppState, ProjectId) {
    let mut state = AppState::new(AppConfig::default());
    let project = Project::new("Alpha", "/tmp");
    let project_id = project.id.clone();
    state.missing_projects.insert(project_id.clone());
    state.workspace = Some(Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    (state, project_id)
}

#[test]
fn tab_sequence_follows_reading_order_and_wraps_both_ways() {
    let (mut state, alpha_id) = one_project_state();
    let mut rig = Rig::new(SIZE);

    // Reading order: the shell (one workspace, so no switcher), the
    // toolbar (five chips, Arrange, the search field, Select — Clear
    // filters is not drawn, no filter is active), then the one
    // NeedsHelp row (no section toggle — NeedsHelp never has one —
    // name then action).
    let expected: Vec<Id> = vec![
        // RFC-075 Amendment A2: the current tab is never disabled any more
        // (focus must be able to stay on it after it switches the
        // screen), so `nav_dashboard` is a Tab stop like every other
        // control here, first in reading order — even though it is
        // `AppState::new`'s own default (active) screen.
        ids::shell::nav_dashboard(),
        ids::shell::nav_history(),
        ids::shell::refresh(),
        ids::shell::palette(),
        ids::shell::settings(),
        ids::toolbar::filter_needs_help(),
        ids::toolbar::filter_dirty(),
        ids::toolbar::filter_behind(),
        ids::toolbar::filter_ahead(),
        ids::toolbar::filter_all_set(),
        ids::toolbar::arrange(),
        ids::toolbar::search(),
        ids::toolbar::select_mode(),
        ids::row::name(&alpha_id),
        ids::row::action(&alpha_id),
    ];

    for want in &expected {
        tab(&mut rig, &mut state);
        assert_eq!(
            focused_id(&mut rig, &state),
            Some(want.clone()),
            "expected {want:?}"
        );
    }

    // Past the last control, Tab wraps to the first (RFC-075 Amendment A1) —
    // not "leaves the group for one press" (snora's own, un-wrapped
    // default).
    tab(&mut rig, &mut state);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(expected[0].clone()),
        "Tab past the last control must wrap to the first"
    );

    // Shift+Tab from the first wraps to the last.
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusPrevious),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(expected.last().unwrap().clone()),
        "Shift+Tab before the first control must wrap to the last"
    );
}

/// RFC-075 stage 0 inventory's two order differences — fixed by
/// construction once Tab follows the drawn tree. Checked directly:
/// the selection bar's Exit selection is reachable right after the
/// toolbar's own last control, before any of the four bulk actions
/// (it is drawn first).
#[test]
fn selection_bar_exit_comes_before_the_bulk_actions_as_drawn() {
    let (mut state, _alpha_id) = one_project_state();
    state.selection_mode = true;
    let mut rig = Rig::new(SIZE);

    // Shell (5, RFC-075 Amendment A2: neither nav tab disables) + chips (5) +
    // Arrange + search (RFC-033 Amendment A2 D4: Select is hidden while
    // selection mode is on) + the row's checkbox + name + action
    // = 15 presses reaches the row's own action; the 16th reaches
    // Exit selection.
    for _ in 0..16 {
        tab(&mut rig, &mut state);
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::selection_bar::exit())
    );
}

/// Disabled controls are skipped entirely (RFC-075 D4 b) — Select, with
/// nothing selectable (no visible projects), is never reached.
#[test]
fn disabled_select_mode_is_skipped() {
    let (mut state, _alpha_id) = one_project_state();
    state.filter.search_text = "does-not-match-anything".to_owned();
    let mut rig = Rig::new(SIZE);

    // Shell (5, RFC-075 Amendment A2: neither nav tab disables) + chips (5) +
    // Arrange + search = 12 presses reaches the search field; the
    // 13th (a filter is active) reaches Clear filters.
    for _ in 0..13 {
        tab(&mut rig, &mut state);
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::clear_filters())
    );

    tab(&mut rig, &mut state);
    assert_ne!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::select_mode()),
        "Select must be skipped while disabled"
    );
}

/// Enter presses the focused control once — exactly one message,
/// through the real event path (the widget's own capture, not
/// `ActivateFocused`).
#[test]
fn enter_presses_a_chip_once() {
    let (mut state, _alpha_id) = one_project_state();
    let mut rig = Rig::new(SIZE);

    // Shell (5, RFC-075 Amendment A2: neither nav tab disables); the 6th
    // reaches the first chip.
    for _ in 0..6 {
        tab(&mut rig, &mut state);
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::filter_needs_help())
    );
    key(&mut rig, &state, Named::Enter);
    assert!(matches!(
        rig.messages(),
        [Message::Filter(FilterMessage::StatusFilterToggled(
            StatusFilter::NeedsHelp
        ))]
    ));
}

/// A row's checkbox and an Arrange select both press once too — the
/// handoff's own table names these alongside a button and a chip.
#[test]
fn space_presses_a_row_checkbox_once() {
    let (mut state, alpha_id) = one_project_state();
    state.selection_mode = true;
    let mut rig = Rig::new(SIZE);

    // Shell (5, RFC-075 Amendment A2: neither nav tab disables) + chips (5) +
    // Arrange + search = 12 presses (RFC-033 Amendment A2 D4: Select is
    // hidden while selection mode is on, so it is not among them); the
    // 13th reaches the row's own checkbox.
    for _ in 0..13 {
        tab(&mut rig, &mut state);
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::checkbox(&alpha_id))
    );
    key(&mut rig, &state, Named::Space);
    assert!(matches!(
        rig.messages(),
        [Message::Selection(SelectionMessage::Toggled(id))] if *id == alpha_id
    ));
}

/// RFC-075 D6: `/` focuses the search field directly, with no Tab
/// needed first — `focus_search` switches `state.screen` and issues
/// `operation::focus(SEARCH)` in the same `Task`.
#[test]
fn bare_slash_focuses_the_search_field() {
    let mut state = AppState::new(AppConfig::default());
    state.workspace = Some(Workspace {
        projects: vec![Project::new("Alpha", "/tmp")],
        ..Workspace::new("Main")
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    state.screen = Screen::Settings;
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusSearchBare),
    );
    assert_eq!(state.screen, Screen::Dashboard);
    assert_eq!(focused_id(&mut rig, &state), Some(ids::toolbar::search()));
}

/// RFC-075 D6: ↓ ↑ j k move among project-name ids, wrapping; off-card
/// focus (the toolbar) lands on the first name either way.
#[test]
fn arrow_and_jk_move_among_project_names_and_wrap() {
    let mut state = AppState::new(AppConfig::default());
    let alpha = Project::new("Alpha", "/tmp");
    let beta = Project::new("Beta", "/tmp");
    let (alpha_id, beta_id) = (alpha.id.clone(), beta.id.clone());
    state.workspace = Some(Workspace {
        projects: vec![alpha, beta],
        ..Workspace::new("Main")
    });
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status(beta_id.clone())],
        last_refresh: None,
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    state.config.dashboard_all_set_collapsed = false;
    state.config.dashboard_in_progress_collapsed = false;
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowDown),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&alpha_id))
    );

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::CardFocusNext),
    ); // j
    assert_eq!(focused_id(&mut rig, &state), Some(ids::row::name(&beta_id)));

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowDown),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&alpha_id)),
        "↓ past the last project must wrap to the first"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowUp),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&beta_id)),
        "↑ before the first project must wrap to the last"
    );
}

/// RFC-075 §2: ↓ on a focused, closed select opens it, and does not
/// also move card focus between projects — the message published is
/// the select's own open-change, never a card move.
#[test]
fn arrow_down_on_a_closed_select_opens_it_not_card_focus() {
    let mut state = AppState::new(AppConfig::default());
    let alpha = Project::new("Alpha", "/tmp");
    state.workspace = Some(Workspace {
        projects: vec![alpha],
        ..Workspace::new("Main")
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    state.dashboard_arrange_open = true;
    let mut rig = Rig::new(SIZE);

    // Shell (5, RFC-075 Amendment A2: neither nav tab disables) + chips (5) +
    // Arrange + search + Select = 13 presses (the panel's own
    // Group/Sort selects are drawn *below* the Arrange/search/Select
    // row, not right after Arrange); the 14th reaches the open
    // panel's first select (Group).
    for _ in 0..14 {
        tab(&mut rig, &mut state);
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::arrange_group())
    );

    key(&mut rig, &state, Named::ArrowDown);
    assert!(matches!(
        rig.messages(),
        [Message::Dashboard(
            DashboardMessage::ArrangeSelectOpenChanged(ArrangeSelect::Group, true)
        )]
    ));
}

/// RFC-075 §3: the two Arrange selects' open state — at most one
/// open, choosing/closing the panel/leaving the dashboard close it.
#[test]
fn arrange_select_open_state_follows_its_own_rules() {
    let mut state = AppState::new(AppConfig::default());
    state.arrange_select_open = Some(ArrangeSelect::Group);
    state.dashboard_arrange_open = true;

    // Closing the panel closes the select too.
    let _ = crate::app::update(
        &mut state,
        Message::Dashboard(DashboardMessage::ArrangeToggled),
    );
    assert_eq!(state.arrange_select_open, None);
    assert!(!state.dashboard_arrange_open);

    // Opening Sort closes Group, by construction (`Option`, not two
    // booleans).
    state.arrange_select_open = Some(ArrangeSelect::Group);
    let _ = crate::app::update(
        &mut state,
        Message::Dashboard(DashboardMessage::ArrangeSelectOpenChanged(
            ArrangeSelect::Sort,
            true,
        )),
    );
    assert_eq!(state.arrange_select_open, Some(ArrangeSelect::Sort));

    // Leaving the dashboard closes whichever select was open.
    let _ = crate::app::update(&mut state, Message::Navigate(Screen::Settings));
    assert_eq!(state.arrange_select_open, None);
}

/// RFC-075 stage 0 inventory §2d: both empty-state buttons are real
/// Tab stops now.
#[test]
fn empty_workspace_add_first_project_is_reachable() {
    let mut state = AppState::new(AppConfig::default());
    state.workspace = Some(Workspace::new("Main"));
    state.load_phase = crate::state::LoadPhase::Ready;
    let mut rig = Rig::new(SIZE);

    // Shell (5, RFC-075 Amendment A2: neither nav tab disables); the 6th
    // reaches the empty state's own button.
    for _ in 0..6 {
        tab(&mut rig, &mut state);
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::empty::add_first_project())
    );
}

/// RFC-073 A8 handoff §4 (W6): the empty block's own Clear filters
/// button is gone (the toolbar's own is the one Clear filters now),
/// and "Select" is hidden outright while the filter matches nothing
/// — so the Tab sequence has nothing left after the toolbar's own
/// Clear filters, and wraps straight back to the page's first stop.
#[test]
fn no_matches_select_is_absent_and_the_toolbars_own_clear_filters_is_reachable() {
    let mut state = AppState::new(AppConfig::default());
    let alpha = Project::new("Alpha", "/tmp");
    state.workspace = Some(Workspace {
        projects: vec![alpha],
        ..Workspace::new("Main")
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    state.filter.search_text = "does-not-match-anything".to_owned();
    let mut rig = Rig::new(SIZE);

    // Shell (5, RFC-075 Amendment A2: neither nav tab disables) + chips (5) +
    // Arrange + search = 12 presses; the 13th reaches the toolbar's
    // own Clear filters (now active). "Select" is absent, and the
    // no-matches block carries no focusable control of its own, so
    // the 14th press wraps straight back to the page's first stop.
    for _ in 0..13 {
        tab(&mut rig, &mut state);
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::clear_filters())
    );
    tab(&mut rig, &mut state);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::nav_dashboard()),
        "nothing follows the toolbar's own Clear filters here — Tab must wrap"
    );
}

/// RFC-078 §3f reported, and Amendment A2 fixes: `nav_control`
/// (`shell.rs`) used to disable the current tab
/// (`on_press_maybe((!active).then_some(...))`), so pressing it made
/// it go away as a focus target and the documented default ("focus
/// moves to its nearest neighbour") sent focus to Refresh.
///
/// The fix is `on_press`, unconditionally — the current tab is never
/// disabled. `Control::keeps_focus(id)` (RFC-137/147,
/// `snora-interaction`'s own `control.rs`) is not needed on top of
/// that: the header bar's own control count and positions never
/// change when the screen below it does, so the same documented
/// default rule ("if the pressed control is still present, focus
/// stays there") already keeps focus on the tab once it is simply no
/// longer disabled — confirmed empirically here, not assumed from the
/// doc text alone. `snora::design::control` (the facade knotra
/// depends on) has no "focus stop, publishes nothing" option —
/// that is `snora_interaction::Control::focus_only`, not re-exported
/// by the facade — so pressing the current tab again still publishes
/// `Navigate`; `Message::Navigate`'s own handler is a no-op when the
/// screen does not change.
#[test]
fn enter_on_the_history_tab_leaves_focus_on_it() {
    let (mut state, _alpha_id) = one_project_state();
    let mut rig = Rig::new(SIZE);

    // RFC-075 Amendment A2: the current tab is no longer disabled, so Tab now
    // reaches it too — the very first Tab stop, since Dashboard is
    // `AppState::new`'s own default screen.
    tab(&mut rig, &mut state);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::nav_dashboard())
    );
    tab(&mut rig, &mut state);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::nav_history())
    );

    key(&mut rig, &state, Named::Enter);
    assert!(
        matches!(rig.messages(), [Message::Navigate(Screen::History)]),
        "Enter on the History tab must publish Navigate(History); got {:?}",
        rig.messages()
    );
    let published = rig.messages().last().unwrap().clone();
    drive(&mut rig, &mut state, published);

    assert_eq!(state.screen, Screen::History);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::nav_history()),
        "Amendment A2: focus must stay on the tab that switched the screen"
    );

    // Enter again, now that History is both current and focused.
    //
    // The handoff asks for "no other message published". That is not
    // reachable through `snora::design::control`'s own public surface:
    // every path that keeps a control a focus target also requires
    // `on_press`/`on_press_maybe` to carry a real `Message` (confirmed
    // by reading `snora-interaction-0.69.0/src/control.rs`'s own
    // `Control::focus_only` — "a focus stop that publishes nothing when
    // pressed" — which is exactly this case, but is not re-exported by
    // `snora::design::control`, and that crate's own module doc says
    // applications depend on `snora`, not `snora-interaction`,
    // directly). So Enter on the current tab still publishes
    // `Navigate` again — confirmed empirically, not assumed. What is
    // reachable, and what this asserts instead: that message changes
    // nothing observable and starts no refresh.
    let before_screen = state.screen.clone();
    let before_arrange = state.arrange_select_open;
    let before_settings_select = state.settings_select_open;
    let messages_before_second_press = rig.messages().len();
    key(&mut rig, &state, Named::Enter);
    let republished: Vec<Message> = rig.messages()[messages_before_second_press..].to_vec();
    // The handoff asked for "no other message published"
    // — not reachable through `snora::design::control`'s own public
    // surface (see the comment above), so what is checked instead is
    // that the second press publishes exactly the one `Navigate`
    // message back to the already-current screen, nothing else.
    assert!(
        matches!(republished.as_slice(), [Message::Navigate(Screen::History)]),
        "pressing the current tab again must republish only \
         Navigate(History); got {republished:?}"
    );
    for message in republished {
        drive(&mut rig, &mut state, message);
    }
    assert_eq!(state.screen, before_screen);
    assert_eq!(state.arrange_select_open, before_arrange);
    assert_eq!(state.settings_select_open, before_settings_select);
    assert!(
        !state.is_refreshing,
        "Navigate to the already-current screen must not start a refresh"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::nav_history()),
        "pressing the current tab again must not move focus"
    );
}

/// The same round-trip, History back to Dashboard (RFC-075 Amendment A2).
#[test]
fn enter_on_the_dashboard_tab_leaves_focus_on_it() {
    let (mut state, _alpha_id) = one_project_state();
    let mut rig = Rig::new(SIZE);

    // Start on History, the same way the live app would after a visit.
    // RFC-075 Amendment A2: Tab order is purely positional now (neither tab is
    // ever disabled), so the very first Tab lands on Dashboard —
    // whichever screen is current.
    drive(&mut rig, &mut state, Message::Navigate(Screen::History));
    tab(&mut rig, &mut state);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::nav_dashboard())
    );

    key(&mut rig, &state, Named::Enter);
    assert!(
        matches!(rig.messages(), [Message::Navigate(Screen::Dashboard)]),
        "Enter on the Dashboard tab must publish Navigate(Dashboard); got {:?}",
        rig.messages()
    );
    let published = rig.messages().last().unwrap().clone();
    drive(&mut rig, &mut state, published);

    assert_eq!(state.screen, Screen::Dashboard);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::nav_dashboard()),
        "Amendment A2: focus must stay on the tab that switched the screen"
    );

    // See `enter_on_the_history_tab_leaves_focus_on_it`'s own comment:
    // Enter on the current tab still publishes `Navigate` again
    // (snora's `Control::focus_only`, the mechanism that would avoid
    // this, is not reachable through `snora::design::control`). What
    // this asserts: that republished message changes nothing
    // observable, and focus does not move.
    let before_screen = state.screen.clone();
    let before_arrange = state.arrange_select_open;
    let before_settings_select = state.settings_select_open;
    let messages_before_second_press = rig.messages().len();
    key(&mut rig, &state, Named::Enter);
    let republished: Vec<Message> = rig.messages()[messages_before_second_press..].to_vec();
    // See `enter_on_the_history_tab_leaves_focus_on_it`'s
    // own comment — checked here instead of "no other message
    // published", which is not reachable through `snora::design::
    // control`'s own public surface.
    assert!(
        matches!(
            republished.as_slice(),
            [Message::Navigate(Screen::Dashboard)]
        ),
        "pressing the current tab again must republish only \
         Navigate(Dashboard); got {republished:?}"
    );
    for message in republished {
        drive(&mut rig, &mut state, message);
    }
    assert_eq!(state.screen, before_screen);
    assert_eq!(state.arrange_select_open, before_arrange);
    assert_eq!(state.settings_select_open, before_settings_select);
    assert!(
        !state.is_refreshing,
        "Navigate to the already-current screen must not start a refresh"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::nav_dashboard()),
        "pressing the current tab again must not move focus"
    );
}
