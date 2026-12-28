//! RFC-075 "an open list can be used" Amendment A3 §2: the whole-card
//! sweep that replaces the predecessor's own "two points beside each
//! short item" click test and its message-count-based wheel test — see
//! each test's own doc comment below for exactly what the predecessor
//! missed and why.

use super::super::{
    Rig, SIZE, click_at, find_open_card_bounds, find_text_bounds, scroll_at, scroll_translations,
};
use super::{ListCase, dashboard_state_with_a_project, list_cases, open_list, tmp_paths};
use crate::config::AppConfig;
use crate::message::Message;
use crate::state::{AppState, LoadPhase};
use iced_test::core::{Point, Rectangle, Size};
use knotra_vcs::{
    ConflictStatus, Project, ProjectStatus, RemoteStatus, RepositoryIdentity, VcsKind,
    WorkingTreeStatus, Workspace, WorkspaceStatus,
};

/// RFC-075 "an open list can be used" Amendment A3 §2: Group and Sort's
/// own open card leaks only when a real control sits in the page beneath
/// its own empty area — [`dashboard_state_with_a_project`]'s single
/// `NeedsHelp` row leaves nothing there. Adds a second, `AllSet`-tier
/// project (a clean [`ProjectStatus`], same shape `view/dashboard/
/// tests.rs::clean_status` already uses) with its own section expanded
/// (`dashboard_all_set_collapsed = false`), directly under the toolbar
/// where Group/Sort's own card opens, so a leaked click or scroll there is
/// actually observable instead of silently passing on empty page
/// background. `pub(super)`: [`super::list_cases`]'s own table names this
/// function directly in its `grid_build` field for Group and Sort.
pub(super) fn dashboard_state_with_a_project_and_all_set_section() -> (AppState, tempfile::TempDir)
{
    let (mut state, tmp) = dashboard_state_with_a_project();
    let all_set = Project::new("Clean", "/tmp");
    let all_set_id = all_set.id.clone();
    if let Some(ws) = state.workspace.as_mut() {
        ws.projects.push(all_set);
    }
    state.all_workspaces = vec![
        state
            .workspace
            .clone()
            .expect("dashboard_state_with_a_project always sets a workspace"),
    ];
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![ProjectStatus {
            project_id: all_set_id,
            identity: RepositoryIdentity {
                path: "/tmp".into(),
                vcs_kind: VcsKind::Git,
            },
            context: None,
            remote: RemoteStatus::default(),
            working_tree: WorkingTreeStatus::default(),
            conflict: ConflictStatus::default(),
            refreshed_at: jiff::Timestamp::now(),
            read_error: None,
        }],
        last_refresh: None,
    });
    state.config.dashboard_all_set_collapsed = false;
    (state, tmp)
}

/// RFC-075 Amendment A3 §2's own positive control (see
/// [`a_wheel_scroll_over_the_open_cards_own_empty_area_does_not_move_the_page`]):
/// a page long enough that a real wheel scroll, with nothing open, really
/// does change a scrollable's own translation — proves the measurement
/// itself can fail before trusting it to say the fix holds.
fn dashboard_state_with_many_projects() -> (AppState, tempfile::TempDir) {
    let (paths, tmp) = tmp_paths();
    let mut state = AppState::new_with_paths(AppConfig::default(), paths);
    let mut ws = Workspace::new("Main");
    ws.projects = (0..40)
        .map(|i| Project::new(format!("needs-help-{i:02}"), "/tmp"))
        .collect();
    state.workspace = Some(ws.clone());
    state.all_workspaces = vec![ws];
    state.load_phase = LoadPhase::Ready;
    (state, tmp)
}

/// The smallest rectangle containing every one of `rects`.
fn union_rect(rects: &[Rectangle]) -> Rectangle {
    let x0 = rects.iter().map(|r| r.x).fold(f32::INFINITY, f32::min);
    let y0 = rects.iter().map(|r| r.y).fold(f32::INFINITY, f32::min);
    let x1 = rects
        .iter()
        .map(|r| r.x + r.width)
        .fold(f32::NEG_INFINITY, f32::max);
    let y1 = rects
        .iter()
        .map(|r| r.y + r.height)
        .fold(f32::NEG_INFINITY, f32::max);
    Rectangle::new(Point::new(x0, y0), Size::new(x1 - x0, y1 - y0))
}

/// RFC-075 "an open list can be used" Amendment A3 §2: the predecessor of
/// this test only tried two points beside each short item, found by a
/// `GAP_MARGIN`/`GAP_FRACS` heuristic — the handoff's own denser probe (a
/// 6px grid over the *whole* card, all ten lists, two window sizes) found
/// 86 points that leaked without the fix where that heuristic found none
/// to try at all: it caught Theme (Settings) alone, missing Log size and
/// Simultaneous reads outright, and never probed the vertical gaps
/// between rows (where "the watch delay" leaked in the handoff's own
/// grid). This replaces it: every 6px point in the open card's own real,
/// measured bounds ([`find_open_card_bounds`] — the card
/// `snora_interaction::menu_anchor::Dropdown` is actually laid out to,
/// not a guess from item text), at every window size the handoff's own
/// probe used.
///
/// **Allows, rather than forbids, a message**: a point squarely on a real
/// item's own text is inside the card too, and must still choose it —
/// this sweep's job is "never a *different* control's message," which
/// [`is_cases_own_message`] checks directly, not "never any message at
/// all" the way the predecessor test did (true only for the gap, never
/// for an item).
const GRID_STEP: f32 = 6.0;

/// RFC-075 Amendment A3 §2: the handoff's own two probed window sizes.
/// `SIZE` (1100×900) is this file's own default; the open card's shape —
/// and so which of its own points sit past a short item's own text —
/// differs at the other.
const GRID_WINDOW_SIZES: [Size; 2] = [
    SIZE,
    Size {
        width: 1280.0,
        height: 720.0,
    },
];

/// Every message `case`'s own open/close/choice set can ever publish —
/// [`run_dense_grid_case`]'s own pass/fail line: a point on the open
/// card, anywhere, may publish one of these (an item click chooses it, a
/// point on empty ground publishes nothing), never a different control's.
fn is_cases_own_message(case: &ListCase, msg: &Message) -> bool {
    (case.is_open_message)(msg)
        || (case.is_closed_message)(msg)
        || (0..case.items.len()).any(|i| (case.is_choice_message)(msg, i))
}

/// Never calls [`drive`] on anything the grid itself clicks: the list's
/// own open/closed state lives in `state.*_select_open` (a controlled
/// prop, set once by [`open_list`]'s own `drive` call before this runs),
/// not in any `select`'s internal widget state — so leaving a later
/// grid point's own choice message undriven does not close the card out
/// from under the rest of the sweep, confirmed directly: every point in
/// one case's own sweep opens, navigates, and chooses against the exact
/// same still-open card.
fn run_dense_grid_case(case: &ListCase, size: Size) {
    let (mut state, _tmp) = (case.grid_build.unwrap_or(case.build))();
    let mut rig = Rig::new(size);
    open_list(&mut rig, &mut state, case);

    let item_bounds: Vec<Rectangle> = case
        .items
        .iter()
        .map(|label| find_text_bounds(&mut rig, &state, label))
        .collect();
    let items_union = union_rect(&item_bounds);
    let card = find_open_card_bounds(&mut rig, &state, items_union);

    let cols = ((card.width / GRID_STEP).ceil() as usize).max(1);
    let rows = ((card.height / GRID_STEP).ceil() as usize).max(1);
    // `Rectangle::contains` (confirmed by reading it directly) is
    // exclusive on the right and bottom edge (`point.x < self.x +
    // self.width`) — a probe point exactly on `card`'s own right or
    // bottom edge is, by that same convention, already outside it, not a
    // leak if a real control immediately beyond the edge answers it.
    // `- 0.5` keeps the last row/column a half pixel inside instead.
    let max_x = card.x + card.width - 0.5;
    let max_y = card.y + card.height - 0.5;

    for row in 0..=rows {
        let y = (card.y + row as f32 * GRID_STEP).min(max_y);
        for col in 0..=cols {
            let x = (card.x + col as f32 * GRID_STEP).min(max_x);
            let point = Point::new(x, y);

            let before = rig.messages().len();
            click_at(&mut rig, &state, point);
            for msg in &rig.messages()[before..] {
                assert!(
                    is_cases_own_message(case, msg),
                    "{}: {size:?}: a click at {point:?}, inside the open card \
                     {card:?}, must only ever publish {}'s own messages, got \
                     {msg:?}",
                    case.name,
                    case.name,
                );
            }
        }
    }
}

#[test]
fn a_dense_grid_of_clicks_over_the_whole_open_card_only_ever_publishes_its_own_messages() {
    for case in list_cases() {
        for &size in &GRID_WINDOW_SIZES {
            run_dense_grid_case(&case, size);
        }
    }
}

/// RFC-075 Amendment A3 §2: the predecessor of this test asserted on
/// published message count, which can never fail — scrolling publishes
/// no `Message` in this app, fixed or not (confirmed directly: it
/// passed identically without the fix). This reads what a user would
/// actually see move instead: every `scrollable`'s own translation
/// (`scroll_translations` — a widget's own reported *position* can never
/// move when a page scrolls, since `operate()` never adjusts a child's
/// layout for an ancestor scrollable's translation; confirmed by reading
/// `iced_widget::scrollable::operate` directly). First, with nothing
/// open, that a real wheel scroll over a page long enough to need one
/// really does change some translation ([`dashboard_state_with_many_
/// projects`] — the positive control that proves this measurement can
/// fail at all, before trusting it to say the fix holds) — then, for
/// every real list, that the identical event over its own open card
/// changes no translation anywhere, the one thing a leaked scroll would
/// actually show.
#[test]
fn a_wheel_scroll_over_the_open_cards_own_empty_area_does_not_move_the_page() {
    let (state, _tmp) = dashboard_state_with_many_projects();
    let mut rig = Rig::new(SIZE);
    let before = scroll_translations(&mut rig, &state);
    scroll_at(
        &mut rig,
        &state,
        Point::new(SIZE.width / 2.0, SIZE.height / 2.0),
    );
    let after = scroll_translations(&mut rig, &state);
    assert_ne!(
        before, after,
        "sanity check: a wheel scroll over a page long enough to scroll, with \
         nothing open, must change some scrollable's own translation -- if \
         this fails, the measurement technique below is broken, not \
         necessarily the fix"
    );

    for case in list_cases() {
        let (mut state, _tmp) = (case.grid_build.unwrap_or(case.build))();
        let mut rig = Rig::new(SIZE);
        open_list(&mut rig, &mut state, &case);

        let item_bounds: Vec<Rectangle> = case
            .items
            .iter()
            .map(|label| find_text_bounds(&mut rig, &state, label))
            .collect();
        let items_union = union_rect(&item_bounds);
        let card = find_open_card_bounds(&mut rig, &state, items_union);

        // Past the widest item's own text, same probe shape the dense
        // grid already proves is never on real ground — a wheel event
        // here must move nothing, item or gap alike (`NoLeakOverlay`'s
        // own fix withholds the base tree's cursor for *any* non-`None`
        // overlay interaction, not only `Idle`, so a real item's own
        // `Pointer`/etc. is covered too — no gap is needed to prove this).
        let point = Point::new(card.x + card.width - 2.0, card.y + card.height / 2.0);

        let before = scroll_translations(&mut rig, &state);
        scroll_at(&mut rig, &state, point);
        let after = scroll_translations(&mut rig, &state);

        assert_eq!(
            before, after,
            "{}: a wheel scroll over the open card's own empty area must not \
             change any scrollable's own translation",
            case.name
        );
    }
}
