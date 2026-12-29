use std::collections::HashMap;

use iced::widget::Id;
use iced_test::core::{Rectangle, Size};

use crate::config::AppConfig;
use crate::state::{AppState, SettingsSelect};

pub(crate) struct Scene {
    pub(crate) name: String,
    pub(crate) build: Box<dyn Fn() -> AppState>,
    pub(super) ids: Vec<Id>,
}

/// RFC-033 Amendment A1's own search-text filter, applied to a dashboard
/// with real projects, so that two of three (named so the filter's
/// substring match keeps exactly those two) are visible and selected,
/// and the third is selected but filtered out — `hidden_count_line`'s own
/// reachable cause, never a selection the view could not otherwise reach.
pub(super) fn dashboard_selection_scene() -> AppState {
    use crate::state::{LatestOpState, RetryAvailability, RetryUnavailableReason};
    use knotra_vcs::model::operation::{
        OperationKind, OperationLog, OperationResult, ProjectOperationOutcome,
        ProjectOperationResult,
    };
    use knotra_vcs::model::status::{RemoteStatus, RepositoryIdentity, VcsKind};
    use knotra_vcs::{Project, ProjectStatus, Workspace, WorkspaceStatus};

    let mut state = AppState::new(AppConfig::default());

    let keep1 = Project::new("Keep Alpha", "/tmp");
    let keep2 = Project::new("Keep Beta", "/tmp");
    let hide3 = Project::new("Hide Gamma", "/tmp");
    let (keep1_id, keep2_id, hide3_id) = (keep1.id.clone(), keep2.id.clone(), hide3.id.clone());

    let mut workspace = Workspace::new("Main");
    workspace.projects = vec![keep1, keep2, hide3];
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);

    let status_for = |id: knotra_vcs::ProjectId| ProjectStatus {
        project_id: id,
        identity: RepositoryIdentity {
            path: "/tmp".into(),
            vcs_kind: VcsKind::Git,
        },
        context: None,
        remote: RemoteStatus::default(),
        working_tree: Default::default(),
        conflict: Default::default(),
        refreshed_at: jiff::Timestamp::now(),
        read_error: None,
    };
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![
            status_for(keep1_id.clone()),
            status_for(keep2_id.clone()),
            status_for(hide3_id.clone()),
        ],
        last_refresh: Some(jiff::Timestamp::now()),
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    state.config.dashboard_in_progress_collapsed = false;
    state.config.dashboard_all_set_collapsed = false;

    // Keep1/Keep2 visible and selected; Hide3 selected but filtered out —
    // `hidden_count_line` shows.
    state.filter.search_text = "Keep".to_owned();
    state.selection.selected_ids.insert(keep1_id.clone());
    state.selection.selected_ids.insert(keep2_id.clone());
    state.selection.selected_ids.insert(hide3_id);
    state.selection_mode = true;

    // Neither visible selected project is fetchable, and neither has an
    // upstream — "check for updates: none fetchable" and "get latest: no
    // upstream" both show. Two visible selected (not one) — "change work
    // area: choose one" shows too. All three contextual reasons at once,
    // plus the hidden-count line above: every selection-bar reason this
    // state can show at the same time.
    state.missing_projects.insert(keep1_id);
    state.missing_projects.insert(keep2_id);

    state.activity.latest = LatestOpState::Completed {
        log: OperationLog {
            result: OperationResult {
                operation_id: knotra_vcs::OperationId::new(),
                kind: OperationKind::SmartPull,
                started_at: jiff::Timestamp::now(),
                finished_at: jiff::Timestamp::now(),
                per_project: vec![ProjectOperationResult {
                    project_id: knotra_vcs::ProjectId::new(),
                    project_name: None,
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: Vec::new(),
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: Some(1),
                    error_message: Some("failed".to_owned()),
                }],
                rollback_attempted: false,
                rollback_succeeded: None,
            },
            recovery_hints: Vec::new(),
        },
        retry: RetryAvailability::Unavailable(RetryUnavailableReason::NoEligibleTargets),
    };

    state
}

/// A real search with no match at all — `no_matches`'s own reachable
/// cause (never a dashboard with projects but no filter, which would
/// never reach this branch at all).
pub(super) fn dashboard_no_matches_scene() -> AppState {
    use knotra_vcs::{Project, Workspace};

    let mut state = AppState::new(AppConfig::default());
    let mut workspace = Workspace::new("Main");
    workspace.projects = vec![Project::new("Anything", "/tmp")];
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = crate::state::LoadPhase::Ready;
    state.filter.search_text = "zzz-matches-nothing".to_owned();

    state
}

/// `dashboard_no_matches_scene` above, with its one project selected and
/// (by the filter) hidden, in selection mode — RFC-033 Amendment A10 §2's own point 2/4
/// scene, and RFC-073 A8 handoff Amendment A2 §3c's new squeeze-guard scene: an empty block
/// still drawn, now with the selection bar beside it.
pub(super) fn dashboard_no_matches_selection_scene() -> AppState {
    let mut state = dashboard_no_matches_scene();
    let project_id = state.workspace.as_ref().expect("built just above").projects[0]
        .id
        .clone();
    state.selection.selected_ids.insert(project_id);
    state.selection_mode = true;
    state
}

/// RFC-033 Amendment A11 §2: a workspace with zero
/// projects — `empty_workspace`'s own reachable cause, the second of the
/// four empty blocks `check_empty_block_position` exercises (the first,
/// `dashboard_no_matches_scene` above, is `no_matches`'s own cause).
fn dashboard_empty_workspace_scene() -> AppState {
    use knotra_vcs::Workspace;

    let mut state = AppState::new(AppConfig::default());
    let workspace = Workspace::new("Main");
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = crate::state::LoadPhase::Ready;

    state
}

/// RFC-033 Amendment A1 §1's own exact test requirement: "a workspace name
/// of 60 letters" — [`scenes`] runs every scene at both locales already, so
/// one 60-letter name here stands in for "in both languages" too (it is
/// free user text, never translated; `shell.rs`'s own name budget is a
/// real renderer measurement of the name's own glyphs, not an estimate
/// that could differ by interface language — RFC-033 Amendment A2 §1).
/// One workspace: the plain-text branch — `text` itself carries no
/// `.id()` in iced 0.14, so `shell.rs` wraps it in a `container` instead
/// (`ids::shell::workspace_name`) purely so this guard's own named-id
/// check has something to find.
fn shell_long_workspace_name_single_scene() -> AppState {
    use knotra_vcs::Workspace;

    let mut state = AppState::new(AppConfig::default());
    let workspace = Workspace::new("a".repeat(60));
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = crate::state::LoadPhase::Ready;

    state
}

/// As [`shell_long_workspace_name_single_scene`], with a second workspace
/// so the name renders as `shell.rs`'s own button variant instead — this
/// guard's own [`Scene::ids`] names [`crate::view::ids::shell::workspace_switcher`]
/// directly, on top of `tab_stop_guard.rs`'s generic walk.
fn shell_long_workspace_name_multiple_scene() -> AppState {
    use knotra_vcs::Workspace;

    let mut state = AppState::new(AppConfig::default());
    let workspace = Workspace::new("a".repeat(60));
    let other = Workspace::new("Other");
    state.all_workspaces = vec![workspace.clone(), other];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = crate::state::LoadPhase::Ready;

    state
}

/// RFC-033 Amendment A2 §1's own test matrix: a 60-character workspace
/// name in a script whose glyphs render roughly square, one workspace
/// (the plain-text branch) — the Japanese-side counterpart to
/// [`shell_long_workspace_name_single_scene`]'s 60 Latin `a`s, since the
/// two scripts' own real average glyph widths differ enough that a fixed-
/// budget heuristic tuned for one could still be wrong for the other
/// (exactly the defect this amendment's own measured table found: the old
/// heuristic picked its budget from the *interface*'s language, not the
/// *name*'s own rendered glyphs).
fn shell_long_japanese_workspace_name_scene() -> AppState {
    use knotra_vcs::Workspace;

    let mut state = AppState::new(AppConfig::default());
    let workspace = Workspace::new("あ".repeat(60));
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = crate::state::LoadPhase::Ready;

    state
}

/// RFC-033 Amendment A2 §1's own measured table, row 3: 60 `W`s (a wide
/// Latin glyph, not `a`'s narrower one), two workspaces — the table's own
/// case that found the old fixed-budget heuristic squeezing `shell.
/// settings` to 3px wide at 800×600/150%, not merely cutting the name
/// wrong.
fn shell_60_w_workspace_name_multiple_scene() -> AppState {
    use knotra_vcs::Workspace;

    let mut state = AppState::new(AppConfig::default());
    let workspace = Workspace::new("W".repeat(60));
    let other = Workspace::new("Other");
    state.all_workspaces = vec![workspace.clone(), other];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = crate::state::LoadPhase::Ready;

    state
}

/// RFC-033 Amendment A2 §1's own measured table, rows 4-5: an ordinary,
/// real Japanese project name (not a stress-test repeat), two workspaces
/// — the table's own case that found `shell.settings` squeezed to 0px
/// (English interface) or 34px (Japanese interface) wide at
/// 800×600/150%.
fn shell_japanese_long_name_multiple_scene() -> AppState {
    use knotra_vcs::Workspace;

    let mut state = AppState::new(AppConfig::default());
    let workspace = Workspace::new("請求書発行システム一覧");
    let other = Workspace::new("Other");
    state.all_workspaces = vec![workspace.clone(), other];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = crate::state::LoadPhase::Ready;

    state
}

/// RFC-033 Amendment A2 §1's own measured table, rows 1-2: an ordinary
/// name with room to spare at 1280×720 — the table's own case that found
/// the old heuristic cutting it to `customer…`/`custo…` even with about
/// 700px of the header still empty. One workspace (the plain-text
/// branch): the table names no second workspace for this row, unlike the
/// 60-`W`/Japanese stress rows below it.
fn shell_customer_projects_scene() -> AppState {
    use knotra_vcs::Workspace;

    let mut state = AppState::new(AppConfig::default());
    let workspace = Workspace::new("customer-projects");
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = crate::state::LoadPhase::Ready;

    state
}

/// RFC-033 Amendment A2 §1's own test matrix: "while 'Checking…' is
/// shown" — an ordinary short name, two workspaces (the button variant).
///
/// RFC-033 Amendment A3 rule 1: `shell.rs` no longer reads the status
/// text's own width when budgeting room for the name at all — the two
/// are decided independently now (rules 1-3), so this scene no longer
/// has a narrowest-point gap the way it did under A2's own code (which
/// counted "Refreshing…" as one more sibling competing with the name for
/// the same room, and had no fallback when neither fit). Added to
/// [`scenes`]'s own list under this amendment, where A2 could not add it.
pub(super) fn shell_checking_short_workspace_name_scene() -> AppState {
    use knotra_vcs::Workspace;

    let mut state = AppState::new(AppConfig::default());
    let workspace = Workspace::new("Main");
    let other = Workspace::new("Other");
    state.all_workspaces = vec![workspace.clone(), other];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = crate::state::LoadPhase::Ready;
    state.is_refreshing = true;

    state
}

/// RFC-087 stage 2 §4: the welcome screen's own Theme list, open — the
/// same scene as [`dashboard_empty_workspace_scene`], plus the one state
/// change that opens it (`state.settings_select_open`, the exact field
/// `SettingsMessage::SelectOpenChanged` itself sets — not a second,
/// view-only notion of "open").
///
/// **Deliberately not added to [`scenes`]'s own returned list.** An open
/// select's own menu items carry no stable id of their own across a
/// redraw (`select.rs`'s own module doc; confirmed live: each one comes
/// back as a fresh `Id::unique()` every rebuild) — fine for this guard's
/// own named-id check below (nothing here is looked up by one of those
/// ids), but fatal to `tab_stop_guard.rs`'s walk, which starts cold
/// (nothing focused) and detects a full circle by the *first* stop's id
/// recurring: Tab reaches this scene's already-open menu and keeps
/// finding a never-before-seen id at the same screen position, forever.
/// That is a pre-existing, unrelated quirk of the select widget's own
/// interaction with Tab while open (nothing a real user's Tab-from-
/// nothing walk would ever reach this way either, since reaching an open
/// state at all takes a real ArrowDown on the focused trigger, not Tab) —
/// out of scope for this handoff to fix or paper over, so this scene
/// rides only `no_control_is_drawn_smaller_than_its_natural_size` below,
/// via its own one extra iteration, not the list `tab_stop_guard.rs`
/// shares.
pub(super) fn dashboard_empty_workspace_theme_open_scene() -> AppState {
    let mut state = dashboard_empty_workspace_scene();
    state.settings_select_open = Some(SettingsSelect::Theme);
    state
}

/// RFC-033 Amendment A8 §2's fourth pinned point: selection mode with
/// nothing to report — one project, visible, fetchable, with an
/// upstream, selected alone — so the selection bar draws only its
/// command row and the four actions (no hidden-count line, no group
/// reason, no contextual reason: `count == 1`, not busy, fetchable,
/// has an upstream), and the strip is absent entirely (`recent_change`
/// is `None`, `activity.latest` is its own default `Idle`). Returns the
/// project's own id too, since the pinned-point test checks that the
/// list still shows it as a real row.
pub(super) fn dashboard_selection_no_reasons_scene_with_id() -> (AppState, knotra_vcs::ProjectId) {
    use knotra_vcs::model::status::{RemoteStatus, RepositoryIdentity, VcsKind};
    use knotra_vcs::{Project, ProjectStatus, Workspace, WorkspaceStatus};

    let mut state = AppState::new(AppConfig::default());
    let project = Project::new("Solo", "/tmp");
    let project_id = project.id.clone();

    let mut workspace = Workspace::new("Main");
    workspace.projects = vec![project];
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);

    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![ProjectStatus {
            project_id: project_id.clone(),
            identity: RepositoryIdentity {
                path: "/tmp".into(),
                vcs_kind: VcsKind::Git,
            },
            context: None,
            remote: RemoteStatus {
                ahead: 0,
                behind: 0,
                upstream: Some("origin/main".to_owned()),
            },
            working_tree: Default::default(),
            conflict: Default::default(),
            refreshed_at: jiff::Timestamp::now(),
            read_error: None,
        }],
        last_refresh: Some(jiff::Timestamp::now()),
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    // A clean status (no conflict, no relevant counts, an upstream)
    // classifies `AllSet` — collapsed by default
    // (`AppConfig::default()`'s own `dashboard_all_set_collapsed: true`).
    // Collapsed means not in `visible_project_ids()`, which would make
    // the one selected project count as *hidden* instead of selected —
    // `hidden_count_line` and the busy/choose-one group reason would
    // both show, defeating this scene's own point. Expanded here the
    // same way `dashboard_selection_scene` above already is.
    state.config.dashboard_all_set_collapsed = false;
    state.selection.selected_ids.insert(project_id.clone());
    state.selection_mode = true;

    (state, project_id)
}

fn dashboard_selection_no_reasons_scene() -> AppState {
    dashboard_selection_no_reasons_scene_with_id().0
}

/// RFC-079's own case b (`ConfigRead::Unreadable`), details open — the one
/// state that draws every one of the banner's own actions at once (Show
/// details toggled to "Hide details", Read again, Use default settings,
/// Dismiss).
fn startup_banner_case_b_scene() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    state.config_read = crate::config::ConfigRead::Unreadable("parse error at line 3".to_owned());
    state.startup_banner_details_open = true;
    state
}

pub(crate) fn scenes() -> Vec<Scene> {
    use crate::view::ids;

    let mut scenes = vec![
        Scene {
            name: "dashboard selection mode, every reason, failed check".to_owned(),
            build: Box::new(dashboard_selection_scene),
            ids: vec![
                ids::toolbar::search(),
                ids::toolbar::select_mode(),
                ids::selection_bar::exit(),
                ids::selection_bar::tag(),
            ],
        },
        Scene {
            name: "dashboard, filter applied, no matches".to_owned(),
            build: Box::new(dashboard_no_matches_scene),
            ids: vec![ids::toolbar::search(), ids::toolbar::clear_filters()],
        },
        Scene {
            name: "dashboard, filter applied, no matches, selection mode".to_owned(),
            build: Box::new(dashboard_no_matches_selection_scene),
            ids: vec![
                ids::toolbar::search(),
                ids::toolbar::clear_filters(),
                ids::selection_bar::exit(),
            ],
        },
        Scene {
            name: "dashboard, workspace with no projects".to_owned(),
            build: Box::new(dashboard_empty_workspace_scene),
            ids: vec![ids::empty::add_first_project()],
        },
        Scene {
            name: "dashboard selection mode, no reasons, no strip".to_owned(),
            build: Box::new(dashboard_selection_no_reasons_scene),
            ids: vec![
                ids::toolbar::search(),
                ids::selection_bar::exit(),
                ids::selection_bar::fetch(),
                ids::selection_bar::pull(),
                ids::selection_bar::tag(),
                ids::selection_bar::switch(),
            ],
        },
        Scene {
            name: "startup banner, case b, details open".to_owned(),
            build: Box::new(startup_banner_case_b_scene),
            ids: vec![
                ids::startup_banner::show_details(),
                ids::startup_banner::read_again(),
                ids::startup_banner::use_defaults(),
                ids::startup_banner::dismiss(),
            ],
        },
        Scene {
            name: "shell bar, 60-letter workspace name, one workspace".to_owned(),
            build: Box::new(shell_long_workspace_name_single_scene),
            ids: vec![ids::shell::workspace_name()],
        },
        Scene {
            name: "shell bar, 60-letter workspace name, two workspaces".to_owned(),
            build: Box::new(shell_long_workspace_name_multiple_scene),
            ids: vec![ids::shell::workspace_switcher()],
        },
        Scene {
            name: "shell bar, 60-letter Japanese workspace name, one workspace".to_owned(),
            build: Box::new(shell_long_japanese_workspace_name_scene),
            ids: vec![ids::shell::workspace_name()],
        },
        Scene {
            name: "shell bar, 60 W workspace name, two workspaces".to_owned(),
            build: Box::new(shell_60_w_workspace_name_multiple_scene),
            ids: vec![ids::shell::workspace_switcher()],
        },
        Scene {
            name: "shell bar, Japanese project-list workspace name, two workspaces".to_owned(),
            build: Box::new(shell_japanese_long_name_multiple_scene),
            ids: vec![ids::shell::workspace_switcher()],
        },
        Scene {
            name: "shell bar, customer-projects workspace name, one workspace".to_owned(),
            build: Box::new(shell_customer_projects_scene),
            ids: vec![ids::shell::workspace_name()],
        },
        Scene {
            // `shell.refresh` is left out: while "Refreshing…" shows it is
            // disabled (`on_press == None`), and `ui.find` cannot locate a
            // *disabled* control by its own `Id` at all (`dialog_footer_
            // guard.rs`'s own doc comment already names this `iced_test`
            // constraint) — at any window, including the 3000px "natural"
            // one this guard's own `natural_sizes` renders, so there is
            // nothing for this id to be compared against either way.
            name: "shell bar, refreshing, two workspaces".to_owned(),
            build: Box::new(shell_checking_short_workspace_name_scene),
            ids: vec![
                ids::shell::workspace_switcher(),
                ids::shell::nav_dashboard(),
                ids::shell::nav_history(),
                ids::shell::palette(),
                ids::shell::settings(),
            ],
        },
    ];

    for (name, build, ids) in crate::tests::dialog_footer_guard::cases_for_squeeze_check() {
        scenes.push(Scene {
            name: format!("dialog: {name}"),
            build: Box::new(build),
            ids,
        });
    }

    scenes
}

/// RFC-033 Amendment A7 §3's placement rule, lifted out so
/// `tab_stop_guard.rs`'s own walk checks every stop it finds by the exact
/// same rule this guard already checks its own named controls by: not
/// scrolling, wholly inside the window; scrolling, wholly inside the
/// scrollable's own content bounds (no upper bound on y — the content
/// extends however far it needs to) and still wholly inside the window's
/// own width.
pub(crate) fn fits_in_window_or_scroll(b: Rectangle, scrolling: bool, logical: Size) -> bool {
    b.x >= -0.5
        && b.y >= -0.5
        && b.x + b.width <= logical.width + 0.5
        && (scrolling || b.y + b.height <= logical.height + 0.5)
}

/// Per-locale: a label's own natural width depends on its language, so
/// "natural" only means anything compared against the same language's own
/// render — comparing a Japanese real render against an English natural
/// one is not a squeeze, it is two different strings.
pub(super) fn natural_sizes(scene: &Scene, locale: knotra_ui::i18n::Locale) -> HashMap<Id, Size> {
    let natural = Size::new(3000.0, 3000.0);
    let mut state = (scene.build)();
    state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
    state.width_mode = crate::view::dashboard::WidthMode::from_width(natural.width);
    state.window_width = natural.width;
    state.window_height = natural.height;

    let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), natural);
    scene
        .ids
        .iter()
        .filter_map(|id| {
            ui.find(id.clone())
                .ok()
                .map(|target| (id.clone(), target.bounds().size()))
        })
        .collect()
}

/// RFC-033 Amendment A8 §2 rule 1: the real measurement the mode decision
/// is built on, for one point of the matrix — the same
/// [`crate::view::dashboard::Piece`] closures `view.rs::app_view` itself
/// probes (`dashboard::pieces`, plus `selection_bar::view`/
/// `activity_strip::view`/`shell::view`, the three pieces outside that
/// module), each measured independently here through
/// `crate::tests::headless::simulator` — the project's own known-good harness,
/// not the production widget's own internal probing code — so a bug
/// shared between the two could not silently agree with itself.
///
/// RFC-033 Amendment A9 §1: `fixed_sum` is a plain sum of
/// the pieces' own natural heights, kept only for the `Display` line below
/// — it is *not* what `expected_scrolling` is computed from, because the
/// real column puts `dashboard::BODY_SPACING` between every child and a
/// plain sum leaves that out. `combined` is the real decision input: the
/// fixed pieces and the list's own minimum, laid out as one probe column
/// with that same named spacing constant, then measured as a whole — the
/// amendment's own "preferred" method, so nothing drawn is left out of the
/// sum by construction rather than by a hand-added `spacing × (n − 1)`.
pub(super) struct ScrollMeasurement {
    pub(super) shell: f32,
    pub(super) header: f32,
    pub(super) banner: f32,
    pub(super) toolbar: f32,
    pub(super) selection_bar: f32,
    pub(super) activity_strip: f32,
    pub(super) status: f32,
    pub(super) list_min: f32,
    pub(super) available: f32,
    pub(super) fixed_sum: f32,
    pub(super) combined: f32,
    pub(super) expected_scrolling: bool,
}

impl std::fmt::Display for ScrollMeasurement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "shell={:.2} header={:.2} banner={:.2} toolbar={:.2} selection_bar={:.2} \
             activity_strip={:.2} status={:.2} list_min={:.2} fixed_sum={:.2} combined={:.2} \
             available={:.2} expected_scrolling={}",
            self.shell,
            self.header,
            self.banner,
            self.toolbar,
            self.selection_bar,
            self.activity_strip,
            self.status,
            self.list_min,
            self.fixed_sum,
            self.combined,
            self.available,
            self.expected_scrolling
        )
    }
}

/// `piece_height`'s own probe window height — tall enough that no real
/// piece's natural height comes close to it, so a piece that measures
/// this tall (or near it) was not measuring its own content at all (see
/// `check_no_piece_fills_its_probe`, just below).
const PROBE_HEIGHT: f32 = 6000.0;

/// A piece's own natural height at a real width, through
/// `crate::tests::headless::simulator` — wrapped in a throwaway `container`
/// only so the measurement has an `Id` of its own to read the bounds
/// back from; the container's own padding is zero, so this adds nothing
/// to the number.
fn piece_height(element: iced::Element<'_, crate::message::Message>, width: f32) -> f32 {
    let probe = Id::new("squeeze_guard.piece_probe");
    let boxed: iced::Element<'_, crate::message::Message> = iced::widget::container(element)
        .id(probe.clone())
        .width(iced::Length::Fixed(width))
        .into();
    let mut ui = crate::tests::headless::simulator(boxed, Size::new(width, PROBE_HEIGHT));
    ui.find(probe)
        .expect("a freshly-wrapped container is always findable by its own id")
        .bounds()
        .height
}

/// RFC-033 Amendment A10 §1: a class guard, not a check
/// for any one piece — every probe `measure_scroll_decision` takes goes
/// through `piece_height`, above, at a fixed `PROBE_HEIGHT`-tall window.
/// A piece that reports (within 0.5px of) that same height was not
/// measuring its own content; it was measuring the probe window itself
/// (N1's own empty-list blocks did exactly this, before Amendment A10's
/// fix — probed with an unbounded height in production and this bounded-
/// but-huge one here, a `Length::Fill` block just reports back whatever
/// height it was offered). Checked generally, across every piece this
/// function measures, so a different piece doing the same thing in the
/// future is caught the same way, not only the one case already found.
pub(super) fn check_no_piece_fills_its_probe(m: &ScrollMeasurement) -> Vec<String> {
    [
        ("header", m.header),
        ("banner", m.banner),
        ("toolbar", m.toolbar),
        ("selection_bar", m.selection_bar),
        ("activity_strip", m.activity_strip),
        ("status", m.status),
        ("list_min", m.list_min),
        ("combined", m.combined),
    ]
    .into_iter()
    .filter(|(_, height)| *height + 0.5 >= PROBE_HEIGHT)
    .map(|(name, height)| {
        format!(
            "{name} measured {height:.2}, as tall as its own {PROBE_HEIGHT:.0}px probe window \
             — it was probably measuring that window, not its own content"
        )
    })
    .collect()
}

/// RFC-033 Amendment A8 §2 rule 1, computed fresh for one `state` at one
/// window size: whether the dashboard body *should* scroll, by the same
/// rule `view.rs::app_view` itself applies — fixed parts' natural heights
/// plus the list's own minimum, against the body's own available height
/// (the window, minus the shell bar, measured here rather than assumed).
pub(super) fn measure_scroll_decision(
    state: &AppState,
    mode: crate::view::dashboard::WidthMode,
    window_width: f32,
    window_height: f32,
) -> ScrollMeasurement {
    let p = crate::view::dashboard::pieces(state, mode);
    let header = piece_height((p.header)(), window_width);
    let banner = p
        .banner
        .as_ref()
        .map(|piece| piece_height(piece(), window_width))
        .unwrap_or(0.0);
    let toolbar = p
        .toolbar
        .as_ref()
        .map(|piece| piece_height(piece(), window_width))
        .unwrap_or(0.0);
    let status = p
        .status
        .as_ref()
        .map(|piece| piece_height(piece(), window_width))
        .unwrap_or(0.0);
    let list_min = piece_height((p.list_min)(), window_width);
    let selection_bar = crate::view::selection_bar::view(state, mode)
        .map(|el| piece_height(el, window_width))
        .unwrap_or(0.0);
    let activity_strip = crate::view::activity_strip::view(state)
        .map(|el| piece_height(el, window_width))
        .unwrap_or(0.0);
    let shell = piece_height(crate::view::shell::view(state), window_width);

    let available = window_height - shell;
    // Kept only for the `Display` line — not what `expected_scrolling` is
    // computed from. See the struct's own doc comment.
    let fixed_sum = header + banner + toolbar + selection_bar + activity_strip + status;

    // RFC-033 Amendment A9 §1: one probe column, the list's minimum plus
    // every fixed piece, built with `dashboard::BODY_SPACING` — the same
    // named constant `view.rs::app_view`'s own real column uses — then
    // measured as a whole. Rebuilding each piece here (rather than
    // reusing the ones already measured individually above) costs
    // nothing but a second render and keeps this probe a real,
    // independently-laid-out column rather than a borrowed `Element`.
    let mut probe_children: Vec<iced::Element<'_, crate::message::Message>> =
        vec![(p.list_min)(), (p.header)()];
    if let Some(piece) = &p.banner {
        probe_children.push(piece());
    }
    if let Some(piece) = &p.toolbar {
        probe_children.push(piece());
    }
    if let Some(el) = crate::view::selection_bar::view(state, mode) {
        probe_children.push(el);
    }
    if let Some(el) = crate::view::activity_strip::view(state) {
        probe_children.push(el);
    }
    if let Some(piece) = &p.status {
        probe_children.push(piece());
    }
    let combined = piece_height(
        iced::widget::column(probe_children)
            .spacing(crate::view::dashboard::BODY_SPACING)
            .into(),
        window_width,
    );

    ScrollMeasurement {
        shell,
        header,
        banner,
        toolbar,
        selection_bar,
        activity_strip,
        status,
        list_min,
        available,
        fixed_sum,
        combined,
        expected_scrolling: combined > available,
    }
}
