use super::{Rig, SIZE, drive, focused_id, key};
use crate::config::AppConfig;
use crate::message::{
    BackgroundMessage, Message, SelectionMessage, ShortcutMessage, SyncMessage, WorkspaceMessage,
};
use crate::state::layer::{Layer, WindowFocusMode};
use crate::state::{AppState, OperationOwner, Screen};
use crate::view::ids;
use iced::keyboard::key::Named;
use knotra_vcs::model::status::{RemoteStatus, RepositoryIdentity, VcsKind, WorkingTreeStatus};
use knotra_vcs::{Project, ProjectId, ProjectStatus, Workspace, WorkspaceStatus};

fn tab_to(rig: &mut Rig, state: &mut AppState, target: &iced::widget::Id) -> bool {
    for _ in 0..40 {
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

/// One project, selected, with a real upstream — "Get latest safely"
/// is enabled and a real Tab stop; "Check for updates" starts enabled
/// too (not missing, so `fetchable_ids` is non-empty), until the test
/// itself marks it busy.
fn one_project_selected_with_upstream() -> (AppState, ProjectId) {
    let mut state = AppState::new(AppConfig::default());
    let project = Project::new("Alpha", "/tmp");
    let id = project.id.clone();
    state.workspace = Some(Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    });
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![ProjectStatus {
            project_id: id.clone(),
            identity: RepositoryIdentity {
                path: "/tmp".into(),
                vcs_kind: VcsKind::Git,
            },
            context: None,
            remote: RemoteStatus {
                upstream: Some("origin/main".to_owned()),
                ..RemoteStatus::default()
            },
            working_tree: WorkingTreeStatus::default(),
            conflict: Default::default(),
            refreshed_at: jiff::Timestamp::now(),
            read_error: None,
        }],
        last_refresh: None,
    });
    state.selection_mode = true;
    state.selection.select_all(std::slice::from_ref(&id));
    state.load_phase = crate::state::LoadPhase::Ready;
    state.config.dashboard_all_set_collapsed = false;
    (state, id)
}

/// RFC-075 §4 row 2 (Amendment A2 §1): "Get latest safely" is
/// the control the page really, currently remembers as focused —
/// `ids::selection_bar::pull()` is never itself in `view.rs`'s own
/// `reserved` list, so nothing about this id's own disappearance
/// depends on the fix directly. The fix is proven by what sits right
/// next to it in the page's own tracked order instead: "Check for
/// updates" (`ids::selection_bar::fetch()`), which *is* reserved for
/// as long as the selection bar is drawn (`view.rs`: `if sel_bar_open
/// { reserved.push(ids::selection_bar::fetch()) }`), and which goes
/// disabled in the very same redraw "Get latest safely" does (both
/// gated on the one shared `operation_interlock.is_busy()` read).
/// Before this amendment, `merge_reserved` reinstated *every* id
/// `reserved` named, unconditionally — including "Check for updates",
/// even though the id genuinely lost here is "Get latest safely" —
/// manufacturing a "still there" id nothing in the real tree answers
/// to, for `belongs_on`'s own backward search to stop on one step too
/// early (exactly `remove_project_confirmed_lands_on_nothing_a_found_
/// bug_not_the_neighbour`'s own shape, A2 §1's row 1 test replaces).
/// After it: only the id focus actually belongs to is ever
/// reinstated, so a *different* reserved-but-disabled sibling is
/// never mistaken for the one that is genuinely missing.
///
/// "Check for updates running" is set up directly on `state`
/// (`operation_interlock.try_acquire`), not by driving the real
/// `SyncMessage::BulkFetchRequested` — that handler's own `Task::run`
/// spawns a real `VcsAdapter::fetch` subprocess this harness has no
/// reactor for (the same bypass this file's other modules already use
/// for `FreezeValidationDone`/`SmartPullRetryStatusReady`). The lease
/// alone is enough: `selection_bar::view`'s own `busy` read is the
/// only thing gating both buttons, and every `focused_id`/`drive`
/// call below rebuilds the real view against whatever `state` holds,
/// through the real tree, regardless of how `state` reached that
/// shape.
#[test]
fn check_for_updates_reserved_and_disabled_never_steals_get_latest_safelys_neighbour() {
    let (mut state, _id) = one_project_selected_with_upstream();
    let mut rig = Rig::new(SIZE);

    // "Get latest safely" is real, enabled, and becomes the page's
    // own remembered focus, by a real Tab press.
    assert!(tab_to(&mut rig, &mut state, &ids::selection_bar::pull()));
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::selection_bar::pull())
    );

    // "Check for updates running": the interlock goes busy, which
    // `selection_bar::view` reads to disable *both* buttons in this
    // same redraw — "Check for updates" is still named in `reserved`
    // (the bar is still drawn), "Get latest safely" never was.
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::BulkFetch)
        .expect("sanity: the interlock must be free to acquire");
    assert!(state.operation_interlock.is_busy());

    // Whatever the page's own neighbour search lands on here, it must
    // never be "Check for updates" own ghost — the one id RFC-075 A2 §1
    // forbids `merge_reserved` from ever reinstating on "Get latest
    // safely"'s behalf.
    assert_ne!(
        focused_id(&mut rig, &state),
        Some(ids::selection_bar::fetch()),
        "a disabled, merely-reserved Check for updates must never be mistaken for the \
         id focus actually belongs to"
    );

    // Now the whole selection bar goes — "Check for updates" and
    // "Get latest safely" both vanish from the tree together, by a
    // path that never once pressed "Get latest safely" itself
    // (`SelectionMessage::Clear`, real-world equivalent: a background
    // refresh dropping the last selected project, or any other
    // caller of `clear_selection_mode`).
    drive(
        &mut rig,
        &mut state,
        Message::Selection(SelectionMessage::Clear),
    );
    assert!(
        !state.selection_mode,
        "sanity: Clear must leave selection mode, taking the whole bar with it"
    );
    assert!(
        state.operation_interlock.release_if_matches(lease_id),
        "sanity: the lease acquired above must still be the active one"
    );

    let after = focused_id(&mut rig, &state);
    assert!(
        after.is_some(),
        "a control the tree reports must be focused — never nowhere — once the bar \
         that held both the remembered focus and its disabled, reserved sibling is \
         gone entirely"
    );
    assert_ne!(
        after,
        Some(ids::selection_bar::fetch()),
        "never a reinstated id nothing in the real tree answers to, even once the bar \
         itself is gone"
    );
}

/// RFC-074 Stage 1 D4: "a control in the bar cannot hold focus on a
/// screen where the bar is not drawn", and "leaving and returning"
/// keeps the selection. "Exit selection" is tabbed to and genuinely
/// focused (the same real-key-path proof the row above this one
/// makes), then `Message::Navigate` — what activating the shell's own
/// History link publishes — takes the whole bar with it, by
/// `view.rs`'s new `if matches!(state.screen, Screen::Dashboard)`
/// gate. The bar's own id is never in `reserved` once it is gone (the
/// same `sel_bar_open`-conditioned push the row above this one reads),
/// so this does not depend on Amendment A2 F1's fix directly — it
/// proves the more basic thing that fix's own neighbour-fallback
/// (`belongs_on`) rests on: focus never still claims to be an id the
/// real tree no longer answers to, and returning redraws the bar as a
/// real, reachable Tab stop again, with the same selection.
#[test]
fn selection_bar_focus_does_not_survive_leaving_the_dashboard() {
    let (mut state, id) = one_project_selected_with_upstream();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::selection_bar::exit()));
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::selection_bar::exit())
    );

    drive(&mut rig, &mut state, Message::Navigate(Screen::History));

    assert_eq!(state.screen, Screen::History);
    assert!(
        state.selection_mode,
        "leaving the dashboard must keep the selection"
    );
    assert!(state.selection.contains(&id));
    assert_ne!(
        focused_id(&mut rig, &state),
        Some(ids::selection_bar::exit()),
        "the bar's own control cannot still hold focus once the bar itself is gone"
    );

    drive(&mut rig, &mut state, Message::Navigate(Screen::Dashboard));

    assert!(
        state.selection_mode,
        "returning must still carry the same selection"
    );
    assert!(state.selection.contains(&id));
    assert!(
        tab_to(&mut rig, &mut state, &ids::selection_bar::exit()),
        "the bar's own control must be a real Tab stop again once it returns"
    );
}

/// RFC-074 Stage 2 handoff §3/§4 row 6: one project, **not** selected,
/// **not** dirty, with updates available — so the toolbar's own "Get
/// latest safely" is drawn (`get_latest_button_visible`), and the
/// plan it opens has no dirty entry, so its own entry (`entry_id`) is
/// Cancel, the exact shape `get_latest_safely_by_enter_focuses_the_
/// plans_entry` below already proved for the selection bar's own
/// button.
fn one_behind_project_not_selected() -> (AppState, ProjectId) {
    let mut state = AppState::new(AppConfig::default());
    let project = Project::new("Alpha", "/tmp");
    let id = project.id.clone();
    state.workspace = Some(Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    });
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![ProjectStatus {
            project_id: id.clone(),
            identity: RepositoryIdentity {
                path: "/tmp".into(),
                vcs_kind: VcsKind::Git,
            },
            context: None,
            remote: RemoteStatus {
                ahead: 0,
                behind: 2,
                upstream: Some("origin/main".to_owned()),
            },
            working_tree: WorkingTreeStatus::default(),
            conflict: Default::default(),
            refreshed_at: jiff::Timestamp::now(),
            read_error: None,
        }],
        last_refresh: None,
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    state.config.dashboard_all_set_collapsed = false;
    (state, id)
}

/// RFC-074 Stage 2 handoff §3/§4 row 6: entry by Enter focuses the plan's own entry,
/// and closing it returns focus to the toolbar button — the same
/// shape `get_latest_safely_by_enter_focuses_the_plans_entry` proved
/// for the selection bar's own button, through the identical
/// `BulkPullRequested` message (§1: "the same message the palette's
/// path with no selection" dispatches too), now from the toolbar.
/// "Return to a neighbour" (A1's own rule, when the opener itself is
/// gone) is `add_workspace_closed_three_ways_returns_focus_to_the_
/// switcher`'s own already-proved mechanism — nothing in this stage
/// changes it, so it is not re-proved here.
#[test]
fn get_latest_toolbar_button_by_enter_focuses_the_plans_entry_and_returns_on_close() {
    let (mut state, _id) = one_behind_project_not_selected();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::toolbar::get_latest()));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    assert!(matches!(
        opened,
        Message::Sync(SyncMessage::BulkPullRequested)
    ));
    drive(&mut rig, &mut state, opened);
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest)
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(crate::view::ids::smart_pull::cancel()),
        "opened from the keyboard, the plan's own entry must be focused"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::Close),
    );
    assert_eq!(crate::state::layer::top_layer(&state), None);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::get_latest()),
        "on close, focus must return to the toolbar button that opened it"
    );
}

/// RFC-074 Stage 3 handoff §2 row 6: a row's own "Get latest safely",
/// entry and return by keyboard, **including the row ceasing to
/// qualify after the plan runs** — Amendment A1's own neighbour rule
/// must then apply, the same as it already does for a vanished
/// control anywhere else in this file (e.g. `add_workspace_closed_
/// three_ways_returns_focus_to_the_switcher`, `stage3_amendment_a1_
/// return_on_close`).
#[test]
fn get_latest_row_button_by_enter_focuses_the_plans_entry_and_falls_to_a_neighbour_once_it_no_longer_qualifies()
 {
    let (mut state, id) = one_behind_project_not_selected();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::row::get_latest(&id)));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    assert!(matches!(
        opened,
        Message::Sync(SyncMessage::RowPullRequested(ref opened_id)) if *opened_id == id
    ));
    drive(&mut rig, &mut state, opened);
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest)
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(crate::view::ids::smart_pull::cancel()),
        "opened from the keyboard, the plan's own entry must be focused"
    );

    // The pull "ran": the project is no longer behind, so its own row
    // no longer shows the button at all — stands in for a completed
    // pull's own refresh, the same direct-state-mutation shortcut this
    // file's other modules already use for an async completion no
    // headless harness runs for real.
    if let Some(status) = state
        .workspace_status
        .as_mut()
        .and_then(|ws| ws.projects.iter_mut().find(|p| p.project_id == id))
    {
        status.remote.behind = 0;
    }

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::Close),
    );
    assert_eq!(crate::state::layer::top_layer(&state), None);
    assert_ne!(
        focused_id(&mut rig, &state),
        Some(ids::row::get_latest(&id)),
        "the row's own button is gone — focus cannot still claim to be it"
    );
}

/// One project, clean, selected — "Get latest safely" opens with
/// nothing tabbed to first (RFC-121), the shape every row below
/// needs: no dirty projects, so `AwaitingConfirm`'s own entry
/// (Cancel) is a real, reachable Tab stop (same fixture and the same
/// reasoning as `stage3_amendment_a1_mouse_mode_and_phases::one_
/// clean_project_selected`, redefined here rather than shared across
/// `mod` boundaries, matching this file's own convention).
fn one_clean_project_selected() -> (AppState, ProjectId) {
    let mut state = AppState::new(AppConfig::default());
    let project = Project::new("Alpha", "/tmp");
    let id = project.id.clone();
    state.workspace = Some(Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    });
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![ProjectStatus {
            project_id: id.clone(),
            identity: RepositoryIdentity {
                path: "/tmp".into(),
                vcs_kind: VcsKind::Git,
            },
            context: None,
            remote: RemoteStatus {
                upstream: Some("origin/main".to_owned()),
                ..RemoteStatus::default()
            },
            working_tree: WorkingTreeStatus::default(),
            conflict: Default::default(),
            refreshed_at: jiff::Timestamp::now(),
            read_error: None,
        }],
        last_refresh: None,
    });
    state.selection_mode = true;
    state.selection.select_all(std::slice::from_ref(&id));
    state.load_phase = crate::state::LoadPhase::Ready;
    state.config.dashboard_all_set_collapsed = false;
    (state, id)
}

/// RFC-075 §4 row 3 (Amendment A2 §2): the real race the fix
/// closes. "Get latest safely" opened by a click starts with
/// `window_focus_mode` genuinely `None` — unresolved — until its own
/// `tab_anchor` round trip answers, asynchronously, with
/// `Message::WindowFocusModeResolved` (`focus_ops::settle_layer_
/// focus`'s own `(None, Some(layer))` arm). `drive()` never applies a
/// `Task`'s own `Action::Output` (confirmed by this file's own
/// `stage3_amendment_a1_mouse_mode_and_phases` module doc comment), so
/// driving just the click-open message genuinely leaves that
/// resolution outstanding here — the same gap a real build has for
/// however long the round trip takes.
///
/// Tab, pressed in exactly that gap, must still set `Keyboard` itself
/// (`handle_shortcut`'s own flip, widened by this amendment to fire
/// from `None` too, not only `Mouse`) — proven here by driving
/// `Message::Shortcut(FocusNext)` next, with no `WindowFocusModeResolved`
/// driven in between. The late answer, driven by hand afterward
/// (simulating the real round trip actually landing only *after* the
/// Tab that beat it), must never undo it (`update_inner`'s own "a late
/// answer never overrides `Keyboard`" guard). Finally, the next phase
/// change — now genuinely in `Keyboard` mode, not merely flagged as
/// such with no real effect — focuses its own new entry, the same
/// mechanism and the same `AwaitingConfirm` → `RetryPreparationFailed`
/// transition `stage3_amendment_a1_mouse_mode_and_phases::get_latest_
/// safely_by_click_then_tab_then_a_later_phase_change`'s own second
/// half already established (its own doc comment explains the bypass
/// below: a mismatched `lease_id` against a hand-built `retry_
/// preparation` is what a real `smart_pull_retry_status_ready` would
/// itself answer with, with nothing bypassed).
///
/// **Seen failing first**: reverting just the two named spots
/// (`handle_shortcut`'s own flip condition, `WindowFocusModeResolved`'s
/// own handler in `update_inner`) and re-running this exact test is
/// this amendment's own §5 report requirement.
#[test]
fn tab_before_the_late_answer_sets_keyboard_and_the_late_answer_never_undoes_it() {
    let (mut state, id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    // Opened by a click: nothing tabbed to first (RFC-121).
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::BulkPullRequested),
    );
    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest)
    );
    assert_eq!(
        state.window_focus_mode, None,
        "sanity: the mode's own async round trip has not answered yet"
    );

    // Tab, in that exact gap.
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(
        state.window_focus_mode,
        Some(WindowFocusMode::Keyboard),
        "Tab, pressed before the mode resolves, must set Keyboard itself"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::smart_pull::close()),
        "and really move focus to the window's own first control, by Scope::Window"
    );

    // The late answer, arriving only now.
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Mouse),
    );
    assert_eq!(
        state.window_focus_mode,
        Some(WindowFocusMode::Keyboard),
        "a late Mouse answer must never override the Keyboard Tab already set"
    );

    // Planning's own entry (none) differs from AwaitingConfirm's
    // (Cancel) — moves the phase along, as the real chain would.
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );
    assert!(tab_to(&mut rig, &mut state, &ids::smart_pull::cancel()));

    let workspace_id = state.workspace.as_ref().unwrap().id;
    let lease_id = crate::state::OperationLeaseId(778);
    let request_id = crate::state::sync::RetryPreparationId(1);
    state.sync.retry_preparation = Some(crate::state::sync::SmartPullRetryPreparation {
        id: request_id,
        workspace_id,
        source_operation_id: knotra_vcs::OperationId::new(),
        lease_id,
        eligible_ids: vec![id],
        exclusions: Vec::new(),
    });
    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::SmartPullRetryStatusReady {
            request_id,
            workspace_id,
            lease_id,
            statuses: Vec::new(),
        }),
    );
    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest),
        "sanity: the window must still be open"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::smart_pull::retry_failed_close()),
        "the next phase change, genuinely in Keyboard mode despite the race above, must \
         focus the new phase's own entry"
    );
}

/// RFC-075 §4 row 4 (Amendment A2 §3): each `tab_anchor`/Tab
/// query is answered by the wrapper its own caller names
/// (`app.rs::window_or_page_scope`), never by "whichever wrapper
/// happens to answer" (the retired heuristic). The workspace
/// switcher's own menu is chosen deliberately: a `header_menu` slot,
/// not `AppLayout::dialog` like every other window this file already
/// covers, but still wrapped in its own `focus_by_id_window`
/// (`shell.rs::switcher_menu`) per this amendment's §3.
///
/// Page scope answers first, with no window open at all (`Scope::
/// Page`, `top_layer` `None`). Once the menu opens, `Scope::Window`
/// answers every Tab query inside it — proven both by what IS
/// reachable (every one of the menu's own real entries, confirmed in
/// no particular order since `tab_to` only asserts reachability) and
/// by what is NOT: the page's own control that opened the menu,
/// `ids::shell::workspace_switcher()`, must never reappear in this
/// traversal while the menu is open — `snora::Inert` hides the page's
/// own content for exactly this long, so a query wrongly answered by
/// the page's own frozen wrapper would find it anyway. Closing the
/// menu returns focus to that exact control, proof the page's own
/// memory was never touched by the window's own Tab traversal above
/// it.
#[test]
fn window_scope_answers_tab_inside_it_page_scope_never_does() {
    let mut state = AppState::new(AppConfig::default());
    state.all_workspaces = vec![Workspace::new("Main"), Workspace::new("Second")];
    state.active_workspace_idx = 0;
    state.workspace = state.all_workspaces.first().cloned();
    let mut rig = Rig::new(SIZE);

    // Page scope, no window open: a real page control is reachable.
    assert!(tab_to(
        &mut rig,
        &mut state,
        &ids::shell::workspace_switcher()
    ));
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::workspace_switcher())
    );

    // Opens the menu by a real Enter press — real prior focus (the
    // switcher button itself) resolves Keyboard mode.
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    assert!(matches!(
        opened,
        Message::Workspace(WorkspaceMessage::SwitcherToggled)
    ));
    drive(&mut rig, &mut state, opened);
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );
    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::WorkspaceMenu)
    );

    // The page's own control is not reachable while the menu is open
    // — `Scope::Window` answers this traversal now, never `Scope::Page`.
    assert!(
        !tab_to(&mut rig, &mut state, &ids::shell::workspace_switcher()),
        "the page's own switcher button must never reappear in the window's own Tab \
         traversal while the menu is open"
    );

    // Every one of the menu's own real entries is reachable.
    let second_id = state.all_workspaces[1].id;
    assert!(tab_to(
        &mut rig,
        &mut state,
        &ids::switcher::row(&second_id)
    ));
    assert!(tab_to(
        &mut rig,
        &mut state,
        &ids::switcher::add_workspace()
    ));
    assert!(tab_to(&mut rig, &mut state, &ids::switcher::rename()));
    assert!(tab_to(&mut rig, &mut state, &ids::switcher::delete()));

    // Closing the menu returns focus to the page's own control that
    // opened it — the page scope's own memory, untouched by any of
    // the window's own Tab traversal above.
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::Close),
    );
    assert_eq!(crate::state::layer::top_layer(&state), None);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::workspace_switcher()),
        "closing the window must return focus to the page's own control that opened it"
    );
}

/// RFC-075 handoff "Get latest opens with focus" §3 (K3): a real Enter
/// press was once seen to do nothing on "Start getting latest" (Space
/// worked) — this drives a real `key(..., Named::Enter)` once Tab has genuinely
/// landed real focus there (never a hand-sent `ExecuteRequested`), the one
/// path that finding was ever about. Could not be reproduced live through
/// `gui-session.sh` either (see this fork's own report): both the main
/// Enter and the keypad Enter correctly pressed a genuinely focused
/// control there and on "Close" in the same session. Kept here as the
/// acceptance-level regression this handoff asked for, independent of
/// whatever the live session's own cause turns out to have been.
#[test]
fn get_latest_start_button_presses_on_a_real_enter_once_really_focused() {
    let (mut state, id) = one_behind_project_not_selected();
    state.selection_mode = true;
    state.selection.select_all(std::slice::from_ref(&id));
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::BulkPullRequested),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );
    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest),
        "sanity: the plan must be open"
    );

    assert!(
        tab_to(&mut rig, &mut state, &ids::smart_pull::start()),
        "sanity: Tab must be able to reach \"Start getting latest\""
    );

    key(&mut rig, &state, Named::Enter);
    assert!(
        matches!(
            last_message(&rig),
            Message::Sync(SyncMessage::ExecuteRequested)
        ),
        "a real Enter press on a genuinely focused \"Start getting latest\" must publish the \
         same message a click does; got {:?}",
        last_message(&rig)
    );
}
