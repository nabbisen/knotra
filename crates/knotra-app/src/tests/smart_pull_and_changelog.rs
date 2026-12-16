use super::*;

/// Handoff §1: with no selection, available whenever any project in the
/// workspace has a shared source — true even when the projects *with* an
/// upstream are not the ones a hypothetical selection would have named,
/// since there is no selection to narrow it by here at all.
#[test]
fn palette_get_latest_with_no_selection_and_no_upstream_anywhere_is_disabled() {
    let mut state = make_state();
    let a = make_project("api-gateway");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![a.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status(a.id.clone(), None)],
        last_refresh: Some(Timestamp::now()),
    });

    state.palette.query = "get latest safely".to_owned();
    crate::state::palette::update_results(&mut state);
    let entry = state
        .palette
        .results
        .iter()
        .find(|entry| entry.payload == "action.pull_selected")
        .expect("\"Get latest safely\" is listed even when disabled");
    assert_eq!(
        entry.disabled_reason_key,
        Some("plain.disabled.no_upstream")
    );
}

/// RFC-074 Stage 3 handoff §2 row 3: the real message path — one row's
/// own "Get latest safely" opens a plan for that project alone, with its
/// own row reading "Get latest" and the summary "Get latest: 1", even
/// though a second, unrelated project also exists in the workspace.
#[test]
fn row_pull_requested_opens_a_plan_for_that_one_project_only() {
    let mut state = make_state();
    let target = make_project("api-gateway");
    let other = make_project("billing-service");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![target.clone(), other.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    // RFC-074 Amendment A2 D7: `target` has updates known (`behind` > 0),
    // so its row and the summary read "Get latest" rather than "Check,
    // then get anything new".
    let target_status =
        make_project_status_detailed(target.id.clone(), Some("origin/main"), 1, 0, false);
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![
            target_status,
            make_project_status(other.id.clone(), Some("origin/main")),
        ],
        last_refresh: Some(Timestamp::now()),
    });

    dispatch(
        &mut state,
        Message::Sync(SyncMessage::RowPullRequested(target.id.clone())),
    );
    dispatch(
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );

    let SyncPhase::AwaitingConfirm(plan) = &state.sync.phase else {
        panic!("expected a reviewed plan");
    };
    assert_eq!(
        plan.entries.len(),
        1,
        "the plan must cover that one project only, not the whole workspace"
    );
    assert_eq!(plan.entries[0].project_id, target.id);
    assert_eq!(plan.entries[0].disposition, SmartPullDisposition::Pull);

    let segments = crate::view::overlays::plan_summary_segments(&state, plan);
    assert_eq!(segments, vec!["Get latest: 1"]);
}

/// RFC-074 Amendment A2 D7's own demo mix, through the real message
/// path: one project behind, three clean with upstream and none behind,
/// one dirty, one conflicted — in both languages.
#[test]
fn smart_pull_plan_counts_updates_known_apart_in_both_languages() {
    let cases = [
        (
            knotra_ui::i18n::Locale::En,
            vec![
                "Get latest: 1",
                "Check, then get anything new: 3",
                "Only check for updates: 1",
                "Skip: 1",
            ],
        ),
        (
            knotra_ui::i18n::Locale::Ja,
            vec![
                "最新を取得: 1",
                "確認して、新しいものがあれば取得: 3",
                "更新の確認のみ: 1",
                "スキップ: 1",
            ],
        ),
    ];

    for (locale, expected) in cases {
        let mut state = make_state();
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);

        let behind = make_project("behind");
        let clean_a = make_project("clean-a");
        let clean_b = make_project("clean-b");
        let clean_c = make_project("clean-c");
        let dirty = make_project("dirty");
        let conflicted = make_project("conflicted");
        install_workspaces(
            &mut state,
            vec![Workspace {
                projects: vec![
                    behind.clone(),
                    clean_a.clone(),
                    clean_b.clone(),
                    clean_c.clone(),
                    dirty.clone(),
                    conflicted.clone(),
                ],
                ..Workspace::new("Main")
            }],
            0,
        );
        state.workspace_status = Some(WorkspaceStatus {
            projects: vec![
                make_project_status_detailed(behind.id.clone(), Some("origin/main"), 1, 0, false),
                make_project_status_detailed(clean_a.id.clone(), Some("origin/main"), 0, 0, false),
                make_project_status_detailed(clean_b.id.clone(), Some("origin/main"), 0, 0, false),
                make_project_status_detailed(clean_c.id.clone(), Some("origin/main"), 0, 0, false),
                make_project_status_detailed(dirty.id.clone(), Some("origin/main"), 0, 2, false),
                make_project_status_detailed(
                    conflicted.id.clone(),
                    Some("origin/main"),
                    0,
                    0,
                    true,
                ),
            ],
            last_refresh: Some(Timestamp::now()),
        });

        dispatch(&mut state, Message::Sync(SyncMessage::BulkPullRequested));
        dispatch(
            &mut state,
            Message::Sync(SyncMessage::SmartPullPlanRequested),
        );

        let SyncPhase::AwaitingConfirm(plan) = &state.sync.phase else {
            panic!("locale {locale:?}: expected a reviewed plan");
        };
        assert_eq!(plan.entries.len(), 6, "locale {locale:?}");

        let segments = crate::view::overlays::plan_summary_segments(&state, plan);
        assert_eq!(segments, expected, "locale {locale:?}");
    }
}

/// RFC-074 Amendment A2 D7: a background refresh that arrives while a
/// plan is awaiting confirmation must not change that plan's rows or its
/// summary line — `updates_known` was frozen when the plan was built,
/// and only building a new plan can change it.
#[test]
fn smart_pull_plan_summary_unchanged_by_a_background_refresh_during_planning() {
    let mut state = make_state();
    let p = make_project("svc");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![p.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status_detailed(
            p.id.clone(),
            Some("origin/main"),
            0,
            0,
            false,
        )],
        last_refresh: Some(Timestamp::now()),
    });

    dispatch(&mut state, Message::Sync(SyncMessage::BulkPullRequested));
    dispatch(
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );

    let segments_before = {
        let SyncPhase::AwaitingConfirm(plan) = &state.sync.phase else {
            panic!("expected a reviewed plan");
        };
        crate::view::overlays::plan_summary_segments(&state, plan)
    };
    assert_eq!(segments_before, vec!["Check, then get anything new: 1"]);

    // The background refresh reports updates for the same project now —
    // the plan already shown must read exactly as it did before.
    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::WorkspaceStatusRefreshed(
            WorkspaceStatus {
                projects: vec![make_project_status_detailed(
                    p.id.clone(),
                    Some("origin/main"),
                    3,
                    0,
                    false,
                )],
                last_refresh: Some(Timestamp::now()),
            },
        )),
    );

    let SyncPhase::AwaitingConfirm(plan_after) = &state.sync.phase else {
        panic!("expected the plan to remain awaiting confirmation");
    };
    assert_eq!(plan_after.entries.len(), 1);
    let segments_after = crate::view::overlays::plan_summary_segments(&state, plan_after);
    assert_eq!(
        segments_after, segments_before,
        "the frozen plan's own text must not change under the user"
    );
}

#[test]
fn smart_pull_skipped_completion_persists_without_success_or_failure_count() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    let mut state = make_state_with_paths(paths.clone());
    let project = make_project("svc");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );

    let plan = SmartPullPlan {
        id: OperationId::new(),
        entries: vec![SmartPullPlanEntry {
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            is_dirty: false,
            has_conflict: false,
            skip_reason: Some(SmartPullSkipReason::NoUpstream),
            disposition: SmartPullDisposition::Excluded,
        }],
    };
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::SmartPullExecution)
        .expect("acquire smart-pull lease");
    state.sync.phase = SyncPhase::PullRunning {
        plan,
        lease_id,
        started_at: Timestamp::now(),
        completed: Vec::new(),
    };

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::SmartPullProjectCompleted {
            lease_id,
            progress: Box::new(SmartPullProgress {
                project_id: project.id.clone(),
                project_name: project.name.clone(),
                result: ProjectOperationResult {
                    project_id: project.id.clone(),
                    project_name: Some(project.name.clone()),
                    outcome: ProjectOperationOutcome::Skipped,
                    success: true,
                    skip_reason: Some("retry:not_in_active_workspace".to_owned()),
                    commands_executed: vec![],
                    stdout: "[excluded]".to_owned(),
                    stderr: String::new(),
                    exit_code: Some(0),
                    error_message: None,
                },
                recovery_hint: None,
            }),
        }),
    );

    let SyncPhase::Done(result) = &state.sync.phase else {
        panic!("expected result phase");
    };
    assert_eq!(result.success_count(), 0);
    assert_eq!(result.fail_count(), 0);
    assert_eq!(result.skipped_count(), 1);
    assert_eq!(state.operation_logs.len(), 1);
    assert_eq!(
        state.operation_logs[0].result.successful_projects().len(),
        0
    );
    assert_eq!(state.operation_logs[0].result.failed_projects().len(), 0);
    assert_eq!(state.operation_logs[0].result.skipped_projects().len(), 1);

    let loaded = crate::persistence::load_recent_logs(&paths, 10).logs;
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].result.skipped_projects().len(), 1);
    assert_eq!(
        loaded[0].result.per_project[0].skip_reason.as_deref(),
        Some("retry:not_in_active_workspace")
    );
}

fn install_running_smart_pull(state: &mut AppState) {
    let project = make_project("svc");
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::SmartPullExecution)
        .expect("acquire smart-pull lease");
    state.active_modal = ActiveModal::Pull;
    state.sync.phase = SyncPhase::PullRunning {
        plan: SmartPullPlan {
            id: OperationId::new(),
            entries: vec![SmartPullPlanEntry {
                project_id: project.id.clone(),
                project_name: project.name,
                is_dirty: false,
                has_conflict: false,
                skip_reason: None,
                disposition: SmartPullDisposition::Pull,
            }],
        },
        lease_id,
        started_at: Timestamp::now(),
        completed: Vec::new(),
    };
}

#[test]
fn smart_pull_running_modal_close_keeps_progress_visible() {
    let mut state = make_state();
    install_running_smart_pull(&mut state);

    dispatch(&mut state, Message::Sync(SyncMessage::ModalClosed));

    assert!(matches!(state.active_modal, ActiveModal::Pull));
    assert!(matches!(state.sync.phase, SyncPhase::PullRunning { .. }));
}

#[test]
fn smart_pull_running_escape_keeps_progress_visible() {
    let mut state = make_state();
    install_running_smart_pull(&mut state);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));

    assert!(matches!(state.active_modal, ActiveModal::Pull));
    assert!(matches!(state.sync.phase, SyncPhase::PullRunning { .. }));
}

#[test]
fn shortcut_open_context_ops_does_nothing_while_a_window_is_open() {
    let mut state = make_state();
    install_running_smart_pull(&mut state);

    dispatch(
        &mut state,
        Message::Shortcut(ShortcutMessage::OpenContextOps),
    );

    assert!(matches!(state.active_modal, ActiveModal::Pull));
    assert!(matches!(state.sync.phase, SyncPhase::PullRunning { .. }));
}

#[test]
fn freezer_bulk_open_initializes_dashboard_selection() {
    let mut state = make_state();
    let selected = make_project("selected");
    let other = make_project("other");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![selected.clone(), other.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.selection.selected_ids.insert(selected.id.clone());

    dispatch(
        &mut state,
        Message::Freezer(FreezerMessage::BulkOpenRequested),
    );

    assert!(matches!(state.active_modal, ActiveModal::Tag));
    assert!(matches!(state.freezer.phase, FreezerPhase::Idle));
    assert_eq!(state.freezer.project_selection.len(), 1);
    assert_eq!(
        state.freezer.project_selection.get(&selected.id),
        Some(&true)
    );
    assert!(!state.freezer.project_selection.contains_key(&other.id));
}

#[test]
fn changelog_bulk_open_initializes_dashboard_selection() {
    let mut state = make_state();
    let selected = make_project("selected");
    let other = make_project("other");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![selected.clone(), other.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.selection.selected_ids.insert(selected.id.clone());

    dispatch(
        &mut state,
        Message::Changelog(ChangelogMessage::BulkOpenRequested),
    );

    assert!(matches!(state.active_modal, ActiveModal::Changelog));
    assert!(matches!(state.changelog.phase, ChangelogPhase::Idle));
    assert_eq!(state.changelog.project_selection.len(), 1);
    assert_eq!(
        state.changelog.project_selection.get(&selected.id),
        Some(&true)
    );
    assert!(!state.changelog.project_selection.contains_key(&other.id));
}

#[test]
fn changelog_bulk_open_rejects_empty_selection() {
    let mut state = make_state();
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![make_project("svc")],
            ..Workspace::new("Main")
        }],
        0,
    );

    dispatch(
        &mut state,
        Message::Changelog(ChangelogMessage::BulkOpenRequested),
    );

    assert!(matches!(state.active_modal, ActiveModal::None));
    assert!(state.changelog.project_selection.is_empty());
}

#[test]
fn changelog_late_background_result_is_ignored_after_close() {
    let mut state = make_state();
    let project = make_project("svc");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state
        .changelog
        .project_selection
        .insert(project.id.clone(), true);
    state.changelog.since_ref = "v1.1.0".to_owned();
    let request_id = state.changelog.begin_collection();

    dispatch(
        &mut state,
        Message::Changelog(ChangelogMessage::ModalClosed),
    );
    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::ChangelogDraftReady {
            request_id,
            draft: make_changelog_draft(&project, vec![make_commit("abcdef123456", "Add notes")]),
        }),
    );

    assert!(matches!(state.active_modal, ActiveModal::None));
    assert!(!matches!(state.changelog.phase, ChangelogPhase::Ready(_)));
}

#[test]
fn changelog_since_edit_during_collection_returns_to_idle_and_ignores_late_result() {
    let mut state = make_state();
    let project = make_project("svc");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state
        .changelog
        .project_selection
        .insert(project.id.clone(), true);
    state.changelog.since_ref = "v1.1.0".to_owned();
    let request_id = state.changelog.begin_collection();

    dispatch(
        &mut state,
        Message::Changelog(ChangelogMessage::SinceRefChanged("v1.2.0".to_owned())),
    );
    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::ChangelogDraftReady {
            request_id,
            draft: make_changelog_draft(&project, vec![make_commit("abcdef123456", "Add notes")]),
        }),
    );

    assert_eq!(state.changelog.since_ref, "v1.2.0");
    assert!(matches!(state.changelog.phase, ChangelogPhase::Idle));
    assert_eq!(state.changelog.active_request_id, None);
}

#[test]
fn changelog_background_result_sets_ready_for_active_request() {
    let mut state = make_state();
    let project = make_project("svc");
    let request_id = state.changelog.begin_collection();

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::ChangelogDraftReady {
            request_id,
            draft: make_changelog_draft(&project, vec![make_commit("abcdef123456", "Add notes")]),
        }),
    );

    assert!(matches!(state.changelog.phase, ChangelogPhase::Ready(_)));
    assert_eq!(state.changelog.active_request_id, None);
}

#[test]
fn changelog_copy_requested_uses_localized_status_feedback() {
    let mut state = make_state();
    let project = make_project("svc");
    let draft = make_changelog_draft(&project, vec![make_commit("abcdef123456", "Add notes")]);
    let expected_len = draft.to_markdown().len() as u64;
    state.changelog.phase = ChangelogPhase::Ready(draft);

    dispatch(
        &mut state,
        Message::Changelog(ChangelogMessage::CopyRequested),
    );

    let status = state.status_bar.as_deref().unwrap_or_default();
    let n = crate::placeholders::group_thousands(expected_len);
    assert_eq!(
        status,
        crate::placeholders::fill(state.t("plain.changelog.copied"), &[("n", n.as_str())])
    );
}

#[test]
fn changelog_preview_uses_markdown_not_debug_output() {
    let project = make_project("svc");
    let draft = make_changelog_draft(&project, vec![make_commit("abcdef123456", "Add notes")]);

    let preview = crate::view::bulk_modals::changelog_markdown_preview(&draft);

    assert!(preview.contains("# Changelog"));
    assert!(preview.contains("## svc"));
    assert!(preview.contains("Add notes"));
    assert!(!preview.contains("ChangelogDraft"));
    assert!(!preview.contains("ProjectCommits"));
}

#[test]
fn changelog_result_counts_include_no_change_and_error_projects() {
    let ok_project = make_project("ok");
    let empty_project = make_project("empty");
    let failed_project = make_project("failed");
    let draft = ChangelogDraft {
        release_name: "v1.2.0".to_owned(),
        generated_at: Timestamp::now(),
        projects: vec![
            ProjectCommits {
                project_id: ok_project.id,
                project_name: ok_project.name,
                since_ref: "v1.1.0".to_owned(),
                entries: vec![make_commit("abcdef123456", "Add notes")],
                error: None,
            },
            ProjectCommits {
                project_id: empty_project.id,
                project_name: empty_project.name,
                since_ref: "v1.1.0".to_owned(),
                entries: Vec::new(),
                error: None,
            },
            ProjectCommits {
                project_id: failed_project.id,
                project_name: failed_project.name,
                since_ref: "v1.1.0".to_owned(),
                entries: Vec::new(),
                error: Some("bad ref".to_owned()),
            },
        ],
    };

    let counts = crate::view::bulk_modals::changelog_result_counts(&draft);

    assert_eq!(counts.total_commits, 1);
    assert_eq!(counts.projects_with_commits, 1);
    assert_eq!(counts.projects_without_changes, 1);
    assert_eq!(counts.projects_with_errors, 1);
}

/// Task 144 §3: `changelog_summary_text`'s own whole segments, in both
/// languages and both English's singular and plural counts — replaces a
/// join of bare words ("commits", "projects with notes") with a raw
/// count, which had no English singular form.
#[test]
fn changelog_summary_text_is_whole_segments_in_both_languages() {
    let counts = crate::view::bulk_modals::ChangelogResultCounts {
        total_commits: 1,
        projects_with_commits: 1,
        projects_without_changes: 2,
        projects_with_errors: 1,
    };

    let mut en = make_state();
    assert_eq!(
        crate::view::bulk_modals::changelog_summary_text(&en, counts),
        "1 commits · 1 project with notes · 2 with no changes · 1 could not be checked"
    );

    en.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
    assert_eq!(
        crate::view::bulk_modals::changelog_summary_text(&en, counts),
        "1 件のコミット · 1 件にノートあり · 2 件は変更なし · 1 件は確認できませんでした"
    );
}

#[test]
fn freezer_execute_confirmed_enters_executing_from_ready_validation() {
    let mut state = make_state();
    let project = make_project("svc");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.freezer.phase =
        FreezerPhase::ValidationReady(ready_freeze_validation(&project, "v1.0.0"));

    dispatch(
        &mut state,
        Message::Freezer(FreezerMessage::ExecuteConfirmed),
    );

    assert!(matches!(state.freezer.phase, FreezerPhase::Executing));
    assert!(state.freezer.execution_started_at.is_some());
}

#[test]
fn freezer_execute_requires_at_least_one_ready_project() {
    let mut state = make_state();
    state.freezer.phase = FreezerPhase::ValidationReady(FreezeValidation {
        freeze_name: "v1.0.0".to_owned(),
        entries: Vec::new(),
    });

    dispatch(
        &mut state,
        Message::Freezer(FreezerMessage::ExecuteConfirmed),
    );

    assert!(matches!(
        state.freezer.phase,
        FreezerPhase::ValidationReady(_)
    ));
    assert!(state.freezer.execution_started_at.is_none());
}

fn install_running_freezer(state: &mut AppState) {
    state.active_modal = ActiveModal::Tag;
    state.freezer.phase = FreezerPhase::Executing;
    state.freezer.execution_started_at = Some(Timestamp::now());
}

#[test]
fn freezer_running_modal_close_keeps_progress_visible() {
    let mut state = make_state();
    install_running_freezer(&mut state);

    dispatch(
        &mut state,
        Message::Freezer(FreezerMessage::BulkModalClosed),
    );

    assert!(matches!(state.active_modal, ActiveModal::Tag));
    assert!(matches!(state.freezer.phase, FreezerPhase::Executing));
}

#[test]
fn freezer_running_escape_keeps_progress_visible() {
    let mut state = make_state();
    install_running_freezer(&mut state);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));

    assert!(matches!(state.active_modal, ActiveModal::Tag));
    assert!(matches!(state.freezer.phase, FreezerPhase::Executing));
}

#[test]
fn shortcut_open_freezer_does_nothing_while_a_window_is_open() {
    let mut state = make_state();
    install_running_freezer(&mut state);
    let started_at = state.freezer.execution_started_at;

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::OpenFreezer));

    assert!(matches!(state.freezer.phase, FreezerPhase::Executing));
    assert!(matches!(state.active_modal, ActiveModal::Tag));
    assert_eq!(state.freezer.execution_started_at, started_at);
}

#[test]
fn shortcut_focus_search_does_nothing_while_a_window_is_open() {
    let mut state = make_state();
    install_running_freezer(&mut state);
    state.screen = Screen::History;

    dispatch(
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusSearchBare),
    );
    assert_eq!(state.screen, Screen::History);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::FocusSearch));
    assert_eq!(state.screen, Screen::History);
}

#[test]
fn shortcut_refresh_does_nothing_while_a_window_is_open() {
    let mut state = make_state();
    install_running_freezer(&mut state);
    state.is_refreshing = false;

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Refresh));

    assert!(!state.is_refreshing);
}

/// RFC-071 D11: zoom "work[s] only when no window is open" — unlike
/// `Refresh`/`OpenContextOps`/`OpenFreezer` (Task 095's exemption, which
/// let those act on the screen behind an open window), zoom has none, so
/// all three shortcuts must leave `zoom_percent` untouched while a window
/// is open.
#[test]
fn zoom_shortcuts_do_nothing_while_a_window_is_open() {
    let mut state = make_state();
    install_running_freezer(&mut state);
    let before = state.config.zoom_percent;

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::ZoomIn));
    assert_eq!(state.config.zoom_percent, before);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::ZoomOut));
    assert_eq!(state.config.zoom_percent, before);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::ZoomReset));
    assert_eq!(state.config.zoom_percent, before);
}

/// RFC-066 D7: `Ctrl+R` now sends the exact message the "Check now" button
/// sends (`WorkspaceMessage::RefreshRequested`), not `handle_tick` directly
/// — the two were not quite identical: only `RefreshRequested` sets
/// `status_bar`, so Ctrl+R used to refresh silently where the button did
/// not.
#[test]
fn shortcut_refresh_sets_the_status_bar_like_the_check_now_button() {
    let mut state = make_state();
    state.is_refreshing = false;
    state.status_bar = None;

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Refresh));

    assert!(state.is_refreshing);
    assert!(state.status_bar.is_some());
}

#[test]
fn changelog_escape_clears_stale_collection_like_close_does() {
    let mut state = make_state();
    state.active_modal = ActiveModal::Changelog;
    state.changelog.phase = ChangelogPhase::Collecting;
    state.changelog.active_request_id = Some(7);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));

    assert!(matches!(state.active_modal, ActiveModal::None));
    assert_eq!(state.changelog.active_request_id, None);
}

#[test]
fn smart_pull_escape_clears_retry_exclusions_like_close_does() {
    let mut state = make_state();
    state.active_modal = ActiveModal::Pull;
    state.sync.phase = SyncPhase::AwaitingConfirm(SmartPullPlan {
        id: OperationId::new(),
        entries: Vec::new(),
    });
    state.sync.retry_exclusions = vec![RetryExclusion {
        project_id: ProjectId::new(),
        reason: RetryExclusionReason::StatusUnavailable,
    }];

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));

    assert!(matches!(state.active_modal, ActiveModal::None));
    assert!(state.sync.retry_exclusions.is_empty());
}
