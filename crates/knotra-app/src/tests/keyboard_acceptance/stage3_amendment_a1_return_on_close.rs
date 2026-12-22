//! RFC-075 stage 3, Amendment A1/A2: focus-return-on-close acceptance tests.

use super::{Rig, SIZE, drive, drive_following_outputs, focused_id, key};
use crate::config::AppConfig;
use crate::message::{
    DetailPanelMessage, Message, PaletteMessage, ShortcutMessage, SyncMessage, WorkspaceMessage,
};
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

/// The most recently published message — every step below drives a
/// real key press immediately before reading this, so there is
/// exactly one new entry to read (`rig.messages()` itself never
/// clears across calls in this harness, unlike the live app).
fn last_message(rig: &Rig) -> Message {
    rig.messages()
        .last()
        .cloned()
        .expect("the key press must have published a message")
}

fn two_workspaces() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    state.all_workspaces = vec![Workspace::new("Main"), Workspace::new("Second")];
    state.active_workspace_idx = 0;
    state.workspace = state.all_workspaces.first().cloned();
    state
}

/// Opens the workspace switcher by Enter, then "Add workspace" by
/// Enter inside it — the real key path for both, start to finish. The
/// menu's own real prior focus (the switcher button) resolves Keyboard
/// mode (Amendment A1 §2); `WorkspaceCreate` then replaces the menu
/// outright (`CreateWorkspaceDialogOpened`'s own handler clears
/// `switcher_open`, per `state/layer.rs`'s own doc comment), inheriting
/// that mode unchanged, so its own entry is focused with no second
/// resolution step needed.
fn open_create_workspace_dialog(rig: &mut Rig, state: &mut AppState) {
    assert!(
        tab_to(rig, state, &ids::shell::workspace_switcher()),
        "sanity: Tab must reach the switcher"
    );
    key(rig, state, Named::Enter);
    let opened = last_message(rig);
    assert!(matches!(
        opened,
        Message::Workspace(WorkspaceMessage::SwitcherToggled)
    ));
    drive(rig, state, opened);
    drive(
        rig,
        state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );
    assert_eq!(
        crate::state::layer::top_layer(state),
        Some(Layer::WorkspaceMenu)
    );

    assert!(tab_to(rig, state, &ids::switcher::add_workspace()));
    key(rig, state, Named::Enter);
    let add = last_message(rig);
    assert!(matches!(
        add,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceDialogOpened)
    ));
    drive(rig, state, add);
    assert_eq!(
        crate::state::layer::top_layer(state),
        Some(Layer::WorkspaceCreate)
    );
    assert_eq!(
        focused_id(rig, state),
        Some(ids::workspace_manager::name()),
        "WorkspaceCreate must inherit the menu's own Keyboard mode and focus its own entry"
    );
}

/// §3 row 1: closed three real ways — Escape, the dialog's own Close
/// id, its own Cancel id. `workspace_manager.rs` confirms Close and
/// Cancel both publish the textually identical `CreateWorkspaceCancelled`
/// message, so one test exercising all three real closing controls (each
/// against a freshly reopened chain) stands in for three, per the
/// handoff's own note. Every time, focus must return to the switcher —
/// the control that opened the very first window of the chain, frozen
/// in the page's own `FollowsId` memory the whole time (never the
/// menu's own entry, never `WorkspaceCreate`'s).
#[test]
fn add_workspace_closed_three_ways_returns_focus_to_the_switcher() {
    // Escape.
    let mut state = two_workspaces();
    let mut rig = Rig::new(SIZE);
    open_create_workspace_dialog(&mut rig, &mut state);
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::Close),
    );
    assert_eq!(crate::state::layer::top_layer(&state), None);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::workspace_switcher()),
        "Escape must return focus to the switcher"
    );

    // The dialog's own Close id.
    let mut state = two_workspaces();
    let mut rig = Rig::new(SIZE);
    open_create_workspace_dialog(&mut rig, &mut state);
    assert!(tab_to(
        &mut rig,
        &mut state,
        &ids::workspace_manager::close()
    ));
    key(&mut rig, &state, Named::Enter);
    let closed = last_message(&rig);
    assert!(matches!(
        closed,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceCancelled)
    ));
    drive(&mut rig, &mut state, closed);
    assert_eq!(crate::state::layer::top_layer(&state), None);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::workspace_switcher()),
        "the dialog's own Close must return focus to the switcher"
    );

    // The dialog's own Cancel id.
    let mut state = two_workspaces();
    let mut rig = Rig::new(SIZE);
    open_create_workspace_dialog(&mut rig, &mut state);
    assert!(tab_to(
        &mut rig,
        &mut state,
        &ids::workspace_manager::cancel()
    ));
    key(&mut rig, &state, Named::Enter);
    let cancelled = last_message(&rig);
    assert!(matches!(
        cancelled,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceCancelled)
    ));
    drive(&mut rig, &mut state, cancelled);
    assert_eq!(crate::state::layer::top_layer(&state), None);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::workspace_switcher()),
        "the dialog's own Cancel must return focus to the switcher"
    );
}

/// Both projects' own folders are marked missing — RFC-073 A8 handoff
/// D21 moved "no status entry at all" to its own calm `Loading` tier
/// (no row action), so a genuine `NeedsHelp` cause is needed for both
/// to keep "two needs help projects" literally true, with a real
/// `.action` id on each row for the tests that tab to it.
fn two_needs_help_projects() -> (AppState, ProjectId, ProjectId) {
    let mut state = AppState::new(AppConfig::default());
    let alpha = Project::new("Alpha", "/tmp");
    let beta = Project::new("Beta", "/tmp");
    let (alpha_id, beta_id) = (alpha.id.clone(), beta.id.clone());
    state.workspace = Some(Workspace {
        projects: vec![alpha, beta],
        ..Workspace::new("Main")
    });
    state.missing_projects.insert(alpha_id.clone());
    state.missing_projects.insert(beta_id.clone());
    state.load_phase = crate::state::LoadPhase::Ready;
    (state, alpha_id, beta_id)
}

/// Opens Beta's detail panel, then its own Remove, by two real Enter
/// presses — `DetailPanelMessage::Opened` and `WorkspaceMessage::
/// RemoveProjectRequested`, exactly as a keyboard-only reader would
/// produce them. Asserts the confirm dialog's own entry, Keep, is
/// focused on open (row 2's own first half).
///
/// **No hand-sent `WindowFocusModeResolved` here any more**: the detail
/// panel is not a `Layer` (`settle_layer_focus` never sees it opening, so
/// nothing about `window_focus_mode` is actually settled by that message —
/// the hand-send used to be vestigial, left over from
/// `open_create_workspace_dialog`'s own pattern without noticing this
/// helper's window hasn't opened yet at that point). RFC-075 handoff "Get
/// latest opens with focus" Amendment A1 §1 makes that vestigial write load
/// -bearing in the wrong way: once `RemoveProjectRequested` actually opens
/// `Layer::RemoveProject`, `Message::WindowFocusModeResolved`'s own handler
/// only focuses the entry on the transition *into* `Keyboard` — a mode
/// already `Keyboard` beforehand (even for an unrelated reason) now reads
/// as "the reader already moved focus with Tab/an arrow since," and is
/// left alone. `drive_following_outputs` instead lets the real race this
/// window's own opening runs settle for itself, through the genuine
/// `tab_anchor` round trip (real, since Beta's row really was tabbed to
/// and really held focus) — the same real chain `stage3_get_latest_opens_
/// with_focus.rs`'s own module doc warns hand-sending this message can
/// mask.
fn open_remove_confirm_for_beta(rig: &mut Rig, state: &mut AppState, beta_id: &ProjectId) {
    assert!(tab_to(rig, state, &ids::row::name(beta_id)));
    key(rig, state, Named::Enter);
    let opened = last_message(rig);
    match &opened {
        Message::DetailPanel(DetailPanelMessage::Opened(id)) => assert_eq!(id, beta_id),
        other => panic!("expected DetailPanel(Opened(Beta)), got {other:?}"),
    }
    drive(rig, state, opened);

    assert!(tab_to(rig, state, &ids::detail_panel::remove()));
    key(rig, state, Named::Enter);
    let requested = last_message(rig);
    match &requested {
        Message::Workspace(WorkspaceMessage::RemoveProjectRequested(id)) => {
            assert_eq!(id, beta_id)
        }
        other => panic!("expected RemoveProjectRequested(Beta), got {other:?}"),
    }
    drive_following_outputs(rig, state, requested);
    assert_eq!(
        crate::state::layer::top_layer(state),
        Some(Layer::RemoveProject)
    );
    assert_eq!(
        focused_id(rig, state),
        Some(ids::remove_project::keep()),
        "opening the confirm dialog via a real key must focus its own entry, Keep"
    );
}

/// §3 row 2: closed by "Keep" returns focus to the panel's own
/// Remove — the control that opened the confirm dialog.
#[test]
fn remove_project_keep_returns_focus_to_the_panels_remove() {
    let (mut state, _alpha_id, beta_id) = two_needs_help_projects();
    let mut rig = Rig::new(SIZE);
    open_remove_confirm_for_beta(&mut rig, &mut state, &beta_id);

    assert!(tab_to(&mut rig, &mut state, &ids::remove_project::keep()));
    key(&mut rig, &state, Named::Enter);
    let kept = last_message(&rig);
    assert!(matches!(
        kept,
        Message::Workspace(WorkspaceMessage::RemoveProjectCancelled)
    ));
    drive(&mut rig, &mut state, kept);

    assert_eq!(
        crate::state::layer::top_layer(&state),
        None,
        "sanity: Keep must close the confirm dialog"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::detail_panel::remove()),
        "closing by Keep must return focus to the panel's own Remove"
    );
}

/// §3 row 3 (Amendment A2 §1): confirmed instead —
/// Beta's own row, and the whole detail panel (its `view()` bails once
/// the project it names is gone), both vanish from the page's own
/// tracked order in one step. A1's own rule says the fallback lands on
/// "its neighbour, the next survivor in the old order" — Alpha's own
/// row action.
///
/// **Replaces `remove_project_confirmed_lands_on_nothing_a_found_bug_
/// not_the_neighbour`** (a characterization test pinning a bug this
/// amendment fixes — a test must never assert a known defect as
/// correct). The bug: `detail_panel::fetch()` sat in `view.rs`'s
/// page-wide `reserved` list *unconditionally*, so `knotra_ui::widget::
/// keyed::merge_reserved` reinstated it into the tracked order even
/// with the whole panel gone — an id nothing in the real tree answers
/// to, which `belongs_on`'s own backward search then found and stopped
/// on, one step before reaching Alpha's own row. Fixed two ways,
/// together: `view.rs` now names `detail_panel::fetch()` in `reserved`
/// only while the panel is actually open (so it is never reinstated at
/// all once the panel is gone), and `merge_reserved` itself now
/// reinstates only the *remembered focused* id, never any other
/// `reserved` id on its behalf, so an irrelevant reserved id can never
/// stand in as someone else's false "still there" neighbour.
#[test]
fn remove_project_confirmed_lands_on_alphas_row_its_neighbour() {
    let (mut state, alpha_id, beta_id) = two_needs_help_projects();
    let mut rig = Rig::new(SIZE);
    open_remove_confirm_for_beta(&mut rig, &mut state, &beta_id);

    assert!(tab_to(&mut rig, &mut state, &ids::remove_project::remove()));
    key(&mut rig, &state, Named::Enter);
    let confirmed = last_message(&rig);
    match &confirmed {
        Message::Workspace(WorkspaceMessage::RemoveProjectConfirmed(id)) => {
            assert_eq!(id, &beta_id)
        }
        other => panic!("expected RemoveProjectConfirmed(Beta), got {other:?}"),
    }
    drive(&mut rig, &mut state, confirmed);

    assert!(
        state
            .workspace
            .as_ref()
            .unwrap()
            .projects
            .iter()
            .all(|p| p.id != beta_id),
        "sanity: Beta must really be gone"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::action(&alpha_id)),
        "A1's own rule: focus falls to the neighbour, Alpha's own row — never to nothing, \
         and never to a reinstated id (detail_panel::fetch()) nothing in the real tree \
         answers to"
    );
}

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
    // The one project is clean, so its section is `AllSet` —
    // collapsed by default (`AppConfig::default`), which excludes it
    // from `visible_project_ids`/`selection_summary` entirely (its
    // *section* being collapsed, not the project itself, per
    // `dashboard.rs::build_dashboard_display`'s own `ordered_
    // selectable_ids` filter). Expanded here so "Get latest safely"
    // is a real, enabled Tab stop/palette result, same as a reader
    // who has looked at that section would see.
    state.config.dashboard_all_set_collapsed = false;
    (state, id)
}

/// §3 row 4: the palette, opened by Enter, dispatching "Get latest
/// safely" (`action.pull_selected`, real results from `palette::
/// update_results`, not a hand-built fixture) — the window the
/// command opens replaces the palette outright (the "(Some(_),
/// Some(layer))" branch, inheriting the palette's own Keyboard mode).
/// Cancel then closes the whole chain in one step; focus must return
/// to the page control that opened the palette, not to anything about
/// the palette or Get latest safely themselves.
#[test]
fn palette_opens_get_latest_safely_cancel_returns_to_the_palette_opener() {
    let (mut state, _id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::shell::palette()));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    assert!(matches!(opened, Message::Palette(PaletteMessage::Opened)));
    drive(&mut rig, &mut state, opened);
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );
    assert_eq!(crate::state::layer::top_layer(&state), Some(Layer::Palette));

    crate::state::palette::update_results(&mut state);
    let idx = state
        .palette
        .results
        .iter()
        .position(|e| e.payload == "action.pull_selected")
        .expect("sanity: \"Get latest safely\" must be a real palette result here");
    assert!(
        state.palette.results[idx].disabled_reason_key.is_none(),
        "sanity: \"Get latest safely\" must be enabled here"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Palette(PaletteMessage::EntrySubmitted(idx)),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::BulkPullRequested),
    );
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
        Some(ids::smart_pull::cancel()),
        "sanity: opening Get latest safely through the palette, in Keyboard mode, must \
         focus its own entry"
    );

    drive(&mut rig, &mut state, Message::Sync(SyncMessage::Cancelled));
    assert_eq!(crate::state::layer::top_layer(&state), None);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::palette()),
        "closing the whole chain must return focus to the control that opened the palette"
    );
}

/// §3 row 5: any window opened by a click (nothing given real focus
/// first, RFC-121), then closed, leaves nothing focused — never a
/// ring that was never earned.
#[test]
fn window_opened_by_a_click_then_closed_leaves_nothing_focused() {
    let (mut state, _id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::BulkPullRequested),
    );
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Mouse),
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
        None,
        "sanity: a click-opened window must start with nothing focused"
    );

    drive(&mut rig, &mut state, Message::Sync(SyncMessage::Cancelled));
    assert_eq!(crate::state::layer::top_layer(&state), None);
    assert_eq!(
        focused_id(&mut rig, &state),
        None,
        "closing a window that was never in Keyboard mode must leave nothing focused"
    );
}

/// RFC-076 stage 3 §0 row 2 ("RFC-075's failures were
/// never in the primitives... only a walk through the real list
/// shows", proven here for the one window stage 2 left untested):
/// Add project's search, opened through the palette (its only real
/// opener once the workspace is not empty — this fixture needs an
/// existing project for its own "already-added" row), advanced to a
/// populated list, then closed three real ways once that list has
/// been shown — Escape, the dialog's own Close id, its own Cancel id.
/// `add_project_modal.rs` confirms Close and Cancel both publish the
/// textually identical `AddProjectCancelled` message, so one test
/// exercising all three real closing controls (each against a freshly
/// reopened chain) stands in for three, the same shape `add_workspace_
/// closed_three_ways_returns_focus_to_the_switcher` already
/// established. Every time, focus must return to the palette's own
/// shell button — the control that opened the very first window of
/// the chain — never anywhere inside the dialog or the palette itself.
#[test]
fn add_project_search_closed_three_ways_after_its_list_is_shown_returns_focus_to_the_palette() {
    // Escape.
    let (mut state, mut rig, _root) = add_project_search_shown_via_palette();
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::Close),
    );
    assert_eq!(crate::state::layer::top_layer(&state), None);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::palette()),
        "Escape must return focus to the palette, once the list has been shown"
    );

    // The dialog's own Close id.
    let (mut state, mut rig, _root) = add_project_search_shown_via_palette();
    assert!(tab_to(&mut rig, &mut state, &ids::add_project::close()));
    key(&mut rig, &state, Named::Enter);
    let closed = last_message(&rig);
    assert!(matches!(
        closed,
        Message::Workspace(WorkspaceMessage::AddProjectCancelled)
    ));
    drive(&mut rig, &mut state, closed);
    assert_eq!(crate::state::layer::top_layer(&state), None);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::palette()),
        "the dialog's own Close must return focus to the palette, once the list has been \
         shown"
    );

    // The dialog's own Cancel id.
    let (mut state, mut rig, _root) = add_project_search_shown_via_palette();
    assert!(tab_to(&mut rig, &mut state, &ids::add_project::cancel()));
    key(&mut rig, &state, Named::Enter);
    let cancelled = last_message(&rig);
    assert!(matches!(
        cancelled,
        Message::Workspace(WorkspaceMessage::AddProjectCancelled)
    ));
    drive(&mut rig, &mut state, cancelled);
    assert_eq!(crate::state::layer::top_layer(&state), None);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::palette()),
        "the dialog's own Cancel must return focus to the palette, once the list has been \
         shown"
    );
}

/// Opens Add project through the palette (its own real entry,
/// `action.add_project`, always enabled), against a fixture with one
/// existing project (`gamma`, for the search's own "already-added"
/// row), types the fixture's own root, advances to the search, and
/// dispatches the real scan's own result as the exact completion
/// message the background task would produce — the same fixture
/// shape `stage3_tab_and_confinement`'s own `add_project_search_
/// fixture` uses, duplicated here rather than shared, matching this
/// file's own established per-module style (`tab_to`/`last_message`
/// are already duplicated the same way, module to module).
fn add_project_search_shown_via_palette() -> (AppState, Rig, tempfile::TempDir) {
    let mut state = AppState::new(AppConfig::default());
    state.load_phase = crate::state::LoadPhase::Ready;

    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    std::fs::create_dir_all(&root).expect("create root");
    for name in ["alpha", "gamma"] {
        std::fs::create_dir_all(root.join(name)).expect("create project dir");
        std::fs::create_dir(root.join(name).join(".git")).expect("create .git marker");
    }

    state.workspace = Some(Workspace {
        projects: vec![Project::new(
            "gamma",
            root.join("gamma").display().to_string(),
        )],
        ..Workspace::new("Main")
    });

    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::shell::palette()));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    assert!(matches!(opened, Message::Palette(PaletteMessage::Opened)));
    drive(&mut rig, &mut state, opened);
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );
    crate::state::palette::update_results(&mut state);
    let idx = state
        .palette
        .results
        .iter()
        .position(|e| e.payload == "action.add_project")
        .expect("sanity: Add project must be a real palette result here");
    drive(
        &mut rig,
        &mut state,
        Message::Palette(PaletteMessage::EntrySubmitted(idx)),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );
    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::AddProject),
        "sanity: the palette's own entry must open Add project"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            root.display().to_string(),
        )),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );

    let generation = match &state.add_project_dialog.as_ref().expect("dialog open").step {
        crate::state::AddProjectStep::Search(search) => search.generation,
        other => panic!("expected the Search step, got {other:?}"),
    };
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let result = knotra_vcs::scan::scan_for_projects(
        &root,
        knotra_vcs::scan::ScanLimits::default(),
        &cancelled,
        |_| {},
    );
    drive(
        &mut rig,
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchCompleted(
            generation, result,
        )),
    );

    (state, rig, tmp)
}
