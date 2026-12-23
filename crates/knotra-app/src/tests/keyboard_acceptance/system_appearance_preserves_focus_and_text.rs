//! RFC-087 handoff "Same as system" §4/R4: "With a window open and text
//! typed, a new answer leaves focus and text as they were." D5 says the
//! same: "A change in the system changes the colors only. Focus, scroll
//! position, an open window, typed text and a running operation are
//! untouched."
//!
//! The Add Project dialog's own name field is the fixture: a real window,
//! a real Tab stop, a real text field whose typed value lives in
//! `AppState` (`AddProjectDialog::name`), reached the same way
//! `stage3_tab_and_confinement.rs`'s own `add_project_step2_tab_sequence_
//! wraps` already reaches it.

use super::{Rig, SIZE, drive, drive_new_messages, focused_id, type_text};
use crate::config::AppConfig;
use crate::message::{Message, ShortcutMessage, WorkspaceMessage};
use crate::state::AppState;
use crate::view::ids;

fn tab_to(rig: &mut Rig, state: &mut AppState, target: &iced::widget::Id) -> bool {
    for _ in 0..40 {
        drive(rig, state, Message::Shortcut(ShortcutMessage::FocusNext));
        if focused_id(rig, state) == Some(target.clone()) {
            return true;
        }
    }
    false
}

fn open_name_project_step(rig: &mut Rig, state: &mut AppState) {
    let project_dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(project_dir.path().join(".git")).expect("create .git marker");

    drive(
        rig,
        state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    drive(
        rig,
        state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            project_dir.path().display().to_string(),
        )),
    );
    drive(
        rig,
        state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );
    // Keep `project_dir` alive for the duration of the dialog — dropping
    // it would remove the `.git` marker, irrelevant once `NameProject` is
    // reached but an easy source of flakiness if anything here
    // re-validated the path.
    std::mem::forget(project_dir);
}

/// RFC-087 D3/D5: a system appearance change, with the Add Project
/// dialog open, the name field really focused (Tab, not a hand-set
/// field) and real text typed into it, changes `state.theme`'s tokens
/// only — focus stays on the name field and its typed text is
/// unchanged.
#[test]
fn system_appearance_change_leaves_focus_and_typed_text_as_they_were() {
    let mut state = AppState::new(AppConfig::default());
    let mut rig = Rig::new(SIZE);

    open_name_project_step(&mut rig, &mut state);
    assert!(
        tab_to(&mut rig, &mut state, &ids::add_project::name()),
        "sanity: the name field must be reachable by Tab"
    );

    let before = rig.messages().len();
    type_text(&mut rig, &state, "My Project");
    drive_new_messages(&mut rig, &mut state, before);

    let typed_name = state
        .add_project_dialog
        .as_ref()
        .expect("dialog open")
        .name
        .clone();
    assert_eq!(typed_name, "My Project", "sanity: the text really landed");
    let focus_before = focused_id(&mut rig, &state);
    assert_eq!(
        focus_before,
        Some(ids::add_project::name()),
        "sanity: real focus is still on the name field after typing"
    );

    // RFC-087 D1: this test is about D5's own "colors only" rule, which
    // only has something to show when the drawn theme actually follows
    // the system — set directly, the same way other tests in this crate
    // set a field no dispatched message currently reaches, rather than a
    // second, unrelated `ThemeChanged` round trip.
    state.config.theme = knotra_ui::ThemeChoice::System;

    drive(
        &mut rig,
        &mut state,
        Message::SystemAppearanceChanged(
            snora::system::SystemAppearance::default().with_scheme(snora::design::Scheme::Dark),
        ),
    );

    assert_eq!(
        state.theme.tokens,
        knotra_ui::KnotraTheme::dark().tokens,
        "sanity: the system answer actually changed the drawn theme"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        focus_before,
        "a system appearance change must not move focus"
    );
    assert_eq!(
        state
            .add_project_dialog
            .as_ref()
            .expect("dialog still open")
            .name,
        typed_name,
        "a system appearance change must not touch typed text"
    );
}
