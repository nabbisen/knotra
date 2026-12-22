use super::{Rig, SIZE, drive, focused_id, key};
use crate::config::AppConfig;
use crate::message::{Message, PaletteMessage};
use crate::state::{AppState, PaletteEntry, PaletteEntryKind};
use crate::view::ids;
use iced::keyboard::key::Named;
use knotra_vcs::model::status::ContextCandidate;
use knotra_vcs::model::status::ContextTarget;

fn entry(label: &str, disabled: bool) -> PaletteEntry {
    PaletteEntry {
        kind: PaletteEntryKind::Action,
        label: label.to_owned(),
        payload: label.to_owned(),
        disabled_reason_key: disabled.then_some("palette.disabled.unavailable"),
    }
}

/// RFC-075 stage 3: ↓ from nothing goes to the first enabled row; the disabled
/// middle row is skipped entirely, never landed on by ↓ or ↑; ↓ past
/// the last wraps to the first; ↑ at (or before) the first returns
/// to "nothing" (the field), not past it to the last.
#[test]
fn palette_highlight_wraps_and_skips_disabled() {
    let mut state = AppState::new(AppConfig::default());
    state.palette.results = vec![
        entry("First", false),
        entry("Disabled", true),
        entry("Last", false),
    ];

    crate::state::palette::move_highlight(&mut state, true);
    assert_eq!(
        state.palette.highlighted,
        Some(0),
        "↓ from nothing: the first enabled row"
    );

    crate::state::palette::move_highlight(&mut state, true);
    assert_eq!(
        state.palette.highlighted,
        Some(2),
        "↓ again: the disabled middle row (index 1) must be skipped, landing on \"Last\""
    );

    crate::state::palette::move_highlight(&mut state, true);
    assert_eq!(
        state.palette.highlighted,
        Some(0),
        "↓ past the last wraps to the first"
    );

    crate::state::palette::move_highlight(&mut state, false);
    assert_eq!(
        state.palette.highlighted, None,
        "↑ at the first returns to nothing (the field), not past it to the last"
    );

    crate::state::palette::move_highlight(&mut state, false);
    assert_eq!(
        state.palette.highlighted, None,
        "↑ on (before) the first stays at nothing"
    );
}

/// Same shape, "Find work area"'s own candidates — `is_current` is
/// this list's own "never the entry/never landed on" row (the
/// active branch has nothing to switch to).
#[test]
fn find_work_area_highlight_wraps_and_skips_the_current_branch() {
    let mut ops = crate::state::context::ContextOpsState::default();
    let candidate = |label: &str, is_current: bool| ContextCandidate {
        label: label.to_owned(),
        target: ContextTarget::GitLocalBranch {
            name: label.to_owned(),
        },
        is_current,
    };
    ops.phase = crate::state::context::ContextPhase::BrowsingList {
        project_id: knotra_vcs::ProjectId::new(),
        list: knotra_vcs::model::status::ContextList {
            candidates: vec![
                candidate("main", true),
                candidate("feature-a", false),
                candidate("feature-b", false),
            ],
            ..Default::default()
        },
        search: String::new(),
    };

    ops.move_highlight(true);
    assert_eq!(
        ops.highlighted,
        Some(1),
        "↓ from nothing must skip \"main\" (the current branch, index 0) and land on \
         \"feature-a\""
    );
    ops.move_highlight(true);
    assert_eq!(ops.highlighted, Some(2));
    ops.move_highlight(true);
    assert_eq!(
        ops.highlighted,
        Some(1),
        "↓ past the last wraps to the first enabled"
    );
    ops.move_highlight(false);
    assert_eq!(
        ops.highlighted, None,
        "↑ at the first enabled returns to nothing"
    );
}

/// Clicking (or activating) a disabled result shows its own reason
/// rather than dispatching anything — RFC-075 stage 3's own "disabled skipped
/// with reason" for the half of the rule `move_highlight` alone
/// cannot cover (it never lands the cursor there at all; this is
/// what happens if it is activated some other way, e.g. a stale
/// index).
#[test]
fn disabled_palette_entry_shows_its_reason_not_a_dispatch() {
    let mut state = AppState::new(AppConfig::default());
    state.palette.open = true;
    state.palette.results = vec![entry("Disabled", true)];

    let task = crate::app::update(
        &mut state,
        Message::Palette(PaletteMessage::EntryClicked(0)),
    );
    drop(task);

    assert_eq!(
        state.palette.notice_key,
        Some("palette.disabled.unavailable")
    );
    assert!(
        state.palette.open,
        "a disabled entry must not close the palette the way a real dispatch would"
    );
}

/// RFC-075 stage 3: typing into the palette's own field reaches it character for
/// character, Space included — real widget behaviour, so this goes
/// through `Rig`/`drive` rather than calling `update` by hand.
#[test]
fn typing_with_a_space_reaches_the_palette_field() {
    let mut state = AppState::new(AppConfig::default());
    state.workspace = Some(knotra_vcs::Workspace {
        projects: vec![knotra_vcs::Project::new("Alpha", "/tmp")],
        ..knotra_vcs::Workspace::new("Main")
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Palette(PaletteMessage::Opened),
    );
    // Reached by real Tab presses, from wherever focus happens to be
    // once the window is open — this test is about what typing does
    // once the field holds real focus, not about how it got there
    // (the palette's own open-time auto-focus is a separate concern,
    // not relied on here).
    for _ in 0..10 {
        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(crate::message::ShortcutMessage::FocusNext),
        );
        if focused_id(&mut rig, &state) == Some(ids::palette::query()) {
            break;
        }
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::palette::query()),
        "sanity: Tab must be able to reach the palette's own query field"
    );

    let mut ui = super::rebuild(&mut rig, &state);
    let events: Vec<_> = iced_test::simulator::typewrite("a b").collect();
    let _ = ui.update(
        &events,
        rig.cursor,
        &mut rig.renderer,
        &mut super::clipboard::Null,
        &mut rig.messages,
    );
    super::redraw(&mut rig, &mut ui);
    rig.cache = ui.into_cache();

    let query_changes: Vec<&String> = rig
        .messages()
        .iter()
        .filter_map(|m| match m {
            Message::Palette(PaletteMessage::QueryChanged(q)) => Some(q),
            _ => None,
        })
        .collect();
    assert_eq!(
        query_changes.last(),
        Some(&&"a b".to_owned()),
        "typing \"a b\" (with a Space) while the field holds real focus must reach it \
         character for character, including the space; got {:?}",
        rig.messages()
    );
}

/// RFC-075 stage 3: Enter runs whichever result is highlighted (the text field's
/// own `on_submit_maybe`), not just whatever is first. Two real,
/// distinguishable `Project` entries (clicking one opens *that*
/// project's detail panel, unambiguously telling which one ran) —
/// highlight the second, press real Enter while the field holds real
/// focus, and confirm the second (not the first) opened.
#[test]
fn enter_runs_the_highlighted_palette_entry() {
    let alpha = knotra_vcs::Project::new("Alpha", "/tmp/alpha");
    let beta = knotra_vcs::Project::new("Beta", "/tmp/beta");
    let (alpha_id, beta_id) = (alpha.id.clone(), beta.id.clone());
    let mut workspace = knotra_vcs::Workspace::new("Demo");
    workspace.projects.push(alpha);
    workspace.projects.push(beta);

    let mut state = AppState::new(AppConfig::default());
    state.all_workspaces = vec![workspace];
    state.active_workspace_idx = 0;
    state.workspace = state.all_workspaces.first().cloned();
    state.load_phase = crate::state::LoadPhase::Ready;
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Palette(PaletteMessage::Opened),
    );
    for _ in 0..10 {
        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(crate::message::ShortcutMessage::FocusNext),
        );
        if focused_id(&mut rig, &state) == Some(ids::palette::query()) {
            break;
        }
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::palette::query()),
        "sanity: Tab must be able to reach the palette's own query field"
    );
    state.palette.results = vec![
        PaletteEntry {
            kind: PaletteEntryKind::Project,
            label: "Alpha".to_owned(),
            payload: alpha_id.to_string(),
            disabled_reason_key: None,
        },
        PaletteEntry {
            kind: PaletteEntryKind::Project,
            label: "Beta".to_owned(),
            payload: beta_id.to_string(),
            disabled_reason_key: None,
        },
    ];
    state.palette.highlighted = Some(1);

    key(&mut rig, &state, Named::Enter);
    assert!(
        matches!(
            rig.messages(),
            [Message::Palette(PaletteMessage::EntrySubmitted(1))]
        ),
        "Enter on the field, with index 1 highlighted, must publish EntrySubmitted(1) — \
         not EntrySubmitted(0), EntryClicked, or nothing; got {:?}",
        rig.messages()
    );

    let published = rig.messages()[0].clone();
    drive(&mut rig, &mut state, published);
    // `EntrySubmitted`'s own handler (`app/misc.rs::handle_palette`)
    // closes the palette and returns `Task::done(DetailPanelMessage::
    // Opened(..))` as its *output* — `drive()` only ever applies a
    // task's `Action::Widget` operations (see its own doc comment),
    // so that chained message needs its own, separate `drive()` call,
    // the same shape `BulkPullRequested`→`SmartPullPlanRequested`
    // needs elsewhere in this file.
    drive(
        &mut rig,
        &mut state,
        Message::DetailPanel(crate::message::DetailPanelMessage::Opened(beta_id.clone())),
    );

    assert_eq!(
        state.detail_panel.open_project_id,
        Some(beta_id),
        "Enter must run the *highlighted* entry (Beta, index 1) — not the first"
    );
}
