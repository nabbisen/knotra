use super::*;
use crate::config::AppConfig;
use crate::state::AppState;
use knotra_vcs::{
    ConflictStatus, Project, ProjectStatus, RemoteStatus, RepositoryIdentity, SmartPullDisposition,
    VcsKind, WorkingTreeStatus, Workspace, WorkspaceStatus,
};

/// One project, with or without updates available, nothing else set.
fn state_with_one_project(behind: bool) -> AppState {
    let mut state = AppState::new(AppConfig::default());
    let project = Project::new("api-gateway", "/tmp");
    let id = project.id.clone();
    state.workspace = Some(Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    });
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![ProjectStatus {
            project_id: id,
            identity: RepositoryIdentity {
                path: "/tmp".into(),
                vcs_kind: VcsKind::Git,
            },
            context: None,
            remote: RemoteStatus {
                ahead: 0,
                behind: if behind { 2 } else { 0 },
                upstream: Some("origin/main".to_owned()),
            },
            working_tree: WorkingTreeStatus::default(),
            conflict: ConflictStatus::default(),
            refreshed_at: jiff::Timestamp::now(),
            read_error: None,
        }],
        last_refresh: None,
    });
    state
}

/// RFC-074 Stage 2 handoff §4 row 3: "The button's visibility" — shown with one
/// project behind, hidden with none, hidden in selection mode.
#[test]
fn get_latest_button_visible_with_updates_available_not_in_selection_mode() {
    let state = state_with_one_project(true);
    assert!(get_latest_button_visible(&state));
}

#[test]
fn get_latest_button_hidden_with_no_project_behind() {
    let state = state_with_one_project(false);
    assert!(!get_latest_button_visible(&state));
}

#[test]
fn get_latest_button_hidden_in_selection_mode_even_with_updates_available() {
    let mut state = state_with_one_project(true);
    state.selection_mode = true;
    assert!(!get_latest_button_visible(&state));
}

/// RFC-033 Amendment A2 D5: hidden while the active filter matches no
/// project, even though one really is "Behind" — `status_filter_count`
/// alone does not read the search filter, so this is the case D5 exists
/// to close.
#[test]
fn get_latest_button_hidden_when_filter_matches_nothing() {
    let mut state = state_with_one_project(true);
    state.apply_filter(crate::message::FilterMessage::SearchChanged(
        "no such project".to_owned(),
    ));
    assert!(
        state.dashboard_display().sections.is_empty(),
        "sanity: the filter matches nothing"
    );
    assert!(!get_latest_button_visible(&state));
}

/// RFC-033 Amendment A2 D5: "It returns as soon as a project is shown" —
/// clearing the filter that hid it above brings it straight back.
#[test]
fn get_latest_button_returns_once_the_filter_matches_again() {
    let mut state = state_with_one_project(true);
    state.apply_filter(crate::message::FilterMessage::SearchChanged(
        "no such project".to_owned(),
    ));
    assert!(!get_latest_button_visible(&state));

    state.apply_filter(crate::message::FilterMessage::SearchChanged(String::new()));
    assert!(get_latest_button_visible(&state));
}

/// RFC-033 Amendment A2 D4: "The toolbar's Select is hidden while
/// selection mode is on." — `select_button_visible` itself, the
/// predicate both `view_standard_toolbar` and `view_compact_toolbar`
/// gate the control on.
#[test]
fn select_button_hidden_in_selection_mode() {
    let mut state = state_with_one_project(false);
    assert!(
        select_button_visible(&state),
        "sanity: visible outside selection mode, with a project to select"
    );
    state.selection_mode = true;
    assert!(!select_button_visible(&state));
}

/// RFC-074 Stage 2 handoff §4 row 4/§1: the button and the palette's own "Get latest
/// safely" (with nothing selected) dispatch the identical message —
/// `app/sync.rs`'s `BulkPullRequested` handler is a pure function of
/// `state`, so the same message from either path builds the same plan.
/// Proven by driving the real click through the real view, not by
/// reading `toolbar_get_latest`'s own private `on_press` field.
#[test]
fn get_latest_button_click_dispatches_the_same_message_as_the_palette() {
    let mut state = state_with_one_project(true);
    let label = state.t("plain.get_latest").to_owned();
    let size = iced_test::core::Size::new(1280.0, 800.0);
    crate::tests::headless::resize(&mut state, size);

    let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), size);
    ui.click(label.as_str())
        .unwrap_or_else(|e| panic!("the button must be clickable: {e}"));
    let messages: Vec<Message> = ui.into_messages().collect();
    assert_eq!(messages.len(), 1);
    assert!(matches!(
        messages[0],
        Message::Sync(SyncMessage::BulkPullRequested)
    ));

    // The palette's own entry dispatches the exact same message —
    // `state::palette::ACTIONS`' own `action.pull_selected` row,
    // unconditional on selection.
    let mut palette_state = state;
    palette_state.palette.query = "get latest safely".to_owned();
    crate::state::palette::update_results(&mut palette_state);
    let index = palette_state
        .palette
        .results
        .iter()
        .position(|entry| entry.payload == "action.pull_selected")
        .expect("the palette lists \"Get latest safely\" with no selection");
    let dispatched = crate::state::palette::dispatch_entry(&palette_state, index);
    assert!(matches!(
        dispatched,
        crate::state::palette::PaletteDispatch::Dispatched(Message::Sync(
            SyncMessage::BulkPullRequested
        ))
    ));

    // RFC-074 Stage 2 handoff §4 row 4: "the same rows" — driven to the real plan, not
    // just the same message. The project must be covered as selected
    // (`Pull`), not `Excluded`/`Deselected` — the exact shape of a
    // real bug this stage found (`app/sync.rs`'s own `BulkPullRequested`
    // handler, see its own doc comment).
    let _ = crate::app::update(&mut palette_state, messages[0].clone());
    let _ = crate::app::update(
        &mut palette_state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );
    let crate::state::sync::SyncPhase::AwaitingConfirm(plan) = &palette_state.sync.phase else {
        panic!("expected a reviewed plan");
    };
    assert_eq!(plan.entries.len(), 1);
    assert_eq!(plan.entries[0].disposition, SmartPullDisposition::Pull);
    assert_eq!(plan.entries[0].skip_reason, None);
}

/// RFC-074 Stage 2 handoff §4 row 5: unavailable while busy — the button is still
/// drawn (so it stays a stable Tab stop, not a vanishing one), but a
/// click publishes nothing.
#[test]
fn get_latest_button_click_does_nothing_while_busy() {
    let mut state = state_with_one_project(true);
    state
        .operation_interlock
        .try_acquire(crate::state::OperationOwner::BulkFetch)
        .expect("sanity: the interlock must be free to acquire");
    assert!(get_latest_button_visible(&state), "still drawn while busy");

    let label = state.t("plain.get_latest").to_owned();
    let size = iced_test::core::Size::new(1280.0, 800.0);
    crate::tests::headless::resize(&mut state, size);
    let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), size);
    let _ = ui.click(label.as_str());
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(
        messages.is_empty(),
        "a disabled control must not publish a message on click"
    );
}
