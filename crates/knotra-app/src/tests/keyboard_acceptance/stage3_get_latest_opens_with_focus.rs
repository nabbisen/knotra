//! RFC-075 handoff "Get latest opens with focus" §1: a window opened by a
//! command chosen from the keyboard in another window (so far, the Command
//! Palette is the only such case) must end up in `Keyboard` focus mode and
//! land on its own entry — `RFC-075 D3`'s rule, regardless of the real
//! order its own opening messages settle in.
//!
//! Every test here drives the *real* keyboard-activation message
//! (`PaletteMessage::EntrySubmitted`, not `EntryClicked` — the message the
//! search field's own real `on_submit` produces, never a mouse click) and
//! the command it dispatches through [`super::drive_following_outputs`],
//! never by sending `Message::WindowFocusModeResolved` by hand — doing that
//! instead is exactly why the pre-existing
//! `stage3_amendment_a1_return_on_close::
//! palette_opens_get_latest_safely_cancel_returns_to_the_palette_opener`
//! test passes on the unfixed code.
//!
//! **Found by instrument, while building these tests** (not assumed from
//! the handoff's own leads): `knotra_ui::widget::keyed`'s page-scope
//! `FollowsId` wrap does not reset "was something really focused" back to
//! `None` just because an intervening frame renders with no window open —
//! it keeps whatever the page last genuinely held (the control that opened
//! the *first* window in a chain) until the page becomes visible again with
//! nothing re-claiming it. So a palette opened by real Tab+Enter navigation
//! (establishing real page focus on the palette button first) leaves
//! `tab_anchor(Scope::Page)` answering "yes" for *every* window that opens
// from inside it afterward, by mouse or keyboard alike — not because of a
//! leak this handoff's fix introduces, but because that heuristic was never
//! about *this* click specifically, only about whether the page shows any
//! recent real keyboard use at all. The tests below that need a genuinely
//! mouse-only history open the palette directly (`Message::Palette(Opened)`,
//! simulating the shell button's `on_press`, not a real Tab+Enter) so the
//! page itself is never really focused on anything to begin with.

use super::{Rig, SIZE, drive, drive_following_outputs, focused_id, key};
use crate::config::AppConfig;
use crate::message::{Message, PaletteMessage, ShortcutMessage, SyncMessage};
use crate::state::AppState;
use crate::state::layer::{Layer, WindowFocusMode};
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

/// The most recently published message — mirrors
/// `stage3_amendment_a1_return_on_close`'s own helper of the same name.
fn last_message(rig: &Rig) -> Message {
    rig.messages()
        .last()
        .cloned()
        .expect("the key press must have published a message")
}

/// One clean project, selected — its own plan has no choice to make
/// (nothing dirty), so `smart_pull::entry_id` names Cancel directly. A
/// hand-rolled copy of `stage3_amendment_a1_return_on_close`'s own fixture
/// of the same name, matching this file's own established per-module
/// precedent (no shared export between test modules in this directory).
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

/// Opens the Command Palette for real, by keyboard (Tab to it, then a real
/// Enter press), through [`drive_following_outputs`] rather than by hand —
/// the palette's own open-mode resolution is the async `tab_anchor` round
/// trip too, and runs here for real, confirming it already resolves
/// `Keyboard` correctly on its own (the shell's palette button genuinely
/// holds real focus the instant before it opens).
fn open_palette_by_keyboard(rig: &mut Rig, state: &mut AppState) {
    assert!(
        tab_to(rig, state, &ids::shell::palette()),
        "sanity: Tab must reach the palette button"
    );
    key(rig, state, Named::Enter);
    let opened = last_message(rig);
    assert!(matches!(opened, Message::Palette(PaletteMessage::Opened)));
    drive_following_outputs(rig, state, opened);
    assert_eq!(crate::state::layer::top_layer(state), Some(Layer::Palette));
    assert_eq!(
        state.window_focus_mode,
        Some(WindowFocusMode::Keyboard),
        "sanity: the palette itself, opened by a real Tab+Enter, must already resolve to \
         Keyboard mode on its own — this file's fix concerns only what happens next"
    );
}

/// Opens the Command Palette the way a mouse click on the shell's own
/// palette button would (`Message::Palette(PaletteMessage::Opened)`
/// directly, the same message that button's `on_press` sends) — crucially,
/// with **no real Tab navigation anywhere first**, so the page itself never
/// holds real focus on anything, matching RFC-121 ("a click never
/// focuses"). Used by the tests below that need a genuinely mouse-only
/// history, to avoid the page-level confound documented in this file's own
/// module doc comment.
fn open_palette_by_click(rig: &mut Rig, state: &mut AppState) {
    drive_following_outputs(rig, state, Message::Palette(PaletteMessage::Opened));
    assert_eq!(crate::state::layer::top_layer(state), Some(Layer::Palette));
    assert_eq!(
        state.window_focus_mode,
        Some(WindowFocusMode::Mouse),
        "sanity: with nothing on the page ever really focused, the palette itself must \
         resolve Mouse mode"
    );
}

fn palette_index_for(state: &mut AppState, payload: &str) -> usize {
    crate::state::palette::update_results(state);
    state
        .palette
        .results
        .iter()
        .position(|e| e.payload == payload)
        .unwrap_or_else(|| panic!("sanity: \"{payload}\" must be a real palette result here"))
}

/// **The defect, reproduced through the real message chain.** Seen live
/// (the handoff's own §1): open the palette by keyboard, choose "Get latest
/// safely" by a real Enter press on the search field — never a click — and
/// the plan that opens must land on its own entry, in `Keyboard` mode, the
/// same as if a direct shortcut had opened it. Before this handoff's fix,
/// `EntryClicked`/`EntrySubmitted` were the same message and carried no
/// such information, so a command dispatched from the palette fell back to
/// the ordinary `tab_anchor` path for whatever window it opened next — this
/// test's own point is only reachable because `open_palette_by_keyboard`
/// establishes real page focus on the palette button first; see the
/// `palette_entry_clicked_by_mouse_...` test below for why that alone is
/// not enough to prove this fix does anything (it isn't — read on).
#[test]
fn palette_opens_get_latest_safely_by_keyboard_focuses_its_entry() {
    let (mut state, _id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    open_palette_by_keyboard(&mut rig, &mut state);
    let idx = palette_index_for(&mut state, "action.pull_selected");
    assert!(
        state.palette.results[idx].disabled_reason_key.is_none(),
        "sanity: \"Get latest safely\" must be enabled here"
    );

    drive_following_outputs(
        &mut rig,
        &mut state,
        Message::Palette(PaletteMessage::EntrySubmitted(idx)),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest),
        "sanity: the plan must actually be open here"
    );
    assert!(
        matches!(
            state.sync.phase,
            crate::state::sync::SyncPhase::AwaitingConfirm(_)
        ),
        "sanity: the plan's build is synchronous from existing status, so it must already be \
         showing"
    );
    assert_eq!(
        state.window_focus_mode,
        Some(WindowFocusMode::Keyboard),
        "RFC-075 D3: a window opened from the keyboard, however many messages that took, must \
         be in Keyboard mode"
    );
    let entry = crate::view::overlays::smart_pull_entry_id(&state);
    assert!(entry.is_some(), "sanity: this phase must name a real entry");
    assert_eq!(
        focused_id(&mut rig, &state),
        entry,
        "focus must land on the window's own entry, not nowhere"
    );
}

/// **The real proof this fix does something**: with the palette opened by a
/// genuine mouse click (`open_palette_by_click` — nothing on the page is
/// ever really focused), choosing "Get latest safely" by a real Enter press
/// on the search field must *still* focus the plan's own entry in Keyboard
/// mode — there is no stale page focus left over from a prior Tab
/// navigation to carry it through this time, so only this handoff's own
/// `Message::KeyboardDispatch` wrapper can be doing it. Without the fix,
/// this is exactly the defect: nothing on the page was ever really focused,
/// `tab_anchor` finds nothing, and the plan opens with no ring anywhere.
#[test]
fn palette_opened_by_click_still_focuses_the_entry_when_the_result_is_chosen_by_keyboard() {
    let (mut state, _id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    open_palette_by_click(&mut rig, &mut state);
    let idx = palette_index_for(&mut state, "action.pull_selected");

    drive_following_outputs(
        &mut rig,
        &mut state,
        Message::Palette(PaletteMessage::EntrySubmitted(idx)),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest)
    );
    assert_eq!(
        state.window_focus_mode,
        Some(WindowFocusMode::Keyboard),
        "RFC-075 D3: chosen by a real Enter press on the search field, this must be Keyboard \
         mode even though nothing on the page itself was ever really focused"
    );
    let entry = crate::view::overlays::smart_pull_entry_id(&state);
    assert_eq!(focused_id(&mut rig, &state), entry);
}

/// A command chosen from the palette by a real **mouse click**
/// (`EntryClicked`, not `EntrySubmitted`) must leave the window it opens to
/// the ordinary `tab_anchor` path, same as before this handoff — with
/// nothing on the page ever really focused (`open_palette_by_click`), that
/// resolves `Mouse`.
#[test]
fn palette_entry_clicked_by_mouse_does_not_force_keyboard_mode() {
    let (mut state, _id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    open_palette_by_click(&mut rig, &mut state);
    let idx = palette_index_for(&mut state, "action.pull_selected");

    drive_following_outputs(
        &mut rig,
        &mut state,
        Message::Palette(PaletteMessage::EntryClicked(idx)),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest)
    );
    assert_eq!(
        state.window_focus_mode,
        Some(WindowFocusMode::Mouse),
        "a click on a palette result must not force Keyboard mode on the window it opens"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        None,
        "sanity: Mouse mode focuses nothing, same as every other mouse-opened window"
    );
}

/// A keyboard-chosen command that opens **no window at all** ("Select
/// all") must not affect a *later, unrelated* window — the keyboard/mouse
/// distinction travels wrapped inside `Message::KeyboardDispatch` with the
/// one command it actually concerns (its own doc comment), so there is no
/// shared, longer-lived flag a prior command could leave set for a later
/// one to pick up by mistake. Starts from `open_palette_by_click` so the
/// page itself never holds real focus on anything, isolating this from the
/// page-history confound documented at the top of this file.
#[test]
fn a_keyboard_command_that_opens_no_window_does_not_affect_a_later_one() {
    let (mut state, id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    open_palette_by_click(&mut rig, &mut state);
    let idx = palette_index_for(&mut state, "action.select_all");

    drive_following_outputs(
        &mut rig,
        &mut state,
        Message::Palette(PaletteMessage::EntrySubmitted(idx)),
    );
    assert_eq!(
        crate::state::layer::top_layer(&state),
        None,
        "sanity: \"Select all\" opens no window"
    );

    // An unrelated window, opened the ordinary way a mouse click would
    // (RFC-121: a click leaves nothing focused) — `RowPullRequested` is
    // never dispatched from the palette, so nothing above could affect it.
    drive_following_outputs(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::RowPullRequested(id)),
    );
    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest)
    );
    assert_eq!(
        state.window_focus_mode,
        Some(WindowFocusMode::Mouse),
        "the earlier, window-less keyboard command must not mark this unrelated window as \
         keyboard-opened"
    );
}

/// The same fix, for a *different* window-opening command than "Get latest
/// safely" — "Create workspace" (`action.workspace_create`) — confirming
/// this is not special-cased to Sync/`BulkPullRequested` but applies
/// through the one shared `dispatch_palette_entry`/`settle_layer_focus`
/// path every palette command goes through.
#[test]
fn palette_opens_create_workspace_by_keyboard_focuses_its_entry() {
    let mut state = AppState::new(AppConfig::default());
    let mut rig = Rig::new(SIZE);

    open_palette_by_click(&mut rig, &mut state);
    let idx = palette_index_for(&mut state, "action.workspace_create");

    drive_following_outputs(
        &mut rig,
        &mut state,
        Message::Palette(PaletteMessage::EntrySubmitted(idx)),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::WorkspaceCreate)
    );
    assert_eq!(
        state.window_focus_mode,
        Some(WindowFocusMode::Keyboard),
        "RFC-075 D3: every command the palette dispatches goes through the same fix, not just \
         Get latest safely"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::workspace_manager::name()),
        "focus must land on the dialog's own name field"
    );
}
