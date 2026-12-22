//! RFC-075 handoff "Get latest opens with focus" Amendment A1 §1: a window
//! that opens before its own plan/list is ready must still land on
//! **whatever entry it has once the keyboard/mouse answer actually
//! arrives** — not the entry (if any) it had the moment it opened.
//!
//! **"Both orders, each its own test"** (the amendment's own words):
//! `Message::WindowFocusModeResolved` and the window's own "the plan/list
//! is now ready" message are two independent `Task` outputs from the same
//! `Task::batch`, and nothing about this test harness — or the real
//! engine — makes either one *reliably* arrive before the other. Rather
//! than trust whichever order one `Task::batch` happens to drain in (which
//! `drive_following_outputs` cannot be made to choose), the two
//! order-sensitive tests below drive each of those two real message types
//! by hand, directly, in the order under test — never
//! `Message::WindowFocusModeResolved` used to *skip* the real `tab_anchor`
//! round trip (every other test here, and `stage3_get_latest_opens_with_
//! focus.rs`'s own module doc, still treats that as the thing never to
//! do), only to *pin down* which of the two possible arrivals is being
//! exercised, once that round trip's own real outcome (`Keyboard`, since
//! real prior focus genuinely precedes every open below) is independently
//! known to be correct from the other tests in this module and in
//! `stage3_get_latest_opens_with_focus.rs`.
//!
//! **Found while enumerating "every control that opens a window" by
//! instrument** (not assumed from the handoff's own three named
//! examples): the selection bar's own "Change work area" button
//! (`ContextMessage::BulkOpenRequested`) opens `Layer::ChangeWorkArea` in
//! `ContextPhase::LoadingList`, which — exactly like `SyncPhase::Planning`
//! — has no entry (`context_switch::entry_id`'s own `LoadingList(_) =>
//! None` arm) until its own list finishes loading. This is the same
//! defect class as the handoff's own three named controls, not a
//! coincidence: both races are the general "a window opens before its own
//! content is ready" shape `settle_layer_focus`'s doc comment now
//! describes, and this fix is not specific to `smart_pull`.

use super::{Rig, SIZE, drive, drive_following_outputs, focused_id, key};
use crate::config::AppConfig;
use crate::message::{ContextMessage, Message, ShortcutMessage, SyncMessage};
use crate::state::context::ContextPhase;
use crate::state::layer::{Layer, WindowFocusMode};
use crate::state::{AppState, LoadPhase};
use crate::view::ids;
use iced::keyboard::key::Named;
use knotra_vcs::model::status::{
    ContextList, RemoteStatus, RepositoryIdentity, VcsKind, WorkingTreeStatus,
};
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

/// One project, selected, with a real upstream — the selection bar's own
/// "Get latest safely"/"Change work area" are both enabled, and the plan
/// `BulkPullRequested` opens has no dirty entry, so its own entry
/// (`entry_id`) is Cancel directly, the simplest shape for isolating the
/// race itself from K2's own "which control is the entry" question
/// (already settled, separately, by `smart_pull_entry_id`'s own tests).
/// A hand-rolled copy of the same-named fixture elsewhere in this
/// directory, matching this directory's own established per-module
/// convention (no shared fixture export between test modules).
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
    state.load_phase = LoadPhase::Ready;
    state.config.dashboard_all_set_collapsed = false;
    (state, id)
}

/// One project, **not** selected, not dirty, with updates available — so
/// the toolbar's own "Get latest safely" is drawn
/// (`get_latest_button_visible`) and the row's own is too. A hand-rolled
/// copy of `stage3_amendment_a2_tests::one_behind_project_not_selected`,
/// same reasoning.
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
    state.load_phase = LoadPhase::Ready;
    state.config.dashboard_all_set_collapsed = false;
    (state, id)
}

/// **The defect's own order, reproduced through real message types, by
/// hand, in the order the live bug actually showed it: the plan becomes
/// ready, *then* the keyboard/mouse answer arrives.**
/// Tabs to the selection bar's own "Get latest safely", presses a real
/// Enter (never a click — RFC-121), drives the resulting `BulkPullRequested`
/// (opens `Planning`, no entry yet), then `SmartPullPlanRequested` (the
/// real follow-up `BulkPullRequested`'s own handler already returns as a
/// `Task::done` — `app/sync.rs`'s own code, not invented here) — the plan
/// is now ready (`AwaitingConfirm`, entry Cancel), but the window's own
/// keyboard/mouse answer has not arrived yet, so nothing is focused yet
/// (correct: not knowing the mode, nothing commits to a guess). Only then
/// does `WindowFocusModeResolved(Keyboard)` arrive — the real value
/// `tab_anchor` would resolve to here (confirmed independently, by the
/// unmodified async round trip, in `enter_on_a_rows_get_latest_safely_
/// focuses_its_entry` below) — and *that* is what must focus Cancel.
#[test]
fn plan_ready_before_the_answer_still_focuses_the_entry_once_it_arrives() {
    let (mut state, _id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::selection_bar::pull()));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    assert!(matches!(
        opened,
        Message::Sync(SyncMessage::BulkPullRequested)
    ));
    drive(&mut rig, &mut state, opened);
    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest),
        "sanity: the window itself opens synchronously, before its own plan"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );
    assert!(
        matches!(
            state.sync.phase,
            crate::state::sync::SyncPhase::AwaitingConfirm(_)
        ),
        "sanity: the plan is ready now"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        None,
        "the answer has not arrived yet — nothing is focused on a guess"
    );

    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(crate::view::ids::smart_pull::cancel()),
        "the rule: focus goes to the entry the window has *at the moment the answer \
         arrives*, not the one (none) it had when it opened"
    );
}

/// The other order: the answer arrives first, the plan becomes ready
/// after. Not the order the live defect showed (that order is already
/// handled correctly by `settle_layer_focus`'s own pre-existing "same
/// layer still open, phase changes while in Keyboard mode" rule, entirely
/// unchanged by this amendment) — included anyway because the handoff
/// asks for both orders, each its own test, and because asserting it
/// explicitly is what tells a future change that breaks *this* order
/// apart from the one above.
#[test]
fn the_answer_before_the_plan_ready_also_focuses_the_entry() {
    let (mut state, _id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::selection_bar::pull()));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    drive(&mut rig, &mut state, opened);

    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );
    assert_eq!(
        state.window_focus_mode,
        Some(WindowFocusMode::Keyboard),
        "sanity: the mode resolves even though there is nothing to focus yet"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        None,
        "sanity: Planning has no entry — nothing to focus yet, by either order"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(crate::view::ids::smart_pull::cancel()),
        "mode already Keyboard, entry changed by a genuine phase change — the plan's own \
         entry is focused"
    );
}

/// Enter on a row's own "Get latest safely" — the handoff's second named
/// control — through the real, un-sequenced chain
/// (`drive_following_outputs`, which drains whichever order its own
/// `Task::batch` happens to produce): the two tests above already prove
/// both orders resolve correctly on their own, so this one is free to
/// prove the real chain — including the real `tab_anchor` round trip,
/// never hand-answered here — reaches the same place.
#[test]
fn enter_on_a_rows_get_latest_safely_focuses_its_entry() {
    let (mut state, id) = one_behind_project_not_selected();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::row::get_latest(&id)));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    assert!(matches!(
        opened,
        Message::Sync(SyncMessage::RowPullRequested(ref opened_id)) if *opened_id == id
    ));

    drive_following_outputs(&mut rig, &mut state, opened);

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest)
    );
    assert_eq!(
        state.window_focus_mode,
        Some(WindowFocusMode::Keyboard),
        "real prior focus (the row's own button) must resolve Keyboard mode for real"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(crate::view::ids::smart_pull::cancel()),
        "the real chain, whichever order it drains in, must still land on the entry"
    );
}

/// Enter on the toolbar's own "Get latest safely" — the handoff's third
/// named control — same shape as the row's own, above.
#[test]
fn enter_on_the_toolbars_get_latest_safely_focuses_its_entry() {
    let (mut state, _id) = one_behind_project_not_selected();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::toolbar::get_latest()));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    assert!(matches!(
        opened,
        Message::Sync(SyncMessage::BulkPullRequested)
    ));

    drive_following_outputs(&mut rig, &mut state, opened);

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest)
    );
    assert_eq!(state.window_focus_mode, Some(WindowFocusMode::Keyboard));
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(crate::view::ids::smart_pull::cancel())
    );
}

/// **The answer arrives after Tab has already moved focus in the
/// window: focus stays where Tab put it.** Opens the plan, presses real
/// Tab three times (the window's own first three real Tab stops — the
/// dialog's own header close button, then Cancel (the entry), then
/// Start, confirmed by instrument below rather than assumed), then lets
/// the late `Keyboard` answer arrive — it must not pull focus back onto
/// the entry, since the reader has already moved it with Tab since the
/// window opened (`Message::WindowFocusModeResolved`'s own "already
/// `Keyboard`, leave it" guard, which real Tab use sets directly in
/// `handle_shortcut`, ahead of this answer).
#[test]
fn tab_already_moved_focus_before_the_answer_arrives_and_it_stays_there() {
    let (mut state, _id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::selection_bar::pull()));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    drive(&mut rig, &mut state, opened);
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );
    assert_eq!(
        state.window_focus_mode, None,
        "sanity: the answer has not arrived yet"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(
        state.window_focus_mode,
        Some(WindowFocusMode::Keyboard),
        "sanity: a real Tab inside the open window sets Keyboard mode directly, ahead of \
         the async answer"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(crate::view::ids::smart_pull::close()),
        "sanity: the dialog's own header close button is this window's first real Tab \
         stop, drawn ahead of the footer — found by instrument, not assumed"
    );

    // Two more real Tabs: past the entry (Cancel) itself, landing on
    // Start — a control different from the entry, so this test can tell
    // the late answer's own effect apart from Tab's own, already-correct
    // landing.
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    let after_three_tabs = focused_id(&mut rig, &state);
    assert_eq!(
        after_three_tabs,
        Some(crate::view::ids::smart_pull::start()),
        "sanity: three real Tabs reach Start — close, then Cancel (the entry), then Start"
    );

    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        after_three_tabs,
        "the late answer (already Keyboard) must leave focus exactly where Tab put it, not \
         pull it back onto the entry"
    );
}

/// **A click, with no keyboard use before it, still focuses nothing.**
/// RFC-121: a click presses without focusing, so `tab_anchor` finds no
/// real prior focus and the window resolves `Mouse` — covered for the
/// palette's own path already (`stage3_get_latest_opens_with_focus.rs`);
/// this is the same rule for `BulkPullRequested`'s own direct path,
/// opened the way a mouse click on the selection bar's button would
/// (`Message::Sync(SyncMessage::BulkPullRequested)` directly, with no
/// real Tab navigation anywhere first).
#[test]
fn a_mouse_click_opens_the_plan_with_nothing_focused() {
    let (mut state, _id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    drive_following_outputs(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::BulkPullRequested),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest)
    );
    assert_eq!(
        state.window_focus_mode,
        Some(WindowFocusMode::Mouse),
        "sanity: with nothing on the page ever really focused, this must resolve Mouse"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        None,
        "a click, however many messages its own opening took, focuses nothing"
    );
}

/// **The same defect class, in a different window**: the selection bar's
/// own "Change work area" opens `Layer::ChangeWorkArea` in `ContextPhase::
/// LoadingList`, which has no entry either — found by instrument while
/// enumerating every control that opens a window (this file's own module
/// doc). `ContextListLoaded`'s own async fetch is not something this
/// harness runs for real (no live VCS at the fixture's `/tmp` path); the
/// list "arriving" is simulated the same direct-state-mutation way
/// `stage3_amendment_a2_tests.rs`'s own row test already simulates a pull
/// having "run" — not a stand-in for `Message::WindowFocusModeResolved`
/// (never hand-sent to skip *that*), only for the unrelated async VCS
/// fetch this fix does not concern.
#[test]
fn switching_work_area_from_the_selection_bar_focuses_its_entry_once_the_list_loads() {
    let (mut state, id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::selection_bar::switch()));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    assert!(matches!(
        opened,
        Message::Context(ContextMessage::BulkOpenRequested)
    ));
    drive(&mut rig, &mut state, opened);

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::ChangeWorkArea)
    );
    assert!(
        matches!(state.context_ops.phase, ContextPhase::LoadingList(_)),
        "sanity: the list is not ready yet — this phase has no entry"
    );
    assert_eq!(
        crate::view::overlays::context_switch_entry_id(&state),
        None,
        "sanity: confirmed by the same function settle_layer_focus itself asks"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );
    // (No-op for this window — `SmartPullPlanRequested` only changes
    // `Layer::GetLatest`. Driven here anyway to prove the fix's
    // `focus_top_layer_entry_now` genuinely reads *this* layer's own
    // `entry_id`, not a value belonging to a different window.)
    assert_eq!(
        focused_id(&mut rig, &state),
        None,
        "sanity: unrelated, still nothing to focus"
    );

    state.context_ops.phase = ContextPhase::BrowsingList {
        project_id: id,
        list: ContextList::default(),
        search: String::new(),
    };
    assert_eq!(
        focused_id(&mut rig, &state),
        None,
        "sanity: the list became ready with no answer yet — still nothing is focused"
    );

    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::context_switch::target()),
        "the same rule, in a window this amendment's own three named examples never \
         mentioned: focus goes to the entry this window has right now"
    );
}
