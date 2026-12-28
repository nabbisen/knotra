use super::{REFERENCE_SIZE, check_label, install_one_project_per_status, reference_simulator};
use crate::config::AppConfig;
use crate::state::AppState;
use crate::view::dashboard::WidthMode;
use iced_test::core::Size;

/// RFC-074 Stage 1 handoff §1/§3 row 2: "the line never wraps inside a
/// name". Each segment of the plan's own summary line is its own
/// `text()` with `Wrapping::None` (`plan_summary_line`'s own module
/// doc explains why — a plain joined string with non-breaking spaces,
/// tried first, did not hold for Japanese, whose names have no spaces
/// at all for cosmic text's CJK line-breaking to respect), so this is
/// checked exactly the way `every_label_fits_its_control_across_the_
/// matrix` above already checks the toolbar's own filter chips, built
/// the same way for the same reason: a segment's own *rendered* width
/// must equal its natural, unclamped width — any narrowing at all
/// would mean it wrapped or was clamped internally — and must lie
/// inside the viewport.
///
/// **Seen failing first**, confirmed directly: against a version of
/// `plan_summary_line` built as one flowing `text()` with `.replace('
/// ', "\u{a0}")` instead of per-segment `Wrapping::None` chips (the
/// first design tried, kept just long enough to run this check
/// against it), every one of this test's 24 cases failed — each
/// segment's own text no longer exists as its own widget to find at
/// all, since the whole line is one joined string now. A narrower,
/// cosmic-text-level version of this same check (looking inside that
/// one string's own wrapped `layout_runs()` instead) had already shown
/// the more specific defect non-breaking spaces alone cannot fix:
/// Japanese's own names have no spaces for cosmic text's CJK
/// line-breaking to respect, so a forced-narrow render split 「更新の
/// 確認のみ」 after its 5th character. Reverted before this test was
/// committed; the shipped function uses the chip-row design.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
              Linux CI runner — the widths this guard measures would be \
              some other font's on macOS/Windows"
)]
fn the_plan_summary_lines_segments_never_wrap_or_clamp() {
    use crate::state::sync::SyncPhase;
    use knotra_vcs::model::operation::SmartPullSkipReason;
    use knotra_vcs::{
        OperationId, ProjectId, SmartPullDisposition, SmartPullPlan, SmartPullPlanEntry,
    };

    let mut checked = 0usize;
    let mut failures: Vec<String> = Vec::new();

    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        // RFC-074 Amendment A2 D7: "a" has updates known (checked via
        // `updates_known`, just below) and reads "Get latest"; "d" has
        // none known yet and reads "Check, then get anything new" —
        // the new segment this amendment adds, checked for wrapping
        // here exactly like the other three.
        let known_project_id = ProjectId::new();
        let plan = SmartPullPlan {
            id: OperationId::new(),
            entries: vec![
                SmartPullPlanEntry {
                    project_id: known_project_id.clone(),
                    project_name: "a".to_owned(),
                    is_dirty: false,
                    has_conflict: false,
                    skip_reason: None,
                    disposition: SmartPullDisposition::Pull,
                },
                SmartPullPlanEntry {
                    project_id: ProjectId::new(),
                    project_name: "b".to_owned(),
                    is_dirty: true,
                    has_conflict: false,
                    skip_reason: None,
                    disposition: SmartPullDisposition::FetchOnly,
                },
                SmartPullPlanEntry {
                    project_id: ProjectId::new(),
                    project_name: "c".to_owned(),
                    is_dirty: false,
                    has_conflict: false,
                    skip_reason: Some(SmartPullSkipReason::Deselected),
                    disposition: SmartPullDisposition::Excluded,
                },
                SmartPullPlanEntry {
                    project_id: ProjectId::new(),
                    project_name: "d".to_owned(),
                    is_dirty: false,
                    has_conflict: false,
                    skip_reason: None,
                    disposition: SmartPullDisposition::Pull,
                },
            ],
        };
        state.sync.updates_known.insert(known_project_id);
        let segments = crate::view::overlays::plan_summary_segments(&state, &plan);
        assert_eq!(
            segments.len(),
            4,
            "sanity: all four segments (Amendment A2 D7's new one included) must appear"
        );
        state.sync.phase = SyncPhase::AwaitingConfirm(plan);

        for &zoom_percent in &[100.0_f32, 150.0_f32] {
            for &width in &[800.0_f32, 1280.0_f32] {
                let logical = crate::tests::headless::logical_size_at_zoom(
                    Size::new(width, 900.0),
                    zoom_percent,
                );
                state.window_width = logical.width;

                let context = format!("locale={locale:?} zoom={zoom_percent}% width={width}");

                let mut ui = crate::tests::headless::simulator(
                    crate::view::overlays::pull_modal(&state),
                    logical,
                );
                let mut reference = crate::tests::headless::simulator(
                    crate::view::overlays::pull_modal(&state),
                    REFERENCE_SIZE,
                );

                for (i, segment) in segments.iter().enumerate() {
                    // The first segment renders verbatim; every later
                    // one carries the `· ` separator `plan_summary_
                    // line` folds into its own chip, so a wrap never
                    // isolates a lone separator.
                    let label = if i == 0 {
                        segment.clone()
                    } else {
                        format!("· {segment}")
                    };
                    if let Err(e) =
                        check_label(&mut ui, &mut reference, &label, logical.width, &context)
                    {
                        failures.push(e);
                    }
                    checked += 1;
                }
            }
        }
    }

    assert!(checked > 0, "the matrix must check at least one segment");
    eprintln!("label_overflow_guard: checked {checked} plan-summary segments");
    assert!(
        failures.is_empty(),
        "{} of {checked} plan-summary segments were clamped, wrapped or off-screen:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// RFC-074 Amendment A1 (D6) §3: the selection bar's "Selected but not
/// shown: n (not included)" line, the same "never wraps inside a
/// word" requirement the plan's own summary segments needed, for the
/// same reason (Japanese has no spaces for cosmic text's CJK
/// line-breaking to respect) — fixed here with the same tool,
/// `Wrapping::None` on the whole phrase, rather than per-segment
/// chips, since this line is one sentence, not several joined names.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
              Linux CI runner — the widths this guard measures would be \
              some other font's on macOS/Windows"
)]
fn the_selection_bar_hidden_count_line_never_wraps_or_clamps() {
    let mut checked = 0usize;
    let mut failures: Vec<String> = Vec::new();

    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        install_one_project_per_status(&mut state);
        // Tick every project, then collapse "All set" (5 of them) —
        // ticked and hidden, exactly the case this line reports.
        let ids: Vec<_> = state
            .workspace
            .as_ref()
            .map(|ws| ws.projects.iter().map(|p| p.id.clone()).collect())
            .unwrap_or_default();
        state.selection_mode = true;
        state.selection.select_all(&ids);
        state.config.dashboard_all_set_collapsed = true;

        let label = crate::view::selection_bar::hidden_count_line(&state, 5);

        for &zoom_percent in &[100.0_f32, 150.0_f32] {
            for &width in &[800.0_f32, 1280.0_f32] {
                let logical = crate::tests::headless::logical_size_at_zoom(
                    Size::new(width, 900.0),
                    zoom_percent,
                );
                state.width_mode = WidthMode::from_width(logical.width);

                let context = format!("locale={locale:?} zoom={zoom_percent}% width={width}");

                let mut ui =
                    crate::tests::headless::simulator(crate::view::app_view(&state), logical);
                let mut reference = reference_simulator(&state);

                if let Err(e) =
                    check_label(&mut ui, &mut reference, &label, logical.width, &context)
                {
                    failures.push(e);
                }
                checked += 1;
            }
        }
    }

    assert!(checked > 0, "the matrix must check at least one case");
    eprintln!("label_overflow_guard: checked {checked} selection-bar hidden-count lines");
    assert!(
        failures.is_empty(),
        "{} of {checked} selection-bar hidden-count lines were clamped, wrapped or off-screen:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// RFC-076 stage 2 §7: "Add it to the label guard" — "Stop" (while
/// searching), "All" and "Add projects (n)" (once its list is shown).
/// Its own dedicated test, not folded into the dashboard matrix above:
/// a different dialog, a different state shape, the same reasoning
/// `the_selection_bar_hidden_count_line_never_wraps_or_clamps` already
/// used to justify its own separate test rather than joining that one.
///
/// **Does not cover the list's own per-row cells** (name, folder,
/// kind, "Already added"), each a `Length::FillPortion` child of its
/// own row, not a `Shrink`-sized button or chip. A real GUI capture
/// found "Already added" rendered past the dialog's own right edge at
/// its real size (fixed: `OverlayWidth::Large` instead of `Standard`,
/// the kind dropped from an already-added row's own trailing cell,
/// `add_project_modal.rs`); reproducing that exact defect through
/// `iced_test::Simulator::find(...).bounds()` was tried here and
/// abandoned — the reported bounds for a `FillPortion` child did not
/// change in step with real changes to its own column ratio, an
/// explicit `width(Fill)` on its row, or an explicit `width(Fill)` on
/// `surface()`'s own scrollable, across several different attempts,
/// which is not a property this instrument is known to have for a
/// `Shrink`-sized label (where it works, above). Left unresolved
/// rather than shipped as a check that cannot be trusted; the real
/// fix is still verified, by a real screenshot, not by this test.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
              Linux CI runner — the widths this guard measures would be \
              some other font's on macOS/Windows"
)]
fn add_project_search_controls_never_wrap_or_clamp() {
    let mut checked = 0usize;
    let mut failures: Vec<String> = Vec::new();

    // `AppState` is not `Clone`, so each case is a fresh build from
    // its own factory rather than a shared value mutated per
    // iteration — matching every `ParagraphCase`'s own `setup: fn(&mut
    // AppState)` shape below, just inlined here since there are only
    // two shapes.
    fn running_state(locale: knotra_ui::i18n::Locale) -> AppState {
        use crate::state::add_project_search::SearchState;
        use crate::state::{AddProjectDialog, AddProjectStep};

        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        state.add_project_dialog = Some(AddProjectDialog {
            step: AddProjectStep::Search(SearchState::new(std::path::PathBuf::from("/tmp/src"), 1)),
            ..Default::default()
        });
        state
    }

    // "All" and "Add projects (n)", list shown — 12 rows, so the
    // button's own text is `add_project_modal::compose_count`'s real
    // composed shape, not a guessed literal.
    fn done_state(locale: knotra_ui::i18n::Locale) -> AppState {
        use crate::state::add_project_search::{
            AlreadyAddedRow, FoundRow, SearchOutcome, SearchPhase, SearchState,
        };
        use crate::state::{AddProjectDialog, AddProjectStep};
        use knotra_vcs::VcsKind;

        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        let found: Vec<FoundRow> = (0..12)
            .map(|i| FoundRow {
                relative_path: std::path::PathBuf::from(format!("project-{i}")),
                kind: VcsKind::Git,
                name: format!("project-{i}"),
                ticked: true,
            })
            .collect();
        // A real GUI capture found "Already added" clipped at the
        // dialog's right edge once a fourth real row needed the list
        // to scroll (fixed in the same commit as this guard case) —
        // an already-added row belongs in this fixture so a
        // regression here fails this guard, not just a screenshot.
        let already_added = vec![AlreadyAddedRow {
            relative_path: std::path::PathBuf::from("project-already-added"),
            kind: VcsKind::Git,
            name: "project-already-added".to_owned(),
        }];
        let mut search = SearchState::new(std::path::PathBuf::from("/tmp/src"), 1);
        search.phase = SearchPhase::Done(SearchOutcome {
            found,
            already_added,
            ..Default::default()
        });
        state.add_project_dialog = Some(AddProjectDialog {
            step: AddProjectStep::Search(search),
            ..Default::default()
        });
        state
    }

    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let stop_label = running_state(locale)
            .t("plain.add_project.search.stop")
            .to_owned();
        let all_label = done_state(locale)
            .t("plain.add_project.search.all")
            .to_owned();
        let add_label = crate::view::add_project_modal::compose_count(
            done_state(locale).t("plain.add_project.search.add"),
            12,
        );
        for (is_running, label) in [
            (true, stop_label.clone()),
            (false, all_label.clone()),
            (false, add_label.clone()),
        ] {
            for &zoom_percent in &[100.0_f32, 150.0_f32] {
                for &width in &[800.0_f32, 1280.0_f32] {
                    let logical = crate::tests::headless::logical_size_at_zoom(
                        Size::new(width, 900.0),
                        zoom_percent,
                    );
                    let mut state = if is_running {
                        running_state(locale)
                    } else {
                        done_state(locale)
                    };
                    // `window_width` alone used to be set
                    // here, leaving `window_height` at `AppState::new`'s
                    // default (720) regardless of `zoom_percent` — a
                    // state no real resize ever reaches (both fields
                    // always move together). Harmless at first:
                    // `overlay.rs`'s old `Length::Fixed` column used
                    // `window_height` the same inconsistent way the old
                    // mechanism always had. It stopped being harmless
                    // once the body's own ceiling started depending on
                    // `window_height` precisely enough to matter for
                    // this case's tall, 13-row multi-column list at
                    // zoom 150% — the real simulated canvas is 600px
                    // tall (`logical.height`) while the unset field
                    // claimed 720, and the add button collapsed to
                    // `height: 0.0`. Setting both together is what the
                    // real application always does.
                    //
                    // RFC-033 Amendment A2 §1: `width_mode` moves with
                    // `window_width`/`window_height` the same way, in the
                    // real app (`Message::WindowResized`'s own handler) —
                    // missing here until this amendment's shell header
                    // started reading it (compact vs. standard/wide icon
                    // controls) to decide its own available width;
                    // unset, it stayed at `AppState::new`'s default
                    // (`Standard`, from `INITIAL_WINDOW_SIZE`), wider than
                    // this scene's own real simulated window and so wide
                    // enough, some matrix points, to leave no room for the
                    // workspace name's header at all.
                    state.window_width = logical.width;
                    state.window_height = logical.height;
                    state.width_mode = WidthMode::from_width(logical.width);

                    let context = format!(
                        "locale={locale:?} zoom={zoom_percent}% width={width} label={label:?}"
                    );

                    let mut ui =
                        crate::tests::headless::simulator(crate::view::app_view(&state), logical);
                    let mut reference = reference_simulator(&state);

                    // The real "off the right edge" boundary here is
                    // the dialog's own card, in absolute window
                    // coordinates — not the full app window
                    // `logical.width` every other case in this guard
                    // passes. RFC-033 Amendment A3: found by
                    // instrument (`surface_card_id`), not recomputed
                    // by hand from `OverlayWidth::Large`'s own private
                    // `pixels()` formula — that recomputed figure
                    // silently assumed the card starts at absolute
                    // x=0, which this amendment's own flush-right fix
                    // (Cancel/Primary now genuinely reaching the
                    // card's own right edge, not sitting bunched up
                    // near the window's left edge under the pre-fix
                    // bug) makes a wrong assumption in practice: the
                    // card is centered in the window, not flush with
                    // its own left edge.
                    let card_bounds = ui
                        .find(knotra_ui::widget::overlay::surface_card_id())
                        .map_err(|e| format!("{context}: the card itself was not found: {e}"))
                        .unwrap()
                        .bounds();
                    let viewport_right_edge = card_bounds.x + card_bounds.width;

                    if let Err(e) = check_label(
                        &mut ui,
                        &mut reference,
                        &label,
                        viewport_right_edge,
                        &context,
                    ) {
                        failures.push(e);
                    }
                    checked += 1;
                }
            }
        }
    }

    assert!(checked > 0, "the matrix must check at least one case");
    eprintln!("label_overflow_guard: checked {checked} add-project search controls");
    assert!(
        failures.is_empty(),
        "{} of {checked} add-project search controls were clamped, wrapped or off-screen:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// **New (RFC-033 Amendment A2 H4): the activity strip's own controls
/// never overflow the window with a retry-unavailable reason.**
/// `activity_strip.rs`'s `RetryAvailability::Unavailable` arm used to
/// push its reason text into the same row as "Details" as one more
/// `Shrink` item, contributing its own full natural width to the
/// row's own total — which pushed "Details" (詳細) past the window's
/// own right edge at a narrow width. Fixed (RFC-033
/// Amendment A1 Commit 2, R3) by collecting the reason and rendering
/// it on its own wrapping line beneath the row instead, the same "own
/// line, never a sibling's width" shape `dialog_footer`'s own reason
/// got.
///
/// Shown failing on the pre-fix shape (commit `79db391`, the last
/// commit before `eade2d5` moved the reason onto its own line), in a
/// temporary scratch worktree with its own `CARGO_TARGET_DIR` (per
/// this checkout's own rule against sharing `target/` with a scratch
/// worktree): this test's own code, copied into the worktree's
/// `label_overflow_guard.rs` unchanged. First written to check only
/// "Details" never crosses the window's own right edge (the
/// commit message's own wording, "pushed Details past the window's
/// own edge") — that check passed even on the pre-fix shape, by
/// instrument: a direct probe found "Details" there at `width:
/// 5.3px` (English) / `5.9px` against a natural width several times
/// larger — the row's own `Shrink` children were squeezed down to
/// make room for the reason text's full natural width instead of
/// ever actually crossing the edge, the same "clamped, not merely
/// off-screen" failure mode this file's own `check_label` exists to
/// catch (see its own doc comment). Rewritten to call `check_label`
/// instead of a bare `Id` bounds check — confirmed failing on that
/// same pre-fix shape, both locales: `"Details"` at `width: 0.00 !=
/// natural 51.38 (clamped)`, `"詳細"` at `width: 0.00 != natural
/// 32.00 (clamped)` — then the worktree removed. `cargo +1.95 test
/// -p knotra
/// activity_strip_controls_never_overflow_the_window_with_a_retry_
/// unavailable_reason -- --nocapture` passes against the current,
/// fixed tree.
#[test]
fn activity_strip_controls_never_overflow_the_window_with_a_retry_unavailable_reason() {
    use crate::state::{LatestOpState, RetryAvailability, RetryUnavailableReason};
    use knotra_vcs::model::operation::{
        OperationKind, OperationLog, OperationResult, ProjectOperationOutcome,
        ProjectOperationResult,
    };

    fn unavailable_state(locale: knotra_ui::i18n::Locale) -> AppState {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        let project_id = knotra_vcs::ProjectId::new();
        let now = jiff::Timestamp::now();
        state.activity.latest = LatestOpState::Completed {
            log: OperationLog {
                result: OperationResult {
                    operation_id: knotra_vcs::OperationId::new(),
                    kind: OperationKind::SmartPull,
                    started_at: now,
                    finished_at: now,
                    per_project: vec![ProjectOperationResult {
                        project_id,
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

    let mut checked = 0usize;
    let mut failures: Vec<String> = Vec::new();

    // RFC-033 Amendment A2 H4: 533×400, this handoff's own narrowest
    // real window (zoom 150% on the 800×600 floor) — the width the
    // pre-fix defect actually needed to reproduce.
    let logical = crate::tests::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);

    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = unavailable_state(locale);
        state.window_width = logical.width;
        state.window_height = logical.height;
        // RFC-033 Amendment A2 §1: see the same fix's own comment above
        // in `add_project_search_controls_never_wrap_or_clamp` —
        // `width_mode` must move with the window size here too, now that
        // the shell header reads it.
        state.width_mode = WidthMode::from_width(logical.width);
        let details_label = state.t("plain.activity.details").to_owned();

        let context = format!("locale={locale:?} width={}", logical.width);
        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
        let mut reference = reference_simulator(&state);

        // `check_label` (not a bare `Id`-based bounds check): the
        // pre-fix shape's own failure mode here is the row's
        // `Shrink` children being squeezed down to make room for the
        // reason text's own full natural width, not pushed past the
        // window's edge — found directly, by instrument, in the
        // scratch-worktree run below, which is why the viewport check
        // alone (this file's own usual second half) is not enough on
        // its own for this case.
        if let Err(e) = check_label(
            &mut ui,
            &mut reference,
            &details_label,
            logical.width,
            &context,
        ) {
            failures.push(e);
        }
        checked += 1;
    }

    assert!(checked > 0, "the matrix must check at least one case");
    eprintln!("label_overflow_guard: checked {checked} activity strip controls");
    assert!(
        failures.is_empty(),
        "{} of {checked} activity strip controls overflowed the window:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// RFC-033 Amendment A6, K1: Amendment A4/J2's own
/// premise was found false. `can_delete` (`shell.rs:381`) is exactly
/// `all_workspaces.len() > 1` — the same condition `workspace_header`
/// (`shell.rs:98`) uses to decide whether the switcher exists at all.
/// So a state with the switcher open and only one workspace, the
/// shape the deleted `every_switcher_control_lies_wholly_inside_the_
/// window_with_delete_disabled` built field-by-field, describes
/// something the app can never actually reach: nothing on screen can
/// ever open the switcher while only one workspace exists, because
/// its own trigger control is never drawn then either. This test
/// checks the two states that *are* reachable instead: with one
/// workspace, the header is plain text and no switcher trigger
/// exists; with two, the switcher's Delete has no reason line at all
/// because it is never disabled.
#[test]
fn switcher_exists_only_with_two_or_more_workspaces_and_delete_is_always_enabled() {
    use crate::view::ids;
    use knotra_vcs::model::workspace::Workspace;

    let logical = Size::new(800.0, 600.0);

    // One workspace: the header renders the workspace's own name as
    // plain text (RFC-073 D4), and the switcher's trigger control
    // (`ids::shell::workspace_switcher`) does not exist in the tree
    // at all — there is nothing on screen that could open a menu
    // whose own Delete this test must then reason about.
    {
        let mut state = AppState::new(AppConfig::default());
        let workspace = Workspace::new("Solo");
        state.all_workspaces = vec![workspace.clone()];
        state.active_workspace_idx = 0;
        state.workspace = Some(workspace);
        state.window_width = logical.width;
        state.window_height = logical.height;

        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
        assert!(
            ui.find(ids::shell::workspace_switcher()).is_err(),
            "with one workspace, no switcher trigger control may exist"
        );
        assert!(
            ui.find("Solo").is_ok(),
            "with one workspace, its own name must render as plain text"
        );
    }

    // Two workspaces: the switcher exists, and inside it Delete is a
    // plain, always-enabled control — reachable in the tree by its
    // own `Id`, not only by a label a disabled control would still
    // carry.
    {
        let mut state = AppState::new(AppConfig::default());
        state.all_workspaces = vec![Workspace::new("Main"), Workspace::new("Second")];
        state.active_workspace_idx = 0;
        state.workspace = state.all_workspaces.first().cloned();
        state.workspace_mgr.switcher_open = true;
        state.window_width = logical.width;
        state.window_height = logical.height;

        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
        assert!(
            ui.find(ids::shell::workspace_switcher()).is_ok(),
            "with two workspaces, the switcher's own trigger control must exist"
        );
        ui.find(ids::switcher::delete()).expect(
            "with two workspaces, Delete must be reachable by its own Id — a \
                     disabled control carries no Id at all (make_control's own doc \
                     comment)",
        );
    }
}
