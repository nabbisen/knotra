use super::{Rig, SIZE, drive, focused_id, key};
use crate::config::AppConfig;
use crate::message::{KeyboardMessage, Message, ShortcutMessage, WorkspaceMessage};
use crate::state::AppState;
use crate::view::ids;
use iced::keyboard::key::Named;
use knotra_vcs::Workspace;

fn base_state() -> AppState {
    AppState::new(AppConfig::default())
}

fn tab(rig: &mut Rig, state: &mut AppState) {
    drive(rig, state, Message::Shortcut(ShortcutMessage::FocusNext));
}
fn shift_tab(rig: &mut Rig, state: &mut AppState) {
    drive(
        rig,
        state,
        Message::Shortcut(ShortcutMessage::FocusPrevious),
    );
}

/// Asserts that, from whatever is focused right now, `expected.len()`
/// Tab presses visit exactly `expected`, in order, wrapping from the
/// last back to the first — and that the same number of Shift+Tab
/// presses from the first wraps to the last. This is RFC-075 stage 3's own
/// "by id, wrapping both ways" for one phase.
fn assert_tab_sequence_wraps(rig: &mut Rig, state: &mut AppState, expected: &[iced::widget::Id]) {
    // Sync to the sequence's own first control first — a window's own
    // entry mechanism (RFC-075 handoff §3) may already have moved
    // real focus there (or anywhere else inside the window) before
    // this helper's first Tab, so starting the per-item walk cold
    // from "whatever is focused right now" would be off by however
    // many stops the entry mechanism already covered.
    for _ in 0..expected.len() * 2 {
        if focused_id(rig, state) == Some(expected[0].clone()) {
            break;
        }
        tab(rig, state);
    }
    assert_eq!(
        focused_id(rig, state),
        Some(expected[0].clone()),
        "sanity: Tab must be able to reach {:?}",
        expected[0]
    );
    for want in &expected[1..] {
        tab(rig, state);
        assert_eq!(
            focused_id(rig, state),
            Some(want.clone()),
            "expected {want:?}"
        );
    }
    tab(rig, state);
    assert_eq!(
        focused_id(rig, state),
        Some(expected[0].clone()),
        "Tab past the last control must wrap to the first"
    );
    shift_tab(rig, state);
    assert_eq!(
        focused_id(rig, state),
        Some(expected.last().unwrap().clone()),
        "Shift+Tab before the first control must wrap to the last"
    );
}

/// The shortcuts sheet — one of the handoff's own three "drawn in
/// knotra's own outer stack" windows (§2), confirmed stale in this
/// stage's own report: RFC-075 Amendment A2 already moved it into
/// `AppLayout::dialog`'s own slot, the same one every other window
/// uses, so `snora::Inert` already makes the page beneath it inert —
/// there is no special case to design around, only this to prove.
/// Its own one control, "Close", wraps to itself.
#[test]
fn shortcuts_sheet_tab_wraps_to_itself_and_never_reaches_the_page() {
    let mut state = base_state();
    state.workspace = Some(knotra_vcs::Project::new("Alpha", "/tmp")).map(|p| Workspace {
        projects: vec![p],
        ..Workspace::new("Main")
    });
    state.keyboard.cheat_sheet_open = true;
    let mut rig = Rig::new(SIZE);

    tab(&mut rig, &mut state);
    assert_eq!(focused_id(&mut rig, &state), Some(ids::shortcuts::close()));
    tab(&mut rig, &mut state);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shortcuts::close()),
        "Tab past the sheet's one control must wrap to itself, never reach the page"
    );
}

/// The command palette — another of the three. Close, the query
/// field, then (with no results) wraps back to Close.
#[test]
fn palette_tab_stays_inside_with_no_results() {
    let mut state = base_state();
    state.palette.open = true;
    let mut rig = Rig::new(SIZE);

    tab(&mut rig, &mut state);
    assert_eq!(focused_id(&mut rig, &state), Some(ids::palette::close()));
    tab(&mut rig, &mut state);
    assert_eq!(focused_id(&mut rig, &state), Some(ids::palette::query()));
    tab(&mut rig, &mut state);
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::palette::close()),
        "with no results, Tab past the query field must wrap to Close, never reach the page"
    );
}

/// Add project — the third. Step 1: Close, the folder field, Browse,
/// Cancel ("Next" is disabled with an empty path, RFC-075 D4 b, so it is
/// skipped). Opened through the real message
/// (`WorkspaceMessage::AddProjectDialogOpened`), not by hand-setting
/// `state.add_project_dialog`.
#[test]
fn add_project_step1_tab_sequence_wraps_and_never_reaches_the_page() {
    let mut state = base_state();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    assert_tab_sequence_wraps(
        &mut rig,
        &mut state,
        &[
            ids::add_project::close(),
            ids::add_project::path(),
            ids::add_project::browse(),
            ids::add_project::cancel(),
        ],
    );
}

/// Step 2, reached via the real `AddProjectNextStep` message once a
/// path is typed: Close, the name field, Back ("Add" is disabled with
/// an empty name).
///
/// RFC-076 stage 2 D1: `AddProjectNextStep` now checks whether the
/// typed path is a project (`knotra_vcs::scan::project_kind_at`)
/// before advancing — a path with no `.git`/`.jj` goes to the search
/// instead (its own test, elsewhere). This fixture used `/tmp`
/// (a real but non-project folder) before that change, which this
/// test's own update would now route to the search; a real project
/// folder, built under `tempfile::tempdir()`, keeps this test
/// exercising Step 2 as it always has.
#[test]
fn add_project_step2_tab_sequence_wraps() {
    let mut state = base_state();
    let mut rig = Rig::new(SIZE);

    let project_dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(project_dir.path().join(".git")).expect("create .git marker");

    drive(
        &mut rig,
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            project_dir.path().display().to_string(),
        )),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );
    assert_tab_sequence_wraps(
        &mut rig,
        &mut state,
        &[
            ids::add_project::close(),
            ids::add_project::name(),
            ids::add_project::back(),
        ],
    );
}

/// Step 2 onward, when the typed path is not a project: the search's
/// own list, once it has found something, reached through the real
/// `AddProjectNextStep` → search path. `drive()` never applies a
/// `Task`'s own `Action::Output` (this file's own doc comment), so the
/// real search's own completion is built the same way `tests.rs`'s
/// `search_finds_three_one_already_added_one_unreadable` already does
/// — `knotra_vcs::scan::scan_for_projects` run directly against a real
/// fixture, its result dispatched by hand as the exact
/// `AddProjectSearchCompleted` message the background task would
/// eventually have produced.
///
/// Close, All, each found row's own tick (newly found rows start
/// ticked, RFC-076 D1), "Add projects (n)", Back, Cancel — the already-added
/// row has no tick and is never a Tab stop, proven by its absence from
/// this sequence rather than asserted separately: `assert_tab_sequence_
/// wraps` already fails if Tab stops anywhere not named.
#[test]
fn add_project_search_tab_sequence_wraps_over_a_populated_list() {
    let (mut state, mut rig, _root) = add_project_search_fixture();

    // RFC-033 Amendment A1: "Back" is another action, on the left;
    // Cancel and the one Primary ("Add projects") sit together on
    // the footer's right, Cancel first — so Back now precedes
    // Cancel, and Cancel precedes Add, in reading order.
    assert_tab_sequence_wraps(
        &mut rig,
        &mut state,
        &[
            ids::add_project::close(),
            ids::add_project::all(),
            ids::add_project::search_tick(std::path::Path::new("alpha")),
            ids::add_project::search_tick(std::path::Path::new("beta")),
            ids::add_project::back(),
            ids::add_project::cancel(),
            ids::add_project::search_add(),
        ],
    );
}

/// The same list, with nothing ticked: "Add projects (0)" is disabled
/// with a reason (`plain.disabled.choose_one`), the same shape RFC-075 D4 b's
/// own "Next"/"Confirm" already have with an empty path/name —
/// `workspace_create_tab_sequence_skips_disabled_confirm`, just above,
/// is the proof that this project's own rule for a disabled control
/// with a reason is "excluded from Tab order while disabled", not
/// "reserved": `reserved` (`knotra_ui::widget::keyed`'s own doc
/// comment, RFC-075 Amendment A2 F3) is deliberately narrow — only a control
/// that disables *itself* on its *own* press (so real focus is sitting
/// on it at the exact moment it vanishes from the survey, which would
/// otherwise restart Tab from the very first control on the page).
/// Unticking happens on a tick's own checkbox, never on "Add projects"
/// itself, so focus is never there when it disables — the same shape
/// "Next"/"Confirm" already have, and like them this one simply drops
/// out of the sequence while disabled, with no "stuck" focus to
/// recover from.
#[test]
fn add_project_search_add_is_skipped_from_tab_order_while_nothing_is_ticked() {
    let (mut state, mut rig, _root) = add_project_search_fixture();

    drive(
        &mut rig,
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchAllToggled),
    );

    assert_tab_sequence_wraps(
        &mut rig,
        &mut state,
        &[
            ids::add_project::close(),
            ids::add_project::all(),
            ids::add_project::search_tick(std::path::Path::new("alpha")),
            ids::add_project::search_tick(std::path::Path::new("beta")),
            ids::add_project::back(),
            ids::add_project::cancel(),
        ],
    );
}

/// Builds a real fixture under `tempfile::tempdir()` — `alpha` and
/// `beta`, newly found (both ticked by default), `gamma` already in
/// the workspace — opens Add project through the real message, types
/// the fixture's own root, advances to the search, and dispatches the
/// real scan's own result as the exact completion message the
/// background task would produce. Returns the `TempDir` guard too, so
/// the fixture outlives the caller's own assertions.
fn add_project_search_fixture() -> (AppState, Rig, tempfile::TempDir) {
    let mut state = base_state();
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    std::fs::create_dir_all(&root).expect("create root");
    for name in ["alpha", "beta", "gamma"] {
        std::fs::create_dir_all(root.join(name)).expect("create project dir");
        std::fs::create_dir(root.join(name).join(".git")).expect("create .git marker");
    }

    state.workspace = Some(Workspace {
        projects: vec![knotra_vcs::Project::new(
            "gamma",
            root.join("gamma").display().to_string(),
        )],
        ..Workspace::new("Main")
    });

    let mut rig = Rig::new(SIZE);
    drive(
        &mut rig,
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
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

/// Remove project — a real `AppLayout::dialog`, same slot as every
/// other non-outer-stack window, opened through the real message.
/// Close, Keep, Remove.
#[test]
fn remove_project_tab_sequence_wraps() {
    let mut state = base_state();
    let alpha = knotra_vcs::Project::new("Alpha", "/tmp");
    let alpha_id = alpha.id.clone();
    state.workspace = Some(Workspace {
        projects: vec![alpha],
        ..Workspace::new("Main")
    });
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Workspace(WorkspaceMessage::RemoveProjectRequested(alpha_id)),
    );
    assert_tab_sequence_wraps(
        &mut rig,
        &mut state,
        &[
            ids::remove_project::close(),
            ids::remove_project::keep(),
            ids::remove_project::remove(),
        ],
    );
}

/// Create workspace — a real dialog, opened through
/// `CreateWorkspaceDialogOpened`. Close, the name field, Confirm
/// (disabled while the name is empty, RFC-075 D4 b, so skipped), Cancel.
#[test]
fn workspace_create_tab_sequence_skips_disabled_confirm() {
    let mut state = base_state();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceDialogOpened),
    );
    assert_tab_sequence_wraps(
        &mut rig,
        &mut state,
        &[
            ids::workspace_manager::close(),
            ids::workspace_manager::name(),
            ids::workspace_manager::cancel(),
        ],
    );

    // With a name typed, Confirm becomes a real Tab stop too — after
    // Cancel (RFC-033 Amendment A1: Cancel and the one Primary sit
    // together on the footer's right, Cancel first, so Confirm now
    // follows Cancel in reading order, not the other way round).
    drive(
        &mut rig,
        &mut state,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceNameChanged(
            "Lab".to_owned(),
        )),
    );
    assert_tab_sequence_wraps(
        &mut rig,
        &mut state,
        &[
            ids::workspace_manager::close(),
            ids::workspace_manager::name(),
            ids::workspace_manager::cancel(),
            ids::workspace_manager::confirm(),
        ],
    );
}

/// Row 2's own explicit case: with the shortcuts sheet open, a
/// shortcut that *would* act on the page beneath it while no window
/// is open (`Ctrl+T`/`Ctrl+K`) does nothing to the sheet's
/// own confinement, and Tab itself never leaves the sheet — checked
/// directly by pressing the real key through the `Simulator`, not
/// only through `Message::Shortcut` dispatch, since it is the engine
/// (`snora::Inert`/the real keyboard event path), not `app.rs`, that
/// must refuse to let it through.
#[test]
fn enter_on_shortcuts_sheet_close_presses_it_once_not_the_page() {
    let mut state = base_state();
    state.keyboard.cheat_sheet_open = true;
    let mut rig = Rig::new(SIZE);

    tab(&mut rig, &mut state);
    assert_eq!(focused_id(&mut rig, &state), Some(ids::shortcuts::close()));

    key(&mut rig, &state, Named::Enter);
    assert!(
        matches!(
            rig.messages(),
            [Message::KeyEvent(KeyboardMessage::CheatSheetToggled)]
        ),
        "Enter on the sheet's own Close must press it once, and nothing on the \
         page beneath it"
    );
}
