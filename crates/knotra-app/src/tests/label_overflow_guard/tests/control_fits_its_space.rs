use super::{REFERENCE_SIZE, check_label, install_one_project_per_status, reference_simulator};
use crate::config::AppConfig;
use crate::state::AppState;
use crate::view::dashboard::WidthMode;
use iced_test::core::Size;

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
              Linux CI runner — the widths this guard measures would be \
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
                    let logical = crate::tests::headless::logical_size_at_zoom(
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
                        crate::tests::headless::simulator(crate::view::app_view(&state), logical);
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

                    // RFC-033 Amendment A2 D4: hidden outright while
                    // selection mode is on — "Exit selection", on the
                    // bar, is the way out, not a second press on this.
                    if !selection_mode {
                        let select = state.t("plain.selection.enter").to_owned();
                        check(&select, &mut failures);
                        checked += 1;
                    }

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

/// Get latest safely's plan review used to lay a dirty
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
              Linux CI runner — the widths this guard measures would be \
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

                let logical = crate::tests::headless::logical_size_at_zoom(
                    Size::new(width, 720.0),
                    zoom_percent,
                );
                state.window_width = logical.width;

                let context = format!("locale={locale:?} zoom={zoom_percent}% width={width}");

                let note = state.t("plain.get_latest.note_uncommitted").to_owned();
                let project_name = "billing-service";

                let mut ui = crate::tests::headless::simulator(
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
              Linux CI runner — the widths this guard measures would be \
              some other font's on macOS/Windows"
)]
fn every_release_blocker_text_fits_its_real_column() {
    use crate::state::freezer::FreezerPhase;
    use knotra_vcs::model::operation::{FreezeBlocker, FreezeValidation, FreezeValidationEntry};
    use knotra_vcs::model::status::{RemoteStatus, RepositoryIdentity, VcsKind, WorkingTreeStatus};
    use knotra_vcs::{ProjectId, ProjectStatus, WorkspaceStatus};

    let mut checked = 0usize;
    let mut failures: Vec<String> = Vec::new();

    // The fourth entry (jj, uncommitted) needs a real `ProjectStatus`
    // so `project_vcs_kind` reads `Jujutsu` back, not its own `Git`
    // fallback — the one condition RFC-073 A8 handoff Amendment A1 §1 makes the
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
                let logical = crate::tests::headless::logical_size_at_zoom(
                    Size::new(width, height),
                    zoom_percent,
                );
                state.window_width = logical.width;

                let context = format!("locale={locale:?} zoom={zoom_percent}% width={width}");

                let mut ui = crate::tests::headless::simulator(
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
/// "Check for updates" (Stage 4's renaming of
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
              Linux CI runner — the widths this guard measures would be \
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
        let mut sim = crate::tests::headless::simulator(button, REFERENCE_SIZE);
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

                let logical = crate::tests::headless::logical_size_at_zoom(
                    Size::new(width, 720.0),
                    zoom_percent,
                );
                state.width_mode = WidthMode::from_width(logical.width);

                let context =
                    format!("locale={locale:?} zoom={zoom_percent}% width={width} (detail panel)");

                // The panel alone, not the full `app_view` — the
                // header shows its own "Refresh"/「再読み込み」 control
                // since RFC-073 Stage 4 (`plain.check_now`, a *different*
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
                let mut ui = crate::tests::headless::simulator(panel, logical);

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
