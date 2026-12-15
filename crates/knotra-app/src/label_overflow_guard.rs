//! Task 108 Amendment A1 §2, made strict by Task 110 §2 — every visible
//! button/chip label and status count fits inside its own control, with no
//! clamp, across language, zoom, window width and selection mode.
//!
//! **Enumeration, and why this checks a fixed list of catalog keys.**
//! `iced_test`'s public `Simulator` API only exposes `Selector::find()`
//! (stop at the first match) through `Simulator::find`/`click` — never
//! `Selector::find_all()` (`iced_selector`'s own `Finder<All<S>>`), which
//! is a `widget::Operation`, not a `Selector`, and so cannot be passed to
//! `Simulator::find`'s `S: Selector` bound. There is no other public
//! method on `Simulator` that runs an arbitrary `Operation`. A real
//! enumerate-everything probe was written and run to confirm this
//! directly rather than inferred from the type signatures alone; it is
//! not kept here. So this guard checks a fixed list of catalog keys the
//! view actually calls `state.t()` with for a button, chip or count
//! label, per the task's own fallback.
//!
//! **"Fits inside" means not clamped at all — exactly, not approximately.**
//! Task 108 A1's first version of this guard allowed a label to render as
//! little as 90% of its natural (unclamped) width, reasoning that the
//! remaining 10% was ordinary sub-pixel text-shaping variance. Task 110
//! §2 found that reasoning wrong: the Simulator lays out the same text in
//! the same font at a logical size on every call, so nothing about
//! shaping varies between two renders of the same label — any narrowing
//! at all is the clamp itself, just a smaller one. The 90% tolerance
//! passed a real, user-visible defect (Review 280 §2.1): at English,
//! zoom 150%, an 800px window (logical ~533, Compact), "Updates
//! available" rendered at 128.3px against its natural 133.3px (96.2%) —
//! comfortably inside the old 90% margin — because the chip had already
//! lost its own count digit to the clamp, and the "⋯" control for the
//! other two chips was pushed off the visible window entirely. Fixed in
//! the view (`toolbar.rs`'s chip row now wraps, matching the standard
//! composition's own five-chip row); this guard now requires a label's
//! rendered width to be within 0.5px of its natural width and its
//! height to equal its natural height exactly — a margin for float
//! rounding alone, not for anything text shaping could produce.
//!
//! **Beyond the label itself:** each visible chip's own status count
//! (its own `Candidate::Text`, not part of the label string), the
//! Compact composition's "⋯" overflow trigger, and the five
//! selection-mode action-bar buttons (`selection_bar.rs`, shown only
//! while `state.selection_mode`) are all checked the same way, and all
//! must lie inside the viewport — `x + width <= logical width` — since a
//! control can be unclamped and still pushed off-screen entirely (the
//! "⋯" control's own failure mode above), which the clamp check alone
//! does not catch.
//!
//! **Scope.** The dashboard's toolbar chips (`StatusFilter`'s five
//! labels, each with its own status count), the Compact "⋯" trigger,
//! "Arrange" (standard composition only — compact's own trigger is the
//! bare glyph "▾", not a translated label), "Select"
//! (`plain.selection.enter`), one project row's own action button, and
//! the five selection-mode action-bar buttons. A `NeedsHelp` row's
//! action is either "Resolve" (a merge conflict) or "Show details"
//! (every other `NeedsHelp` cause) — both built by the same
//! `row_action_button` (`row.rs`), with only the catalog key and style
//! function differing, so checking the fixture's conflict case exercises
//! the same construction code the other cause would. "Clear filters" and
//! the per-project name/selection-checkbox buttons (whose own label is
//! the project's name, not a catalog string) are out of this guard's
//! scope.

#[cfg(test)]
mod tests {
    use crate::config::AppConfig;
    use crate::state::AppState;
    use crate::view::dashboard::WidthMode;
    use iced_test::core::Size;
    use knotra_vcs::{
        ConflictStatus, Project, ProjectStatus, RemoteStatus, RepositoryIdentity, VcsKind,
        WorkingTreeStatus, Workspace, WorkspaceStatus,
    };

    /// One project per `StatusFilter` category, each category given a
    /// **different count** (1 through 5) — Task 110 §2 also checks each
    /// chip's own status-count digit, and a fixture that gave every
    /// category the same count (as Task 108 A1's own fixture did, one
    /// project each) would make `find("1")` ambiguous: all five chips
    /// would show "1" at once, and `find` returns only the first match in
    /// traversal order, not necessarily the chip under test. Distinct
    /// counts make `find("1")`/`find("2")`/…/`find("5")` each name
    /// exactly one chip's own count unambiguously.
    fn install_one_project_per_status(state: &mut AppState) {
        state.config.dashboard_all_set_collapsed = false;

        let base_status = |project: &Project| ProjectStatus {
            project_id: project.id.clone(),
            identity: RepositoryIdentity {
                path: project.path.clone(),
                vcs_kind: VcsKind::Git,
            },
            context: None,
            remote: RemoteStatus::default(),
            working_tree: WorkingTreeStatus::default(),
            conflict: ConflictStatus::default(),
            refreshed_at: jiff::Timestamp::now(),
            read_error: None,
        };

        let mut all_projects = Vec::new();
        let mut all_statuses = Vec::new();

        // Needs help: 1 project, conflicted.
        for n in 1..=1 {
            let project = Project::new(format!("Needs Help Co {n}"), format!("/tmp/needs-{n}"));
            let mut status = base_status(&project);
            status.conflict = ConflictStatus {
                has_conflict: true,
                conflict_count: Some(2),
                detection_unavailable: false,
            };
            all_projects.push(project);
            all_statuses.push(status);
        }
        // Unsaved work: 2 projects, dirty.
        for n in 1..=2 {
            let project = Project::new(format!("Unsaved Work Co {n}"), format!("/tmp/dirty-{n}"));
            let mut status = base_status(&project);
            status.working_tree = WorkingTreeStatus {
                uncommitted_count: 3,
                untracked_count: 0,
            };
            all_projects.push(project);
            all_statuses.push(status);
        }
        // Updates available (behind): 3 projects.
        for n in 1..=3 {
            let project = Project::new(format!("Behind Co {n}"), format!("/tmp/behind-{n}"));
            let mut status = base_status(&project);
            status.remote = RemoteStatus {
                ahead: 0,
                behind: 2,
                upstream: Some("origin/main".to_owned()),
            };
            all_projects.push(project);
            all_statuses.push(status);
        }
        // Local commits (ahead): 4 projects.
        for n in 1..=4 {
            let project = Project::new(format!("Ahead Co {n}"), format!("/tmp/ahead-{n}"));
            let mut status = base_status(&project);
            status.remote = RemoteStatus {
                ahead: 2,
                behind: 0,
                upstream: Some("origin/main".to_owned()),
            };
            all_projects.push(project);
            all_statuses.push(status);
        }
        // All set: 5 projects.
        for n in 1..=5 {
            let project = Project::new(format!("All Set Co {n}"), format!("/tmp/allset-{n}"));
            let status = base_status(&project);
            all_projects.push(project);
            all_statuses.push(status);
        }

        let mut workspace = Workspace::new("Demo");
        workspace.projects = all_projects;
        state.all_workspaces = vec![workspace];
        state.active_workspace_idx = 0;
        state.workspace = state.all_workspaces.first().cloned();
        state.workspace_status = Some(WorkspaceStatus {
            projects: all_statuses,
            last_refresh: None,
        });
    }

    /// A generously wide logical size: nothing in the dashboard's own
    /// widths (the search field's 220px, the longest Japanese label) asks
    /// for anything near this, so a label rendered here is at its
    /// natural, unclamped size.
    const REFERENCE_SIZE: Size = Size {
        width: 4000.0,
        height: 2000.0,
    };

    /// Builds a reference [`Simulator`] from the same state (so the same
    /// locale, selection mode and `width_mode`-driven composition apply)
    /// at [`REFERENCE_SIZE`], to read a label's natural size from.
    fn reference_simulator(state: &AppState) -> iced_test::Simulator<'_, crate::message::Message> {
        crate::headless::simulator(crate::view::app_view(state), REFERENCE_SIZE)
    }

    /// Checks that `label` renders at exactly its own natural size (width
    /// within 0.5px, height exactly equal) in `ui`, and that it lies
    /// entirely inside `viewport_width` — a control can be unclamped and
    /// still pushed off-screen, which the size check alone does not catch
    /// (Review 280 §2.1's own "⋯" finding). `reference` is a
    /// [`Simulator`] built from the same state at [`REFERENCE_SIZE`].
    /// Returns the failure message instead of panicking, so the caller
    /// can run the full matrix and report every cell that fails.
    fn check_label(
        ui: &mut iced_test::Simulator<'_, crate::message::Message>,
        reference: &mut iced_test::Simulator<'_, crate::message::Message>,
        label: &str,
        viewport_width: f32,
        context: &str,
    ) -> Result<(), String> {
        let actual = ui
            .find(label)
            .map_err(|e| format!("{context}: label {label:?} not found: {e}"))?
            .bounds();
        let natural = reference
            .find(label)
            .map_err(|e| {
                format!("{context}: label {label:?} not found at the reference size: {e}")
            })?
            .bounds();

        let mut problems = Vec::new();
        if (actual.width - natural.width).abs() > 0.5 {
            problems.push(format!(
                "width {:.2} != natural {:.2} (clamped)",
                actual.width, natural.width
            ));
        }
        if actual.height != natural.height {
            problems.push(format!(
                "height {:.2} != natural {:.2}",
                actual.height, natural.height
            ));
        }
        if actual.x + actual.width > viewport_width + 0.5 {
            problems.push(format!(
                "right edge {:.2} exceeds the viewport's {:.2}",
                actual.x + actual.width,
                viewport_width
            ));
        }

        if problems.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "{context}: label {label:?} {actual:?} (natural {natural:?}): {}",
                problems.join("; ")
            ))
        }
    }

    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
                  Linux CI runner (Task 108 A1 §4) — the widths this guard measures would be \
                  some other font's on macOS/Windows"
    )]
    fn every_label_fits_its_control_across_the_matrix() {
        let mut checked = 0usize;
        let mut failures: Vec<String> = Vec::new();

        for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            for &zoom_percent in &[100.0_f32, 150.0_f32] {
                for &width in &[800.0_f32, 1280.0_f32] {
                    for selection_mode in [false, true] {
                        let mut state = AppState::new(AppConfig::default());
                        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
                        install_one_project_per_status(&mut state);
                        state.selection_mode = selection_mode;

                        // RFC-071 D11/`main.rs`'s own `.scale_factor` hook:
                        // a real window at `zoom_percent` offers the view
                        // tree a *logical* area shrunk from its physical
                        // size, and `width_mode` is derived from that same
                        // logical width — not the physical one — so a
                        // physically-1280px window at 150% zoom still gets
                        // the Compact composition, exactly as it would in
                        // a real window.
                        let logical = crate::headless::logical_size_at_zoom(
                            Size::new(width, 720.0),
                            zoom_percent,
                        );
                        state.width_mode = WidthMode::from_width(logical.width);

                        let context = format!(
                            "locale={locale:?} zoom={zoom_percent}% width={width} \
                             selection_mode={selection_mode} width_mode={:?}",
                            state.width_mode
                        );

                        let mut ui =
                            crate::headless::simulator(crate::view::app_view(&state), logical);
                        let mut reference = reference_simulator(&state);

                        let mut check = |label: &str, failures: &mut Vec<String>| {
                            if let Err(e) =
                                check_label(&mut ui, &mut reference, label, logical.width, &context)
                            {
                                failures.push(e);
                            }
                        };

                        // RFC-073 Amendment A6 §1: Compact shows every
                        // status filter directly now, in the same wrapping
                        // row Standard uses — the three-chip split and the
                        // "⋯" disclosure that used to hide the rest are
                        // gone, so there is no longer a Compact-only
                        // narrower list here.
                        let chip_keys: &[(&str, &str)] = &[
                            ("filter.needs_help", "1"),
                            ("filter.dirty", "2"),
                            ("filter.behind", "3"),
                            ("filter.ahead", "4"),
                            ("filter.all_set", "5"),
                        ];
                        for (key, count) in chip_keys {
                            let label = state.t(key).to_owned();
                            check(&label, &mut failures);
                            check(count, &mut failures);
                            checked += 2;
                        }

                        // RFC-073 Amendment A6 §1: Compact's "Arrange" is
                        // Standard's own control now — the same label, the
                        // same catalog key, no more bare "▾" glyph to check
                        // instead.
                        let arrange = state.t("dashboard.arrange").to_owned();
                        check(&arrange, &mut failures);
                        checked += 1;

                        let select = state.t("plain.selection.enter").to_owned();
                        check(&select, &mut failures);
                        checked += 1;

                        let resolve = state.t("dashboard.resolve").to_owned();
                        check(&resolve, &mut failures);
                        checked += 1;

                        // RFC-074 Stage 2 D1/D2: the toolbar's own "Get
                        // latest safely", shown here since the fixture
                        // always gives three projects "Updates available"
                        // — but never in selection mode, where the
                        // selection bar's own same-text button (checked
                        // below) is the one actually drawn, so the two
                        // never coexist for `find` to confuse.
                        //
                        // **Seen failing first**, confirmed directly:
                        // without `toolbar.rs`'s own `.wrap()` on the
                        // controls row (the button pushed onto a fixed,
                        // non-wrapping row instead), this exact case —
                        // `locale=En/Ja zoom=150% width=800 Compact` —
                        // failed, the button clamped to a third of its
                        // natural width (`"Get latest safely"` 35.75px
                        // against a natural 119.57px; `"安全に最新を取得"`
                        // 61.33px against 128.00px). Reverted before this
                        // test was committed; the shipped row wraps.
                        if !selection_mode {
                            let toolbar_get_latest = state.t("plain.get_latest").to_owned();
                            check(&toolbar_get_latest, &mut failures);
                            checked += 1;
                        }

                        // The selection-mode action bar (`selection_bar.rs`):
                        // five buttons, shown only while `selection_mode`.
                        if selection_mode {
                            for key in [
                                "plain.check_for_updates",
                                "plain.get_latest",
                                "plain.save_release_point",
                                "plain.change_work_area",
                                "plain.exit_selection",
                            ] {
                                let label = state.t(key).to_owned();
                                check(&label, &mut failures);
                                checked += 1;
                            }
                        }
                    }
                }
            }
        }

        assert!(checked > 0, "the matrix must check at least one label");
        eprintln!("label_overflow_guard: checked {checked} label/control pairs");
        assert!(
            failures.is_empty(),
            "{} of {checked} label/control pairs were clamped or off-screen:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// Task 118: Get latest safely's plan review used to lay a dirty
    /// project's note in a third, narrow column (`3 : 2 : 3` FillPortion),
    /// squeezed further when the middle column held the two disposition
    /// buttons. Japanese has no spaces to break at, so the note wrapped
    /// mid-word — 0.34.0's committed Store image shows 「み」 alone on its
    /// own line. The fix gives the note its own full-width line beneath the
    /// row, aligned with the project name.
    ///
    /// **What this checks, without reaching into `OverlayWidth`'s private
    /// resolved-pixel math (RFC-053 D2/D3 deliberately hides it even from
    /// this crate):** the note's own left edge must sit at the same `x` as
    /// the project name's — true only when the note is the sole content of
    /// its own line, not a sibling column starting partway across the row.
    /// A column position is a strictly stronger signal than a width
    /// threshold would be: no dirty-code accident makes it line up by
    /// coincidence, where a width-based margin might, and unlike a width
    /// check it needs no "natural" reference at all — comparing a
    /// `Length::Fill` text's rendered width against its own unconstrained
    /// render is not meaningful in the first place, since a `Fill` text's
    /// bounds reflect the box it was given, not its glyph content, at any
    /// size. The right edge is still checked against the viewport, the same
    /// overflow check [`check_label`] makes for a button.
    ///
    /// **Seen failing first** against the pre-fix view (the x-alignment
    /// assertion failed: the note's `x` sat well to the right of the
    /// project name's, at the old middle column's own width plus spacing).
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
                  Linux CI runner (Task 108 A1 §4) — the widths this guard measures would be \
                  some other font's on macOS/Windows"
    )]
    fn the_plan_reviews_note_gets_its_own_full_width_line() {
        use crate::state::sync::SyncPhase;
        use knotra_vcs::{
            OperationId, ProjectId, SmartPullDisposition, SmartPullPlan, SmartPullPlanEntry,
        };

        let mut checked = 0usize;
        let mut failures: Vec<String> = Vec::new();

        for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            for &zoom_percent in &[100.0_f32, 150.0_f32] {
                for &width in &[800.0_f32, 1280.0_f32] {
                    let mut state = AppState::new(AppConfig::default());
                    state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);

                    // `pull_modal`'s `AwaitingConfirm` entries carry their
                    // own `project_name` directly; no workspace lookup
                    // needed (unlike `sync.retry_exclusions`, untouched
                    // here).
                    state.sync.phase = SyncPhase::AwaitingConfirm(SmartPullPlan {
                        id: OperationId::new(),
                        entries: vec![SmartPullPlanEntry {
                            project_id: ProjectId::new(),
                            project_name: "billing-service".to_owned(),
                            is_dirty: true,
                            has_conflict: false,
                            skip_reason: None,
                            disposition: SmartPullDisposition::FetchOnly,
                        }],
                    });

                    let logical = crate::headless::logical_size_at_zoom(
                        Size::new(width, 720.0),
                        zoom_percent,
                    );
                    state.window_width = logical.width;

                    let context = format!("locale={locale:?} zoom={zoom_percent}% width={width}");

                    let note = state.t("plain.get_latest.note_uncommitted").to_owned();
                    let project_name = "billing-service";

                    let mut ui = crate::headless::simulator(
                        crate::view::overlays::pull_modal(&state),
                        logical,
                    );

                    let project_bounds = ui
                        .find(project_name)
                        .unwrap_or_else(|e| {
                            panic!("{context}: project name {project_name:?} not found: {e}")
                        })
                        .bounds();
                    let note_bounds = ui
                        .find(note.as_str())
                        .unwrap_or_else(|e| panic!("{context}: note {note:?} not found: {e}"))
                        .bounds();

                    let mut problems = Vec::new();
                    if (note_bounds.x - project_bounds.x).abs() > 1.0 {
                        problems.push(format!(
                            "note.x {:.2} != project name's x {:.2} (not on its own full-width \
                             line)",
                            note_bounds.x, project_bounds.x
                        ));
                    }
                    if note_bounds.x + note_bounds.width > logical.width + 0.5 {
                        problems.push(format!(
                            "right edge {:.2} exceeds the viewport's {:.2}",
                            note_bounds.x + note_bounds.width,
                            logical.width
                        ));
                    }
                    if !problems.is_empty() {
                        failures.push(format!("{context}: {}", problems.join("; ")));
                    }
                    checked += 1;
                }
            }
        }

        assert!(checked > 0, "the matrix must check at least one case");
        eprintln!("label_overflow_guard: checked {checked} plan-review note cases");
        assert!(
            failures.is_empty(),
            "{} of {checked} cases squeezed the note:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// RFC-073 A8 handoff Amendment A1 §1: the four release-blocker texts
    /// are longer now, and measured here in their own real shape — the
    /// `FillPortion(3)` column beside a status badge and the project
    /// name's own `FillPortion(2)` column, inside the Save release point
    /// dialog (`view::overlays::tag_modal`'s `ValidationReady` rows) —
    /// not the single full-width `ParagraphCase` shape
    /// `no_japanese_description_strands_a_word_on_its_last_line` below
    /// uses for a different family of texts. Unlike [`check_label`], a
    /// blocker text is allowed to wrap: the handoff's own words are "they
    /// wrap inside their column … and push nothing out of the window", so
    /// this checks the text sits after the project name's own column (no
    /// horizontal overlap) and that neither its right nor its bottom edge
    /// exceeds the window — never that its height matches an unwrapped
    /// reference.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
                  Linux CI runner (Task 108 A1 §4) — the widths this guard measures would be \
                  some other font's on macOS/Windows"
    )]
    fn every_release_blocker_text_fits_its_real_column() {
        use crate::state::freezer::FreezerPhase;
        use knotra_vcs::model::operation::{
            FreezeBlocker, FreezeValidation, FreezeValidationEntry,
        };
        use knotra_vcs::model::status::{
            RemoteStatus, RepositoryIdentity, VcsKind, WorkingTreeStatus,
        };
        use knotra_vcs::{ProjectId, ProjectStatus, WorkspaceStatus};

        let mut checked = 0usize;
        let mut failures: Vec<String> = Vec::new();

        // The fourth entry (jj, uncommitted) needs a real `ProjectStatus`
        // so `project_vcs_kind` reads `Jujutsu` back, not its own `Git`
        // fallback — the one condition Amendment A1 §1 makes the
        // uncommitted text differ by.
        let jj_id = ProjectId::new();

        for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            state.workspace_status = Some(WorkspaceStatus {
                projects: vec![ProjectStatus {
                    project_id: jj_id.clone(),
                    identity: RepositoryIdentity {
                        path: "/tmp/jj-project".into(),
                        vcs_kind: VcsKind::Jujutsu,
                    },
                    context: None,
                    remote: RemoteStatus::default(),
                    working_tree: WorkingTreeStatus::default(),
                    conflict: knotra_vcs::model::status::ConflictStatus::default(),
                    refreshed_at: jiff::Timestamp::now(),
                    read_error: None,
                }],
                last_refresh: None,
            });

            let entries = vec![
                FreezeValidationEntry {
                    project_id: ProjectId::new(),
                    project_name: "billing-service".to_owned(),
                    notes: vec![],
                    blockers: vec![FreezeBlocker::UnresolvedConflict],
                },
                FreezeValidationEntry {
                    project_id: ProjectId::new(),
                    project_name: "docs-site".to_owned(),
                    notes: vec![],
                    blockers: vec![FreezeBlocker::ReadyToFinish],
                },
                FreezeValidationEntry {
                    project_id: ProjectId::new(),
                    project_name: "web-frontend".to_owned(),
                    notes: vec![],
                    blockers: vec![FreezeBlocker::UncommittedChanges],
                },
                FreezeValidationEntry {
                    project_id: jj_id.clone(),
                    project_name: "mobile-app".to_owned(),
                    notes: vec![],
                    blockers: vec![FreezeBlocker::UncommittedChanges],
                },
            ];
            state.freezer.phase = FreezerPhase::ValidationReady(FreezeValidation {
                freeze_name: "v1.0.0".to_owned(),
                entries,
            });

            let texts = [
                (
                    "billing-service",
                    state.t("plain.release.blocker_needs_choice").to_owned(),
                ),
                (
                    "docs-site",
                    state.t("plain.release.blocker_ready_to_finish").to_owned(),
                ),
                (
                    "web-frontend",
                    state.t("plain.release.blocker_uncommitted").to_owned(),
                ),
                (
                    "mobile-app",
                    state.t("plain.release.blocker_uncommitted_jj").to_owned(),
                ),
            ];

            for &zoom_percent in &[100.0_f32, 150.0_f32] {
                for &width in &[800.0_f32, 1280.0_f32] {
                    let height = if width >= 1280.0 { 720.0 } else { 600.0 };
                    let logical = crate::headless::logical_size_at_zoom(
                        Size::new(width, height),
                        zoom_percent,
                    );
                    state.window_width = logical.width;

                    let context = format!("locale={locale:?} zoom={zoom_percent}% width={width}");

                    let mut ui = crate::headless::simulator(
                        crate::view::overlays::tag_modal(&state),
                        logical,
                    );

                    for (project_name, blocker_text) in &texts {
                        let name_bounds = ui
                            .find(*project_name)
                            .unwrap_or_else(|e| {
                                panic!("{context}: project name {project_name:?} not found: {e}")
                            })
                            .bounds();
                        let blocker_bounds = ui
                            .find(blocker_text.as_str())
                            .unwrap_or_else(|e| {
                                panic!(
                                    "{context}: blocker text {blocker_text:?} (project \
                                     {project_name:?}) not found: {e}"
                                )
                            })
                            .bounds();

                        let mut problems = Vec::new();
                        if blocker_bounds.x < name_bounds.x + name_bounds.width - 0.5 {
                            problems.push(format!(
                                "blocker text x {:.2} overlaps the project name's own column \
                                 (x {:.2}, width {:.2})",
                                blocker_bounds.x, name_bounds.x, name_bounds.width
                            ));
                        }
                        if blocker_bounds.x + blocker_bounds.width > logical.width + 0.5 {
                            problems.push(format!(
                                "right edge {:.2} exceeds the window's {:.2}",
                                blocker_bounds.x + blocker_bounds.width,
                                logical.width
                            ));
                        }
                        if blocker_bounds.y + blocker_bounds.height > logical.height + 0.5 {
                            problems.push(format!(
                                "bottom edge {:.2} exceeds the window's {:.2}",
                                blocker_bounds.y + blocker_bounds.height,
                                logical.height
                            ));
                        }
                        if !problems.is_empty() {
                            failures.push(format!(
                                "{context}: {project_name:?} ({blocker_text:?}): {}",
                                problems.join("; ")
                            ));
                        }
                        checked += 1;
                    }
                }
            }
        }

        assert!(
            checked > 0,
            "the matrix must check at least one blocker text"
        );
        eprintln!("label_overflow_guard: checked {checked} release-blocker text cases");
        assert!(
            failures.is_empty(),
            "{} of {checked} release-blocker texts overflowed their real column:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// RFC-073 Amendment A7 §1: the detail panel's own three Actions
    /// buttons — Refresh, Check for updates, Remove from workspace.
    /// Review 288 §2 found "Check for updates" (Stage 4's renaming of
    /// "Fetch") wrapped onto a second line *inside* its own button and was
    /// cut off, sharing one row with Refresh at 1280×900, English, zoom
    /// 100%.
    ///
    /// **Its own test, not folded into the matrix above.** The detail
    /// panel renders as a fixed-300px side panel *beside* the dashboard
    /// (`view.rs`), so opening it inside the existing matrix's loop would
    /// have shrunk the dashboard's own available width by 300px on every
    /// iteration — a confounding variable the dashboard's own checks were
    /// never written to tolerate, confirmed directly: doing exactly that
    /// first produced 24 failures, nearly all of them pre-existing
    /// dashboard controls (`Arrange`, `Select`, `Choose resolution`, the
    /// whole selection-mode action bar) newly clamped or pushed off-screen
    /// by the narrower width, not the one real defect this amendment
    /// fixes. This test instead renders the full app view with the panel
    /// open and nothing else competing for its own fixed width, which
    /// does not vary with the outer window at all — `width` is still
    /// swept here only because the handoff asks for "each window width at
    /// which the panel is drawn", not because the panel's own content is
    /// expected to differ by it.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
                  Linux CI runner (Task 108 A1 §4) — the widths this guard measures would be \
                  some other font's on macOS/Windows"
    )]
    fn every_detail_panel_action_label_fits_its_button() {
        use crate::state::detail_panel::DetailPanelState;

        // The panel's own ancestor is a fixed `Length::Fixed(300.0)`
        // container (`detail_panel.rs`), unaffected by the outer window
        // size — so `reference_simulator`'s own trick (render the same
        // view at a 4000×2000 window to let a normally-squeezed label
        // reach its natural width) does not work here: at *any* outer
        // size, the panel's own content area is the same 268px, so a
        // clamped/wrapped label would render identically "clamped" in
        // both the real check and its own reference, comparing a bug
        // against itself and finding no difference. Confirmed directly:
        // written first against `reference_simulator`, this test passed
        // even against the pre-fix code — a false negative, not a real
        // pass. The reference here instead builds the same button in
        // total isolation (no panel, no row, no window-size constraint at
        // all) so its label is genuinely free to reach its own natural
        // width.
        fn reference_bounds(label: &str) -> iced_test::core::Rectangle {
            let button: iced::widget::Button<'static, (), iced::Theme, iced::Renderer> =
                iced::widget::button(knotra_ui::widget::centered_button_label(
                    iced::widget::text(label.to_owned()),
                ))
                .height(iced::Length::Fixed(knotra_ui::widget::BUTTON_HEIGHT))
                .padding([0.0, 18.0]);
            let mut sim = crate::headless::simulator(button, REFERENCE_SIZE);
            sim.find(label)
                .unwrap_or_else(|e| panic!("reference label {label:?} not found: {e}"))
                .bounds()
        }

        let mut checked = 0usize;
        let mut failures: Vec<String> = Vec::new();

        for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            for &zoom_percent in &[100.0_f32, 150.0_f32] {
                for &width in &[800.0_f32, 1280.0_f32] {
                    let mut state = AppState::new(AppConfig::default());
                    state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
                    install_one_project_per_status(&mut state);
                    let project_id = state
                        .workspace
                        .as_ref()
                        .and_then(|ws| ws.projects.first())
                        .map(|p| p.id.clone())
                        .expect("install_one_project_per_status adds at least one project");
                    state.detail_panel = DetailPanelState {
                        open_project_id: Some(project_id),
                        ..Default::default()
                    };

                    let logical = crate::headless::logical_size_at_zoom(
                        Size::new(width, 720.0),
                        zoom_percent,
                    );
                    state.width_mode = WidthMode::from_width(logical.width);

                    let context = format!(
                        "locale={locale:?} zoom={zoom_percent}% width={width} (detail panel)"
                    );

                    // The panel alone, not the full `app_view` — the
                    // header shows its own "Refresh"/「再読み込み」 control
                    // since Stage 4 (`plain.check_now`, a *different*
                    // catalog key with the same literal text as this
                    // panel's own `detail.refresh`), and `Simulator::find`
                    // has no way to pick which of two same-text matches is
                    // the one under test — confirmed directly: through
                    // `app_view`, "Refresh" intermittently matched the
                    // header's own control instead (only at width=1280,
                    // the Standard/Wide band where the header shows a text
                    // label, not just an icon), giving a false failure
                    // this isolated render does not have.
                    let panel = crate::view::detail_panel::view(&state)
                        .expect("detail_panel.open_project_id is set above");
                    let mut ui = crate::headless::simulator(panel, logical);

                    for key in [
                        "detail.refresh",
                        "detail.fetch",
                        "detail.remove_from_workspace",
                    ] {
                        let label = state.t(key).to_owned();
                        let natural = reference_bounds(&label);
                        let actual = ui
                            .find(label.as_str())
                            .unwrap_or_else(|e| panic!("{context}: label {label:?} not found: {e}"))
                            .bounds();

                        let mut problems = Vec::new();
                        if (actual.width - natural.width).abs() > 0.5 {
                            problems.push(format!(
                                "width {:.2} != natural {:.2} (clamped)",
                                actual.width, natural.width
                            ));
                        }
                        if actual.height != natural.height {
                            problems.push(format!(
                                "height {:.2} != natural {:.2}",
                                actual.height, natural.height
                            ));
                        }
                        if actual.x + actual.width > logical.width + 0.5 {
                            problems.push(format!(
                                "right edge {:.2} exceeds the viewport's {:.2}",
                                actual.x + actual.width,
                                logical.width
                            ));
                        }
                        if !problems.is_empty() {
                            failures.push(format!(
                                "{context}: label {label:?} {actual:?} (natural {natural:?}): {}",
                                problems.join("; ")
                            ));
                        }
                        checked += 1;
                    }
                }
            }
        }

        assert!(checked > 0, "the matrix must check at least one label");
        eprintln!("label_overflow_guard: checked {checked} detail-panel label/control pairs");
        assert!(
            failures.is_empty(),
            "{} of {checked} detail-panel label/control pairs were clamped or off-screen:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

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
                  Linux CI runner (Task 108 A1 §4) — the widths this guard measures would be \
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
                    let logical = crate::headless::logical_size_at_zoom(
                        Size::new(width, 900.0),
                        zoom_percent,
                    );
                    state.window_width = logical.width;

                    let context = format!("locale={locale:?} zoom={zoom_percent}% width={width}");

                    let mut ui = crate::headless::simulator(
                        crate::view::overlays::pull_modal(&state),
                        logical,
                    );
                    let mut reference = crate::headless::simulator(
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
                  Linux CI runner (Task 108 A1 §4) — the widths this guard measures would be \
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
                    let logical = crate::headless::logical_size_at_zoom(
                        Size::new(width, 900.0),
                        zoom_percent,
                    );
                    state.width_mode = WidthMode::from_width(logical.width);

                    let context = format!("locale={locale:?} zoom={zoom_percent}% width={width}");

                    let mut ui = crate::headless::simulator(crate::view::app_view(&state), logical);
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
    /// fix is still verified, by a real screenshot
    /// (`.git-exclude/evidence/rfc-076-stage-2/`), not by this test.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
                  Linux CI runner (Task 108 A1 §4) — the widths this guard measures would be \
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
                step: AddProjectStep::Search(SearchState::new(
                    std::path::PathBuf::from("/tmp/src"),
                    1,
                )),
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
                        let logical = crate::headless::logical_size_at_zoom(
                            Size::new(width, 900.0),
                            zoom_percent,
                        );
                        let mut state = if is_running {
                            running_state(locale)
                        } else {
                            done_state(locale)
                        };
                        // Task 145 §2: `window_width` alone used to be set
                        // here, leaving `window_height` at `AppState::new`'s
                        // default (720) regardless of `zoom_percent` — a
                        // state no real resize ever reaches (both fields
                        // always move together). Harmless before this task:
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
                        state.window_width = logical.width;
                        state.window_height = logical.height;

                        let context = format!(
                            "locale={locale:?} zoom={zoom_percent}% width={width} label={label:?}"
                        );

                        let mut ui =
                            crate::headless::simulator(crate::view::app_view(&state), logical);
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
    /// own right edge at a narrow width (`task-142/b/19`). Fixed (RFC-033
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
        let logical = crate::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);

        for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            let mut state = unavailable_state(locale);
            state.window_width = logical.width;
            state.window_height = logical.height;
            let details_label = state.t("plain.activity.details").to_owned();

            let context = format!("locale={locale:?} width={}", logical.width);
            let mut ui = crate::headless::simulator(crate::view::app_view(&state), logical);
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

    /// RFC-033 Amendment A6, K1: Review 364 found Amendment A4/J2's own
    /// premise false. `can_delete` (`shell.rs:381`) is exactly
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

            let mut ui = crate::headless::simulator(crate::view::app_view(&state), logical);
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

            let mut ui = crate::headless::simulator(crate::view::app_view(&state), logical);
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

    /// Task 122 §2: extends this guard from button/chip labels to every
    /// description/note paragraph — any UI text long enough to wrap, where
    /// Japanese (no spaces to break at) can strand one short word alone on
    /// the wrapped text's own last line (Review 305 F3: Settings'
    /// file-change description, 「す。」 alone on its own second line).
    ///
    /// **The instrument.** `Simulator::find` gives a paragraph's own
    /// *rendered* width — its real column, after the real layout — but not
    /// its wrapped line boundaries (no public API exposes those from a
    /// live widget tree). So each case renders the real screen first to
    /// read that one real number, `bounds.width`, then builds a second,
    /// independent `Paragraph` (the same `iced::Renderer`-backed, tiny-skia
    /// type every headless test already uses, Task 123) at exactly that
    /// width with the same font/size/line-height/wrapping the real
    /// `text(...)` call uses, and reads its wrapped lines back from
    /// `cosmic_text::Buffer::layout_runs()` (re-exported at
    /// `iced::advanced::graphics::text::cosmic_text`) — each run's own
    /// `text`/glyph `start`/`end` gives the exact substring that landed on
    /// that line, not a pixel-band guess. Confirmed against the known
    /// defect directly before writing this: at Ja/150%/800px, Settings'
    /// `fs_watch_hint` measures a 479.5px column and wraps onto two lines
    /// ending "…プロジェクト" / "…再読み込みします。" (13 chars) — not
    /// stranded at today's measurement, a width this exact for a reason
    /// this guard does not need to know (RFC-065/RFC-073 layout changes
    /// since Review 305 F3's own screenshot).
    ///
    /// **Scope**, surveyed directly across every file under `view/`,
    /// `view/overlays/`, `view/dashboard/` for a `text(state.t(...))` call
    /// styled `body`/`body_small` that is explanatory prose, not a
    /// title/button/chip/badge/field-label/placeholder: Settings (zoom
    /// help, the file-watch hint), Add Project (both step instructions),
    /// Remove project, Workspace delete (both of its own two sentences),
    /// the empty-workspace welcome text, Get latest safely (the preparing
    /// hint, and all five bounded skip-reason notes), Change work area
    /// (the loading hint, "already current", and all five confirm-step
    /// cautions), Save release point (the saving hint, both impact-panel
    /// notes, the share offer), and Resolve conflict (the instruction, no
    /// unresolved files, the working hint, the stop-confirmation body).
    ///
    /// **Left out, and why:** `history.rs`'s recovery hints and
    /// `changelog.rs`'s per-project result lines splice in raw,
    /// un-translated VCS/error text the catalog never touches (confirmed
    /// directly in `knotra-vcs`) or an open-ended project-name/error tail —
    /// neither is a fixed string this instrument can enumerate, the same
    /// reason `detail_panel.rs`'s own `commits_error` is out of scope.
    /// `plain.what_will_happen` (Get latest safely) is a column header, not
    /// a description — confirmed by reading its own row (beside
    /// `plain.project`, the other column's header). `activity_strip.rs`
    /// and `command_palette.rs` hold only single-line status/snackbar
    /// text, never a wrapping paragraph.
    ///
    /// **Task 124**: four cases (`settings.fs_watch_hint`,
    /// `workspace.delete.body_suffix`, `plain.empty.welcome_body`,
    /// `plain.switch.dirty_hint`) strand a word with today's Japanese text
    /// and no layout fix available (each already renders at its own full
    /// available width — confirmed by reading the surrounding view code).
    /// Task 122 pinned these in a named, self-checking
    /// `KNOWN_PENDING_REWORDING` allowlist while awaiting the owner's own
    /// wording (Review 303: a list of accepted defects is exactly what a
    /// suite must not keep, so Review 312 §2 asked for the list itself to
    /// go once the words landed). The owner's wording (Review 312 §3)
    /// fixes all four; the allowlist and its own forcing-function code are
    /// gone — this assertion has no exception.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "renders and re-lays-out text — the pinned faces (Noto Sans, Noto Sans CJK \
                  JP) are installed only on the Linux CI runner (Task 108 A1 §4)"
    )]
    fn no_japanese_description_strands_a_word_on_its_last_line() {
        use crate::state::conflict_ops::ConflictPhase;
        use crate::state::context::ContextPhase;
        use crate::state::freezer::FreezerPhase;
        use crate::state::sync::SyncPhase;
        use crate::view;
        use iced::Element;
        use iced::advanced::text::{Paragraph as _, Text};
        use knotra_vcs::model::operation::SmartPullSkipReason;
        use knotra_vcs::{
            ConflictMarker, ConflictedFile, ContextCandidate, ContextList, ContextTarget,
            FreezeResult, FreezeValidation, OperationId, ProjectConflictDetail, ProjectId,
            SmartPullDisposition, SmartPullPlan, SmartPullPlanEntry, Workspace,
        };

        type Msg = crate::message::Message;

        /// A case's own `setup` always starts a project with this id, so
        /// `render` (which cannot capture a value `setup` computed — both
        /// are plain `fn`, not closures, the same reason `headless.rs`'s
        /// own helpers stay free functions) can re-derive the same id
        /// deterministically rather than needing it passed in.
        fn fixed_project_id() -> ProjectId {
            ProjectId(uuid::Uuid::nil())
        }

        /// A `'static` handle to the same id, for `resolve_panel`'s own
        /// second argument, whose lifetime ties to the `Element` this
        /// `fn`-typed `render` must return — a fresh local `ProjectId`
        /// does not live long enough to borrow from; a `'static` one does.
        fn fixed_project_id_static() -> &'static ProjectId {
            static ID: std::sync::OnceLock<ProjectId> = std::sync::OnceLock::new();
            ID.get_or_init(fixed_project_id)
        }

        /// RFC-076 stage 2: a `Search` step with its list shown, one
        /// ticked row (so the reassurance/stopped-line branch — only
        /// reached when the outcome is not "nothing found" — renders),
        /// and `stopped` as given.
        fn one_found_row_search_dialog(
            stopped: Option<crate::state::add_project_search::SearchStopReason>,
        ) -> crate::state::AddProjectDialog {
            use crate::state::add_project_search::{
                FoundRow, SearchOutcome, SearchPhase, SearchState,
            };

            let mut search = SearchState::new(std::path::PathBuf::from("/tmp/src"), 1);
            search.phase = SearchPhase::Done(SearchOutcome {
                found: vec![FoundRow {
                    relative_path: std::path::PathBuf::from("project-a"),
                    kind: knotra_vcs::VcsKind::Git,
                    name: "project-a".to_owned(),
                    ticked: true,
                }],
                stopped,
                ..Default::default()
            });
            crate::state::AddProjectDialog {
                step: crate::state::AddProjectStep::Search(search),
                ..Default::default()
            }
        }

        struct ParagraphCase {
            name: &'static str,
            setup: fn(&mut AppState),
            render: fn(&AppState) -> Element<'_, Msg>,
            content: fn(&AppState) -> String,
        }

        let cases: &[ParagraphCase] = &[
            ParagraphCase {
                name: "Settings: zoom help",
                setup: |_state| {},
                render: |state| view::settings::view(state),
                content: |state| state.t("settings.zoom_help").to_owned(),
            },
            ParagraphCase {
                name: "Settings: file-watch hint",
                setup: |state| state.settings_advanced_open = true,
                render: |state| view::settings::view(state),
                content: |state| state.t("settings.fs_watch_hint").to_owned(),
            },
            ParagraphCase {
                name: "Add Project: step 1 instruction",
                setup: |state| {
                    state.add_project_dialog = Some(crate::state::AddProjectDialog::default());
                },
                render: |state| view::add_project_modal::view(state).expect("dialog must be open"),
                content: |state| state.t("plain.add_project.step1_instruction").to_owned(),
            },
            ParagraphCase {
                name: "Add Project: step 2 instruction",
                setup: |state| {
                    state.add_project_dialog = Some(crate::state::AddProjectDialog {
                        step: crate::state::AddProjectStep::NameProject,
                        ..Default::default()
                    });
                },
                render: |state| view::add_project_modal::view(state).expect("dialog must be open"),
                content: |state| state.t("plain.add_project.step2_instruction").to_owned(),
            },
            ParagraphCase {
                name: "Add Project search: reassurance",
                setup: |state| {
                    state.add_project_dialog =
                        Some(one_found_row_search_dialog(/* stopped */ None));
                },
                render: |state| view::add_project_modal::view(state).expect("dialog must be open"),
                content: |state| state.t("plain.add_project.search.reassurance").to_owned(),
            },
            ParagraphCase {
                name: "Add Project search: stopped by the user",
                setup: |state| {
                    state.add_project_dialog = Some(one_found_row_search_dialog(Some(
                        crate::state::add_project_search::SearchStopReason::User,
                    )));
                },
                render: |state| view::add_project_modal::view(state).expect("dialog must be open"),
                content: |state| state.t("plain.add_project.search.stopped_user").to_owned(),
            },
            ParagraphCase {
                name: "Add Project search: stopped by the limit",
                setup: |state| {
                    state.add_project_dialog = Some(one_found_row_search_dialog(Some(
                        crate::state::add_project_search::SearchStopReason::Limit,
                    )));
                },
                render: |state| view::add_project_modal::view(state).expect("dialog must be open"),
                content: |state| {
                    view::add_project_modal::compose_count(
                        state.t("plain.add_project.search.stopped_limit"),
                        knotra_vcs::scan::ScanLimits::default().max_folders,
                    )
                },
            },
            ParagraphCase {
                name: "Remove project: body",
                setup: |state| {
                    state.confirm_remove_dialog = Some(crate::state::ConfirmRemoveDialog {
                        project_id: fixed_project_id(),
                        project_name: "billing-service".to_owned(),
                    });
                },
                render: |state| {
                    view::remove_project_dialog::view(state).expect("dialog must be open")
                },
                content: |state| state.t("plain.remove.body").to_owned(),
            },
            ParagraphCase {
                name: "Workspace delete: body sentence",
                setup: |state| {
                    state.all_workspaces =
                        vec![Workspace::new("billing-service"), Workspace::new("other")];
                    state.workspace_mgr.confirm_delete =
                        Some(crate::state::workspace_mgr::DeleteWorkspaceDialog {
                            workspace_id: state.all_workspaces[0].id,
                            workspace_name: "billing-service".to_owned(),
                            project_count: 3,
                            error: None,
                        });
                },
                render: |state| view::workspace_manager::view(state).expect("dialog must be open"),
                content: |state| {
                    view::workspace_manager::delete_body_text(state, "billing-service")
                },
            },
            ParagraphCase {
                name: "Workspace delete: project count sentence",
                setup: |state| {
                    state.all_workspaces =
                        vec![Workspace::new("billing-service"), Workspace::new("other")];
                    state.workspace_mgr.confirm_delete =
                        Some(crate::state::workspace_mgr::DeleteWorkspaceDialog {
                            workspace_id: state.all_workspaces[0].id,
                            workspace_name: "billing-service".to_owned(),
                            project_count: 3,
                            error: None,
                        });
                },
                render: |state| view::workspace_manager::view(state).expect("dialog must be open"),
                content: |state| view::workspace_manager::delete_project_count_text(state, 3),
            },
            ParagraphCase {
                name: "Dashboard: empty-workspace welcome",
                setup: |state| state.workspace = Some(Workspace::new("Empty")),
                render: |state| view::app_view(state),
                content: |state| state.t("plain.empty.welcome_body").to_owned(),
            },
            ParagraphCase {
                name: "Get latest safely: preparing hint",
                setup: |_state| {},
                render: |state| view::overlays::pull_modal(state),
                content: |state| state.t("plain.get_latest.preparing_hint").to_owned(),
            },
            ParagraphCase {
                name: "Get latest safely: skip reason (deselected)",
                setup: |state| {
                    state.sync.phase = SyncPhase::AwaitingConfirm(SmartPullPlan {
                        id: OperationId::new(),
                        entries: vec![SmartPullPlanEntry {
                            project_id: fixed_project_id(),
                            project_name: "billing-service".to_owned(),
                            is_dirty: false,
                            has_conflict: false,
                            skip_reason: Some(SmartPullSkipReason::Deselected),
                            disposition: SmartPullDisposition::Excluded,
                        }],
                    });
                },
                render: |state| view::overlays::pull_modal(state),
                content: |state| {
                    state
                        .t(SmartPullSkipReason::Deselected.i18n_key())
                        .to_owned()
                },
            },
            ParagraphCase {
                name: "Get latest safely: skip reason (no upstream)",
                setup: |state| {
                    state.sync.phase = SyncPhase::AwaitingConfirm(SmartPullPlan {
                        id: OperationId::new(),
                        entries: vec![SmartPullPlanEntry {
                            project_id: fixed_project_id(),
                            project_name: "billing-service".to_owned(),
                            is_dirty: false,
                            has_conflict: false,
                            skip_reason: Some(SmartPullSkipReason::NoUpstream),
                            disposition: SmartPullDisposition::Excluded,
                        }],
                    });
                },
                render: |state| view::overlays::pull_modal(state),
                content: |state| {
                    state
                        .t(SmartPullSkipReason::NoUpstream.i18n_key())
                        .to_owned()
                },
            },
            ParagraphCase {
                name: "Get latest safely: skip reason (conflict)",
                setup: |state| {
                    state.sync.phase = SyncPhase::AwaitingConfirm(SmartPullPlan {
                        id: OperationId::new(),
                        entries: vec![SmartPullPlanEntry {
                            project_id: fixed_project_id(),
                            project_name: "billing-service".to_owned(),
                            is_dirty: false,
                            has_conflict: true,
                            skip_reason: Some(SmartPullSkipReason::Conflict),
                            disposition: SmartPullDisposition::Excluded,
                        }],
                    });
                },
                render: |state| view::overlays::pull_modal(state),
                content: |state| state.t(SmartPullSkipReason::Conflict.i18n_key()).to_owned(),
            },
            ParagraphCase {
                name: "Get latest safely: skip reason (status missing)",
                setup: |state| {
                    state.sync.phase = SyncPhase::AwaitingConfirm(SmartPullPlan {
                        id: OperationId::new(),
                        entries: vec![SmartPullPlanEntry {
                            project_id: fixed_project_id(),
                            project_name: "billing-service".to_owned(),
                            is_dirty: false,
                            has_conflict: false,
                            skip_reason: Some(SmartPullSkipReason::MissingStatus),
                            disposition: SmartPullDisposition::Excluded,
                        }],
                    });
                },
                render: |state| view::overlays::pull_modal(state),
                content: |state| {
                    state
                        .t(SmartPullSkipReason::MissingStatus.i18n_key())
                        .to_owned()
                },
            },
            ParagraphCase {
                name: "Get latest safely: skip reason (project not found)",
                setup: |state| {
                    state.sync.phase = SyncPhase::AwaitingConfirm(SmartPullPlan {
                        id: OperationId::new(),
                        entries: vec![SmartPullPlanEntry {
                            project_id: fixed_project_id(),
                            project_name: "billing-service".to_owned(),
                            is_dirty: false,
                            has_conflict: false,
                            skip_reason: Some(SmartPullSkipReason::ProjectNotFound),
                            disposition: SmartPullDisposition::Excluded,
                        }],
                    });
                },
                render: |state| view::overlays::pull_modal(state),
                content: |state| {
                    state
                        .t(SmartPullSkipReason::ProjectNotFound.i18n_key())
                        .to_owned()
                },
            },
            ParagraphCase {
                name: "Change work area: loading hint",
                setup: |state| {
                    state.context_ops.phase = ContextPhase::LoadingList(fixed_project_id())
                },
                render: |state| view::overlays::switch_modal(state),
                content: |state| state.t("plain.switch.loading_hint").to_owned(),
            },
            ParagraphCase {
                name: "Change work area: already current",
                setup: |state| {
                    state.context_ops.phase = ContextPhase::BrowsingList {
                        project_id: fixed_project_id(),
                        list: ContextList {
                            project_id: fixed_project_id(),
                            vcs_kind: knotra_vcs::VcsKind::Git,
                            candidates: vec![ContextCandidate {
                                label: "main".to_owned(),
                                target: ContextTarget::GitLocalBranch {
                                    name: "main".to_owned(),
                                },
                                is_current: true,
                            }],
                            warning: None,
                        },
                        search: String::new(),
                    };
                },
                render: |state| view::overlays::switch_modal(state),
                content: |state| state.t("plain.switch.reason_current").to_owned(),
            },
            ParagraphCase {
                name: "Change work area: confirm caution (unavailable)",
                setup: |state| {
                    state.context_ops.phase = ContextPhase::ConfirmSwitch {
                        project_id: fixed_project_id(),
                        project_name: "billing-service".to_owned(),
                        target: ContextTarget::GitLocalBranch {
                            name: "feature/x".to_owned(),
                        },
                        target_label: "feature/x".to_owned(),
                        is_dirty: false,
                        disabled_reason_key: Some("plain.switch.reason_unavailable"),
                    };
                },
                render: |state| view::overlays::switch_modal(state),
                content: |state| state.t("plain.switch.reason_unavailable").to_owned(),
            },
            ParagraphCase {
                name: "Change work area: confirm caution (conflict)",
                setup: |state| {
                    state.context_ops.phase = ContextPhase::ConfirmSwitch {
                        project_id: fixed_project_id(),
                        project_name: "billing-service".to_owned(),
                        target: ContextTarget::GitLocalBranch {
                            name: "feature/x".to_owned(),
                        },
                        target_label: "feature/x".to_owned(),
                        is_dirty: false,
                        disabled_reason_key: Some("plain.switch.reason_conflict"),
                    };
                },
                render: |state| view::overlays::switch_modal(state),
                content: |state| state.t("plain.switch.reason_conflict").to_owned(),
            },
            ParagraphCase {
                name: "Change work area: confirm caution (dirty, disabled)",
                setup: |state| {
                    state.context_ops.phase = ContextPhase::ConfirmSwitch {
                        project_id: fixed_project_id(),
                        project_name: "billing-service".to_owned(),
                        target: ContextTarget::GitLocalBranch {
                            name: "feature/x".to_owned(),
                        },
                        target_label: "feature/x".to_owned(),
                        is_dirty: true,
                        disabled_reason_key: Some("plain.switch.reason_dirty"),
                    };
                },
                render: |state| view::overlays::switch_modal(state),
                content: |state| state.t("plain.switch.reason_dirty").to_owned(),
            },
            ParagraphCase {
                name: "Change work area: confirm caution (dirty hint)",
                setup: |state| {
                    state.context_ops.phase = ContextPhase::ConfirmSwitch {
                        project_id: fixed_project_id(),
                        project_name: "billing-service".to_owned(),
                        target: ContextTarget::GitLocalBranch {
                            name: "feature/x".to_owned(),
                        },
                        target_label: "feature/x".to_owned(),
                        is_dirty: true,
                        disabled_reason_key: None,
                    };
                },
                render: |state| view::overlays::switch_modal(state),
                content: |state| state.t("plain.switch.dirty_hint").to_owned(),
            },
            ParagraphCase {
                name: "Change work area: confirm caution (no next step)",
                setup: |state| {
                    state.context_ops.phase = ContextPhase::ConfirmSwitch {
                        project_id: fixed_project_id(),
                        project_name: "billing-service".to_owned(),
                        target: ContextTarget::GitLocalBranch {
                            name: "feature/x".to_owned(),
                        },
                        target_label: "feature/x".to_owned(),
                        is_dirty: false,
                        disabled_reason_key: None,
                    };
                },
                render: |state| view::overlays::switch_modal(state),
                content: |state| state.t("plain.no_next_step").to_owned(),
            },
            ParagraphCase {
                name: "Save release point: saving hint",
                setup: |state| state.freezer.phase = FreezerPhase::Executing,
                render: |state| view::overlays::tag_modal(state),
                content: |state| state.t("plain.release.saving_hint").to_owned(),
            },
            ParagraphCase {
                name: "Save release point: impact unchecked",
                setup: |state| {
                    state.freezer.phase = FreezerPhase::ValidationReady(FreezeValidation {
                        freeze_name: "v1.0.0".to_owned(),
                        entries: vec![],
                    });
                    state.freezer.topology_checked = false;
                },
                render: |state| view::overlays::tag_modal(state),
                content: |state| state.t("plain.release.impact_unchecked").to_owned(),
            },
            ParagraphCase {
                name: "Save release point: impact clear",
                setup: |state| {
                    state.freezer.phase = FreezerPhase::ValidationReady(FreezeValidation {
                        freeze_name: "v1.0.0".to_owned(),
                        entries: vec![],
                    });
                    state.freezer.topology_checked = true;
                    state.freezer.impact_warnings = vec![];
                },
                render: |state| view::overlays::tag_modal(state),
                content: |state| state.t("plain.release.impact_clear").to_owned(),
            },
            ParagraphCase {
                name: "Save release point: share offer",
                setup: |state| {
                    state.freezer.phase = FreezerPhase::Done(FreezeResult {
                        freeze_name: "v1.0.0".to_owned(),
                        project_results: vec![],
                        outcome: knotra_vcs::FreezeOutcome::Success,
                    });
                    state.pending_tag_push = Some(crate::state::PendingTagPush {
                        freeze_name: "v1.0.0".to_owned(),
                        project_ids: vec![fixed_project_id()],
                        is_pushing: false,
                    });
                },
                render: |state| view::overlays::tag_modal(state),
                content: |state| state.t("plain.release.share_offer").to_owned(),
            },
            ParagraphCase {
                name: "Resolve conflict: instruction",
                setup: |state| {
                    state.conflict_ops.phase = ConflictPhase::Browsing {
                        project_id: fixed_project_id(),
                        detail: ProjectConflictDetail {
                            project_id: fixed_project_id(),
                            project_name: "billing-service".to_owned(),
                            conflicted_files: vec![ConflictedFile {
                                path: "src/lib.rs".to_owned(),
                                marker: ConflictMarker::BothModified,
                            }],
                            read_error: None,
                        },
                    };
                },
                render: |state| view::overlays::resolve_panel(state, fixed_project_id_static()),
                content: |state| state.t("plain.resolve.instruction").to_owned(),
            },
            ParagraphCase {
                name: "Resolve conflict: no unresolved files",
                setup: |state| {
                    state.conflict_ops.phase = ConflictPhase::Browsing {
                        project_id: fixed_project_id(),
                        detail: ProjectConflictDetail {
                            project_id: fixed_project_id(),
                            project_name: "billing-service".to_owned(),
                            conflicted_files: vec![],
                            read_error: None,
                        },
                    };
                },
                render: |state| view::overlays::resolve_panel(state, fixed_project_id_static()),
                content: |state| state.t("plain.resolve.no_files").to_owned(),
            },
            ParagraphCase {
                name: "Resolve conflict: working hint",
                setup: |state| {
                    state.conflict_ops.phase = ConflictPhase::Operating {
                        project_id: fixed_project_id(),
                        action: "placeholder".to_owned(),
                    };
                },
                render: |state| view::overlays::resolve_panel(state, fixed_project_id_static()),
                content: |state| state.t("plain.resolve.working_hint").to_owned(),
            },
            ParagraphCase {
                name: "Resolve conflict: stop-confirmation body",
                setup: |state| {
                    state.conflict_ops.phase = ConflictPhase::ConfirmStop {
                        project_id: fixed_project_id(),
                        detail: ProjectConflictDetail {
                            project_id: fixed_project_id(),
                            project_name: "billing-service".to_owned(),
                            conflicted_files: vec![ConflictedFile {
                                path: "src/lib.rs".to_owned(),
                                marker: ConflictMarker::BothModified,
                            }],
                            read_error: None,
                        },
                    };
                },
                render: |state| view::overlays::resolve_panel(state, fixed_project_id_static()),
                content: |state| state.t("plain.resolve.stop_confirm_body").to_owned(),
            },
            // RFC-074 Stage 1's own plan summary line is deliberately
            // left out of this guard (unlike the rows above): it is not
            // a flowing paragraph that could strand a word — each of its
            // segments is its own non-wrapping chip (`plan_summary_line`'s
            // own module doc explains why), so there is no "last line" for
            // this guard's own stranding check to apply to. It has its own
            // guard instead: `the_plan_summary_lines_segments_never_wrap_
            // or_clamp`, above.
        ];

        let mut checked = 0usize;
        let mut stranded: Vec<String> = Vec::new();

        for case in cases {
            for &zoom_percent in &[100.0_f32, 150.0_f32] {
                for &width in &[800.0_f32, 1280.0_f32] {
                    let mut state = AppState::new(AppConfig::default());
                    state.catalog =
                        knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
                    (case.setup)(&mut state);

                    let logical = crate::headless::logical_size_at_zoom(
                        Size::new(width, 900.0),
                        zoom_percent,
                    );
                    // RFC-033 Amendment A9 §3 (Review 367 L6): reach this
                    // width the way the app does, through `app::update`'s
                    // own resize handler, so `width_mode` follows it —
                    // never set by hand (as the removed `dashboard::view`
                    // caller below used to, hard-coding `WidthMode::
                    // Standard` at every size).
                    crate::headless::resize(&mut state, logical);

                    let content = (case.content)(&state);
                    let context = format!("{}: zoom={zoom_percent}% width={width}", case.name);

                    let mut ui = crate::headless::simulator((case.render)(&state), logical);
                    let bounds = ui
                        .find(content.as_str())
                        .unwrap_or_else(|e| {
                            panic!("{context}: paragraph {content:?} not found: {e}")
                        })
                        .bounds();

                    let tokens = &state.theme.tokens;
                    let text = Text {
                        content: content.as_str(),
                        bounds: Size::new(bounds.width, f32::INFINITY),
                        size: snora::design::style::text::body_size(tokens),
                        line_height: snora::design::style::text::body_line_height(tokens),
                        font: iced::Font::with_name("Noto Sans"),
                        align_x: iced::advanced::text::Alignment::Default,
                        align_y: iced::alignment::Vertical::Top,
                        shaping: iced::advanced::text::Shaping::Advanced,
                        wrapping: iced::advanced::text::Wrapping::Word,
                    };
                    type P = <iced::Renderer as iced::advanced::text::Renderer>::Paragraph;
                    let paragraph = P::with_text(text);
                    let runs: Vec<_> = paragraph.buffer().layout_runs().collect();
                    let Some(last) = runs.last() else {
                        continue;
                    };
                    let start = last.glyphs.first().map(|g| g.start).unwrap_or(0);
                    let end = last.glyphs.last().map(|g| g.end).unwrap_or(0);
                    let last_line = &last.text[start..end];
                    let char_count = last_line.chars().count();

                    if runs.len() > 1 && char_count <= 3 {
                        stranded.push(format!(
                            "{context}: last line {last_line:?} ({char_count} chars) of {} \
                             total (bounds.width={:.2})",
                            runs.len(),
                            bounds.width
                        ));
                    }
                    checked += 1;
                }
            }
        }

        assert!(checked > 0, "the matrix must check at least one case");
        eprintln!("label_overflow_guard: checked {checked} description/note cases");
        assert!(
            stranded.is_empty(),
            "{} of {checked} cases strand a word alone on the wrapped text's last line:\n{}",
            stranded.len(),
            stranded.join("\n")
        );
    }

    /// RFC-080 D3: the release window's own Copy, beside a shown recovery
    /// command, is never squeezed — checked at 533x400 logical (800x600
    /// at 150%), in Japanese, with a folder path long enough that the
    /// command itself wraps onto more than one line. `check_label`
    /// requires the label to render at exactly its natural size, not just
    /// "not zero" (Review 280 §2.1's own lesson).
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
                  Linux CI runner -- the widths this test measures would be some other \
                  font's elsewhere"
    )]
    fn release_window_copy_is_never_squeezed_at_533x400_japanese_with_a_wrapping_command() {
        use knotra_vcs::ProjectId;
        use knotra_vcs::model::operation::{
            FreezeProjectResult, FreezeResult, RecoveryHint, RecoverySituation,
        };

        let long_command = "git -C /home/user/とても長いプロジェクトのフォルダーの名前/サブ\
                             ディレクトリ/さらに深い階層のフォルダー tag -d v1.0.0"
            .to_owned();

        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
        state.show_op_details = true;
        let project_id = ProjectId::new();
        state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
            freeze_name: "v1.0.0".to_owned(),
            project_results: vec![FreezeProjectResult {
                project_id: project_id.clone(),
                project_name: "長いプロジェクト名前".to_owned(),
                success: true,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                rollback_attempted: true,
                rollback_succeeded: Some(false),
                recovery_hint: Some(RecoveryHint {
                    project_id,
                    situation: "rollback failed".to_owned(),
                    situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
                    suggested_commands: vec![long_command.clone()],
                    see_also: None,
                }),
                error_message: None,
            }],
            outcome: knotra_vcs::model::operation::FreezeOutcome::RollbackFailed,
        });

        let copy_label = state.t("plain.resolve.copy_command").to_owned();

        let logical = crate::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);
        let mut ui = crate::headless::simulator(crate::view::overlays::tag_modal(&state), logical);
        let mut reference =
            crate::headless::simulator(crate::view::overlays::tag_modal(&state), REFERENCE_SIZE);

        let wrapped = ui
            .find(long_command.as_str())
            .unwrap_or_else(|e| panic!("command text not found at 533x400: {e}"))
            .bounds()
            .height;
        let single_line = reference
            .find(long_command.as_str())
            .unwrap_or_else(|e| panic!("command text not found at the reference size: {e}"))
            .bounds()
            .height;
        assert!(
            wrapped > single_line + 0.5,
            "the command must actually wrap at 533x400 ({wrapped}) vs its single-line \
             height at the reference size ({single_line}) -- otherwise this is not testing \
             what it claims to"
        );

        check_label(
            &mut ui,
            &mut reference,
            &copy_label,
            logical.width,
            "release window result row Copy, 533x400 ja, wrapping command",
        )
        .unwrap();
    }

    /// RFC-081 D3: the longest step sentence (`plain.recovery.
    /// work_not_restored`, RFC-081's own accepted text — not yet wired
    /// through the catalog, commit 4's own job, so the exact strings are
    /// copied here directly) wraps inside its row rather than being cut,
    /// at 800×600/150% (533×400 logical), in both languages, in each of
    /// the three windows this step is now always shown in. Checked the
    /// same way `release_window_copy_is_never_squeezed_at_533x400_
    /// japanese_with_a_wrapping_command` above checks a wrapping
    /// command: the wrapped height must exceed the single-line height a
    /// huge reference window gives the same text — proof it actually
    /// wrapped onto more than one line, not proof merely that `find`
    /// matched it (a clamp could still truncate within one line's own
    /// height without failing that alone).
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
                  Linux CI runner -- the widths this test measures would be some other \
                  font's elsewhere"
    )]
    fn the_longest_step_sentence_wraps_at_533x400_in_every_window_in_both_languages() {
        use knotra_vcs::ProjectId;
        use knotra_vcs::model::operation::{
            ProjectOperationOutcome, ProjectOperationResult, RecoveryHint, RecoverySituation,
        };

        // RFC-081 D5: the sentence rendered is always the catalog's own
        // `plain.recovery.work_not_restored` (through `situation_kind`)
        // — never `situation` itself, a sentinel here on purpose, since
        // D5's own guard requires it is never drawn.
        fn hint(project_id: ProjectId) -> RecoveryHint {
            RecoveryHint {
                project_id,
                situation: "SENTINEL-situation-never-drawn".to_owned(),
                situation_kind: Some(RecoverySituation::WorkNotRestored),
                suggested_commands: vec![],
                see_also: None,
            }
        }

        let logical = crate::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);

        for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            // Get latest safely's result.
            {
                use crate::state::sync::{ProjectOutcome, SyncPhase, SyncResult};

                let project_id = ProjectId::new();
                let mut state = AppState::new(AppConfig::default());
                state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
                let sentence = state.t("plain.recovery.work_not_restored");
                state.sync.phase = SyncPhase::Done(SyncResult {
                    per_project: vec![ProjectOutcome {
                        project_name: "billing-service".to_owned(),
                        outcome: ProjectOperationOutcome::Failed,
                        skip_reason: None,
                        commands_executed: vec![],
                        stderr: String::new(),
                        error_message: None,
                        recovery_hint: Some(hint(project_id)),
                    }],
                });
                let mut ui =
                    crate::headless::simulator(crate::view::overlays::pull_modal(&state), logical);
                let mut reference = crate::headless::simulator(
                    crate::view::overlays::pull_modal(&state),
                    REFERENCE_SIZE,
                );
                let wrapped = ui
                    .find(sentence)
                    .unwrap_or_else(|e| {
                        panic!("({locale:?}) get latest: step sentence not found: {e}")
                    })
                    .bounds()
                    .height;
                let single_line = reference
                    .find(sentence)
                    .unwrap_or_else(|e| {
                        panic!(
                            "({locale:?}) get latest: step sentence not found at reference size: {e}"
                        )
                    })
                    .bounds()
                    .height;
                assert!(
                    wrapped > single_line + 0.5,
                    "({locale:?}) get latest: the step sentence must wrap at 533x400 \
                     ({wrapped}) vs its single-line height at the reference size \
                     ({single_line})"
                );
            }

            // Save release point's result.
            {
                use knotra_vcs::FreezeOutcome;
                use knotra_vcs::model::operation::{FreezeProjectResult, FreezeResult};

                let project_id = ProjectId::new();
                let mut state = AppState::new(AppConfig::default());
                state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
                let sentence = state.t("plain.recovery.work_not_restored");
                state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
                    freeze_name: "v1.0.0".to_owned(),
                    project_results: vec![FreezeProjectResult {
                        project_id: project_id.clone(),
                        project_name: "billing-service".to_owned(),
                        success: false,
                        commands_executed: vec![],
                        stdout: String::new(),
                        stderr: String::new(),
                        rollback_attempted: false,
                        rollback_succeeded: None,
                        recovery_hint: Some(hint(project_id)),
                        error_message: None,
                    }],
                    outcome: FreezeOutcome::RollbackFailed,
                });
                let mut ui =
                    crate::headless::simulator(crate::view::overlays::tag_modal(&state), logical);
                let mut reference = crate::headless::simulator(
                    crate::view::overlays::tag_modal(&state),
                    REFERENCE_SIZE,
                );
                let wrapped = ui
                    .find(sentence)
                    .unwrap_or_else(|e| {
                        panic!("({locale:?}) save release point: step sentence not found: {e}")
                    })
                    .bounds()
                    .height;
                let single_line = reference
                    .find(sentence)
                    .unwrap_or_else(|e| {
                        panic!(
                            "({locale:?}) save release point: step sentence not found at \
                             reference size: {e}"
                        )
                    })
                    .bounds()
                    .height;
                assert!(
                    wrapped > single_line + 0.5,
                    "({locale:?}) save release point: the step sentence must wrap at \
                     533x400 ({wrapped}) vs its single-line height at the reference size \
                     ({single_line})"
                );
            }

            // Change work area's result.
            {
                use knotra_vcs::model::operation::ContextSwitchResult;

                let project_id = ProjectId::new();
                let mut state = AppState::new(AppConfig::default());
                state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
                let sentence = state.t("plain.recovery.work_not_restored");
                state.context_ops.phase =
                    crate::state::context::ContextPhase::Done(ContextSwitchResult {
                        project_id: project_id.clone(),
                        project_name: "billing-service".to_owned(),
                        target: "feature/foo".to_owned(),
                        operation_result: ProjectOperationResult {
                            project_id: project_id.clone(),
                            project_name: Some("billing-service".to_owned()),
                            outcome: ProjectOperationOutcome::Failed,
                            success: false,
                            skip_reason: None,
                            commands_executed: vec![],
                            stdout: String::new(),
                            stderr: String::new(),
                            exit_code: Some(1),
                            error_message: None,
                        },
                        recovery_hint: Some(hint(project_id)),
                    });
                let mut ui = crate::headless::simulator(
                    crate::view::overlays::switch_modal(&state),
                    logical,
                );
                let mut reference = crate::headless::simulator(
                    crate::view::overlays::switch_modal(&state),
                    REFERENCE_SIZE,
                );
                let wrapped = ui
                    .find(sentence)
                    .unwrap_or_else(|e| {
                        panic!("({locale:?}) change work area: step sentence not found: {e}")
                    })
                    .bounds()
                    .height;
                let single_line = reference
                    .find(sentence)
                    .unwrap_or_else(|e| {
                        panic!(
                            "({locale:?}) change work area: step sentence not found at \
                             reference size: {e}"
                        )
                    })
                    .bounds()
                    .height;
                assert!(
                    wrapped > single_line + 0.5,
                    "({locale:?}) change work area: the step sentence must wrap at 533x400 \
                     ({wrapped}) vs its single-line height at the reference size \
                     ({single_line})"
                );
            }
        }
    }

    /// RFC-081 Amendment A3 §2 (Review 386 F2): extends the guard above —
    /// Save release point's own step is laid out at the row's full width,
    /// not confined to the result column (previously `FillPortion(2)` of
    /// a `name`/`result` 2+2 split, capping the step's own container at
    /// roughly half the row). `release_point_not_removed` is the longest
    /// step sentence reachable in this window specifically (not the
    /// longest overall — `work_not_restored`, used above, cannot actually
    /// occur here; it is Get latest's own situation).
    ///
    /// Measured directly before writing this assertion: at 533x400
    /// logical (800x600 at 150%), Japanese, this sentence's own rendered
    /// width is 480.0 — essentially the full available row width (533.33
    /// minus the icon column and the modal's own padding) — against a
    /// `name`/`result` column width of 235.67 at the very same render.
    /// The threshold below (400.0) sits well above what a 2+2
    /// `FillPortion` confinement could ever produce (at most roughly
    /// half of 480, i.e. ~250) and well under the measured 480, so this
    /// assertion fails under the pre-fix layout and passes under the
    /// fixed one with real headroom on both sides.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
                  Linux CI runner -- the widths this test measures would be some other \
                  font's elsewhere"
    )]
    fn release_point_not_removed_step_spans_the_row_s_full_width_at_533x400_japanese() {
        use knotra_vcs::FreezeOutcome;
        use knotra_vcs::ProjectId;
        use knotra_vcs::model::operation::{
            FreezeProjectResult, FreezeResult, RecoveryHint, RecoverySituation,
        };

        let project_id = ProjectId::new();
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
        let sentence = state
            .t("plain.recovery.release_point_not_removed")
            .to_owned();
        state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
            freeze_name: "v1.0.0".to_owned(),
            project_results: vec![FreezeProjectResult {
                project_id: project_id.clone(),
                project_name: "billing-service".to_owned(),
                success: false,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                rollback_attempted: false,
                rollback_succeeded: None,
                recovery_hint: Some(RecoveryHint {
                    project_id,
                    situation: "SENTINEL-situation-never-drawn".to_owned(),
                    situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
                    suggested_commands: vec![],
                    see_also: None,
                }),
                error_message: None,
            }],
            outcome: FreezeOutcome::RollbackFailed,
        });

        let logical = crate::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);
        let mut ui = crate::headless::simulator(crate::view::overlays::tag_modal(&state), logical);
        let step_width = ui
            .find(sentence.as_str())
            .unwrap_or_else(|e| panic!("step sentence not found at 533x400: {e}"))
            .bounds()
            .width;
        assert!(
            step_width > 400.0,
            "the step must span close to the row's full width at 533x400, got {step_width} -- \
             a result-column-confined layout (2+2 FillPortion) could not exceed roughly half \
             of that"
        );
    }
}
