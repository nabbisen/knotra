use super::*;

#[test]
fn closing_smart_pull_retry_ignores_late_status_result_and_releases_lease() {
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(tmp.path().join(".git")).expect("git marker");
    let mut state = make_state();
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());
    let workspace = Workspace {
        projects: vec![project.clone()],
        ..Workspace::new("Main")
    };
    let workspace_id = workspace.id;
    install_workspaces(&mut state, vec![workspace], 0);
    let source = make_operation_log(
        OperationKind::SmartPull,
        vec![make_operation_result(
            project.id.clone(),
            ProjectOperationOutcome::Failed,
        )],
    );
    let source_id = source.result.operation_id;
    state.activity.latest = LatestOpState::Completed {
        log: source,
        retry: RetryAvailability::Available(ActivityRetryAction::ReviewSmartPull {
            source_operation_id: source_id,
            project_ids: vec![project.id.clone()],
        }),
    };

    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::RetryRequested {
            source_operation_id: source_id,
        }),
    );
    let preparation = state
        .sync
        .retry_preparation
        .clone()
        .expect("retry preparation");
    assert!(state.operation_interlock.is_busy());

    dispatch(&mut state, Message::Sync(SyncMessage::ModalClosed));
    assert!(!state.operation_interlock.is_busy());
    assert_eq!(state.active_modal, ActiveModal::None);
    assert!(matches!(state.sync.phase, SyncPhase::Idle));

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::SmartPullRetryStatusReady {
            request_id: preparation.id,
            workspace_id,
            lease_id: preparation.lease_id,
            statuses: vec![make_project_status(project.id.clone(), Some("origin/main"))],
        }),
    );
    assert!(matches!(state.sync.phase, SyncPhase::Idle));
    assert!(state.sync.retry_preparation.is_none());

    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::RetryRequested {
            source_operation_id: source_id,
        }),
    );
    let superseded = state
        .sync
        .retry_preparation
        .clone()
        .expect("superseded preparation");
    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::RetryRequested {
            source_operation_id: source_id,
        }),
    );
    let current = state
        .sync
        .retry_preparation
        .clone()
        .expect("current preparation");
    assert_ne!(superseded.id, current.id);
    assert_ne!(superseded.lease_id, current.lease_id);

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::SmartPullRetryStatusReady {
            request_id: superseded.id,
            workspace_id,
            lease_id: superseded.lease_id,
            statuses: vec![make_project_status(project.id.clone(), Some("origin/main"))],
        }),
    );
    assert_eq!(
        state.sync.retry_preparation.as_ref().map(|prep| prep.id),
        Some(current.id)
    );
    assert!(matches!(state.sync.phase, SyncPhase::RetryPreparing));

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::SmartPullRetryStatusReady {
            request_id: current.id,
            workspace_id,
            lease_id: current.lease_id,
            statuses: vec![make_project_status(project.id, Some("origin/main"))],
        }),
    );
    assert!(matches!(state.sync.phase, SyncPhase::AwaitingConfirm(_)));
    assert!(!state.operation_interlock.is_busy());
}

#[test]
fn resolve_project_file_path_accepts_spaces_and_metacharacters_as_path() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let nested = tmp.path().join("a dir");
    std::fs::create_dir(&nested).expect("nested dir");
    let file = nested.join("name; still-file.txt");
    std::fs::write(&file, "content").expect("file");
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());

    let resolved = crate::app::resolve_project_file_path(&project, "a dir/name; still-file.txt")
        .expect("resolved");

    assert_eq!(resolved, std::fs::canonicalize(file).expect("canonical"));
}

#[test]
fn resolve_project_file_path_rejects_parent_traversal_and_outside_absolute() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let outside = tempfile::NamedTempFile::new().expect("outside file");
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());

    assert_eq!(
        crate::app::resolve_project_file_path(&project, "../outside").unwrap_err(),
        "plain.resolve.file_outside_project"
    );
    assert_eq!(
        crate::app::resolve_project_file_path(&project, outside.path().to_str().unwrap())
            .unwrap_err(),
        "plain.resolve.file_outside_project"
    );
}

#[test]
fn resolve_project_file_path_rejects_symlink_escape() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let outside_dir = tempfile::tempdir().expect("outside dir");
    let outside_file = outside_dir.path().join("outside.txt");
    std::fs::write(&outside_file, "outside").expect("outside file");
    let link = tmp.path().join("link.txt");
    // RFC-060 D3/Stage 2 R7: this test guards a security property (a
    // project file path must not escape the project through a symlink),
    // so it is ported to Windows rather than gated to Unix-only, the one
    // platform where path handling differs most.
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside_file, &link).expect("symlink");
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(&outside_file, &link).expect("symlink");
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());

    assert_eq!(
        crate::app::resolve_project_file_path(&project, "link.txt").unwrap_err(),
        "plain.resolve.file_outside_project"
    );
}

#[test]
fn zero_eligible_fetch_retry_becomes_unavailable_without_task_or_log() {
    let mut state = make_state();
    install_workspaces(&mut state, vec![Workspace::new("Main")], 0);
    let missing_id = ProjectId::new();
    let source = make_operation_log(
        OperationKind::Fetch,
        vec![make_operation_result(
            missing_id.clone(),
            ProjectOperationOutcome::Failed,
        )],
    );
    let source_id = source.result.operation_id;
    state.activity.latest = LatestOpState::Completed {
        log: source,
        retry: RetryAvailability::Available(ActivityRetryAction::FetchFailed {
            source_operation_id: source_id,
            project_ids: vec![missing_id],
        }),
    };

    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::RetryRequested {
            source_operation_id: source_id,
        }),
    );

    assert!(!state.operation_interlock.is_busy());
    assert!(state.activity.fetch_retry.is_none());
    assert!(state.operation_logs.is_empty());
    assert!(matches!(
        state.activity.latest,
        LatestOpState::Completed {
            retry: RetryAvailability::Unavailable(RetryUnavailableReason::NoEligibleTargets),
            ..
        }
    ));
    // RFC-033 Amendment A4, J3: `status_bar` is no longer set here — the
    // activity strip's own `Unavailable` reason already says this
    // (Review 362 J3: one cause was said in two places at once).
    assert_eq!(state.status_bar, None);
}

#[test]
fn zero_eligible_smart_pull_retry_becomes_unavailable_without_task_or_log() {
    let mut state = make_state();
    install_workspaces(&mut state, vec![Workspace::new("Main")], 0);
    let missing_id = ProjectId::new();
    let source = make_operation_log(
        OperationKind::SmartPull,
        vec![make_operation_result(
            missing_id.clone(),
            ProjectOperationOutcome::Failed,
        )],
    );
    let source_id = source.result.operation_id;
    state.activity.latest = LatestOpState::Completed {
        log: source,
        retry: RetryAvailability::Available(ActivityRetryAction::ReviewSmartPull {
            source_operation_id: source_id,
            project_ids: vec![missing_id],
        }),
    };

    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::RetryRequested {
            source_operation_id: source_id,
        }),
    );

    assert!(!state.operation_interlock.is_busy());
    assert!(state.sync.retry_preparation.is_none());
    assert!(state.operation_logs.is_empty());
    assert!(matches!(
        state.activity.latest,
        LatestOpState::Completed {
            retry: RetryAvailability::Unavailable(RetryUnavailableReason::NoEligibleTargets),
            ..
        }
    ));
    assert_eq!(state.active_modal, ActiveModal::None);
}

/// RFC-033 Amendment A4, J3: counts every exact occurrence of `text` in
/// the rendered tree, through the crate's own public [`iced_test`] API —
/// `Simulator::find` only runs `Selector::find()` (`iced_selector`'s
/// `Finder<One<S>>`), which stops at the first match, and there is no
/// public way to reach `Selector::find_all()`'s `Finder<All<S>>` through
/// `Simulator` (confirmed directly by reading `iced_test-0.14.0`'s and
/// `iced_selector-0.14.0`'s own source, not inferred — the same limit
/// `label_overflow_guard.rs`'s own module doc already documents having
/// confirmed independently). This selector's own `select` always returns
/// `None`, so `One`'s own `is_done()` never short-circuits and the whole
/// tree is still visited; a shared counter, incremented on every
/// matching `Candidate::Text`, is the side channel that survives past
/// `find`'s own discarded, harmless `Err(SelectorNotFound)`.
struct CountTextOccurrences<'a> {
    text: &'a str,
    count: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl iced_test::Selector for CountTextOccurrences<'_> {
    type Output = ();

    fn select(&mut self, candidate: iced_test::selector::Candidate<'_>) -> Option<Self::Output> {
        if let iced_test::selector::Candidate::Text { content, .. } = candidate
            && content == self.text
        {
            self.count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        None
    }

    fn description(&self) -> String {
        format!("count occurrences of {:?}", self.text)
    }
}

fn count_text_occurrences(ui: &mut iced_test::Simulator<'_, Message>, text: &str) -> usize {
    let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let selector = CountTextOccurrences {
        text,
        count: count.clone(),
    };
    let _ = ui.find(selector);
    count.load(std::sync::atomic::Ordering::SeqCst)
}

/// RFC-033 Amendment A4, J3 (Review 362 J3): the "no eligible targets"
/// sentence must render exactly once — the activity strip's own reason
/// (`activity_strip.rs`'s `Unavailable` arm), never also as
/// `state.status_bar`'s own line under the project list
/// (`view/dashboard/mod.rs`'s unconditional render of it). Both write
/// sites (`app/activity.rs`'s `start_activity_fetch_retry` and
/// `start_activity_smart_pull_review`) are reached the same way the two
/// tests just above reach them, through `dispatch`/`crate::app::update` —
/// not constructed directly.
#[test]
fn the_no_eligible_targets_reason_renders_exactly_once() {
    let mut state = make_state();
    install_workspaces(&mut state, vec![Workspace::new("Main")], 0);
    let missing_id = ProjectId::new();
    let source = make_operation_log(
        OperationKind::Fetch,
        vec![make_operation_result(
            missing_id.clone(),
            ProjectOperationOutcome::Failed,
        )],
    );
    let source_id = source.result.operation_id;
    state.activity.latest = LatestOpState::Completed {
        log: source,
        retry: RetryAvailability::Available(ActivityRetryAction::FetchFailed {
            source_operation_id: source_id,
            project_ids: vec![missing_id],
        }),
    };

    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::RetryRequested {
            source_operation_id: source_id,
        }),
    );
    assert!(matches!(
        state.activity.latest,
        LatestOpState::Completed {
            retry: RetryAvailability::Unavailable(RetryUnavailableReason::NoEligibleTargets),
            ..
        }
    ));

    let sentence = state.t("plain.activity.none_available").to_owned();
    let mut ui = crate::tests::headless::simulator(
        crate::view::app_view(&state),
        iced_test::core::Size::new(1280.0, 720.0),
    );
    assert_eq!(
        count_text_occurrences(&mut ui, &sentence),
        1,
        "{sentence:?} must render exactly once in the no-eligible-targets state"
    );
}

/// RFC-073 A8 handoff §4 (W6): a filter matching nothing, no project
/// visible at all.
fn no_matches_state() -> AppState {
    let mut state = make_state();
    let mut workspace = Workspace::new("Main");
    workspace.projects = vec![Project::new("Alpha", "/tmp")];
    install_workspaces(&mut state, vec![workspace], 0);
    state.load_phase = crate::state::LoadPhase::Ready;
    state.filter.search_text = "zzz-matches-nothing".to_owned();
    state
}

/// RFC-073 A8 handoff §4 (W6): "while nothing matches, the toolbar's
/// Select is hidden" — the condition is the one that shows the empty
/// block (no section at all), not "every group closed".
#[test]
fn select_mode_is_absent_when_the_filter_matches_nothing() {
    let state = no_matches_state();
    let mut ui = crate::tests::headless::simulator(
        crate::view::app_view(&state),
        iced_test::core::Size::new(1280.0, 720.0),
    );
    assert!(
        ui.find(crate::view::ids::toolbar::select_mode()).is_err(),
        "\"Select\" must not be drawn at all while the filter matches nothing"
    );
}

/// RFC-073 A8 handoff §4 (W6): the empty block's own Clear filters is
/// gone — the toolbar's own is the only one left, and it still renders
/// while the filter is active, even with nothing to show.
#[test]
fn exactly_one_clear_filters_control_exists_when_nothing_matches() {
    let state = no_matches_state();
    let mut ui = crate::tests::headless::simulator(
        crate::view::app_view(&state),
        iced_test::core::Size::new(1280.0, 720.0),
    );
    assert!(
        ui.find(crate::view::ids::toolbar::clear_filters()).is_ok(),
        "the toolbar's own Clear filters must still be reachable"
    );
    let label = state.t("dashboard.clear_filters").to_owned();
    assert_eq!(
        count_text_occurrences(&mut ui, &label),
        1,
        "{label:?} must render exactly once — the empty block no longer has one of its own"
    );
}

/// RFC-073 A8 handoff §4 (W6): the no-matches sentence, in both
/// languages — exactly once, never duplicated by a second empty-block
/// control carrying the same wording.
#[test]
fn the_no_matches_sentence_renders_exactly_once_in_both_languages() {
    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = no_matches_state();
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        let sentence = state.t("plain.empty.no_match").to_owned();
        let mut ui = crate::tests::headless::simulator(
            crate::view::app_view(&state),
            iced_test::core::Size::new(1280.0, 720.0),
        );
        assert_eq!(
            count_text_occurrences(&mut ui, &sentence),
            1,
            "{sentence:?} ({locale:?}) must render exactly once"
        );
    }
}

fn install_validating_freezer(state: &mut AppState) -> crate::state::OperationLeaseId {
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::FreezeValidation)
        .expect("acquire validation lease");
    state.active_modal = ActiveModal::Tag;
    state.freezer.phase = FreezerPhase::Validating { lease_id };
    lease_id
}

#[test]
fn freezer_validation_close_cancel_and_escape_release_the_lease() {
    let mut closed = make_state();
    install_validating_freezer(&mut closed);
    dispatch(
        &mut closed,
        Message::Freezer(FreezerMessage::BulkModalClosed),
    );
    assert!(!closed.operation_interlock.is_busy());
    assert_eq!(closed.active_modal, ActiveModal::None);
    assert!(matches!(closed.freezer.phase, FreezerPhase::Idle));

    let mut escaped = make_state();
    install_validating_freezer(&mut escaped);
    dispatch(&mut escaped, Message::Shortcut(ShortcutMessage::Close));
    assert!(!escaped.operation_interlock.is_busy());
    assert_eq!(escaped.active_modal, ActiveModal::None);
    assert!(matches!(escaped.freezer.phase, FreezerPhase::Idle));
}

#[test]
fn freezer_validation_parameter_changes_release_the_lease() {
    let mut renamed = make_state();
    install_validating_freezer(&mut renamed);
    dispatch(
        &mut renamed,
        Message::Freezer(FreezerMessage::NameChanged("v2.0.0".to_owned())),
    );
    assert!(!renamed.operation_interlock.is_busy());
    assert!(matches!(renamed.freezer.phase, FreezerPhase::Idle));
}

#[test]
fn cancelled_freezer_validation_ignores_late_completion() {
    let mut state = make_state();
    let project = make_project("svc");
    let lease_id = install_validating_freezer(&mut state);
    dispatch(
        &mut state,
        Message::Freezer(FreezerMessage::BulkModalClosed),
    );

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::FreezeValidationDone {
            lease_id,
            validation: ready_freeze_validation(&project, "v1.0.0"),
        }),
    );

    assert!(matches!(state.freezer.phase, FreezerPhase::Idle));
    assert!(!state.operation_interlock.is_busy());
}

fn install_switching_context(state: &mut AppState) {
    state
        .operation_interlock
        .try_acquire(OperationOwner::ContextSwitch)
        .expect("acquire context lease");
    state.active_modal = ActiveModal::Switch;
    state.context_ops.phase = ContextPhase::Switching {
        target_label: "feature/foo".to_owned(),
    };
}

#[test]
fn context_switch_close_cancel_and_escape_keep_progress_visible() {
    for message in [
        Message::Context(ContextMessage::BulkModalClosed),
        Message::Shortcut(ShortcutMessage::Close),
    ] {
        let mut state = make_state();
        install_switching_context(&mut state);
        dispatch(&mut state, message);
        assert!(state.operation_interlock.is_busy());
        assert_eq!(state.active_modal, ActiveModal::Switch);
        assert!(matches!(
            state.context_ops.phase,
            ContextPhase::Switching { .. }
        ));
    }
}

fn install_running_tag_push(state: &mut AppState) {
    state
        .operation_interlock
        .try_acquire(OperationOwner::TagPush)
        .expect("acquire tag-push lease");
    state.active_modal = ActiveModal::Tag;
    state.pending_tag_push = Some(crate::state::PendingTagPush {
        freeze_name: "v1.0.0".to_owned(),
        project_ids: vec![ProjectId::new()],
        is_pushing: true,
    });
}

#[test]
fn tag_push_close_decline_and_escape_keep_progress_visible() {
    for message in [
        Message::Freezer(FreezerMessage::BulkModalClosed),
        Message::TagPush(TagPushMessage::PushDeclined),
        Message::Shortcut(ShortcutMessage::Close),
    ] {
        let mut state = make_state();
        install_running_tag_push(&mut state);
        dispatch(&mut state, message);
        assert!(state.operation_interlock.is_busy());
        assert_eq!(state.active_modal, ActiveModal::Tag);
        assert!(
            state
                .pending_tag_push
                .as_ref()
                .is_some_and(|push| push.is_pushing)
        );
    }
}

fn install_correlated_smart_pull_preparation(
    state: &mut AppState,
) -> (SmartPullRetryPreparation, Project, Project) {
    let first = make_project("first");
    let second = make_project("second");
    let workspace = Workspace {
        projects: vec![first.clone(), second.clone()],
        ..Workspace::new("Main")
    };
    let workspace_id = workspace.id;
    install_workspaces(state, vec![workspace], 0);
    let source = make_operation_log(
        OperationKind::SmartPull,
        vec![
            make_operation_result(first.id.clone(), ProjectOperationOutcome::Failed),
            make_operation_result(second.id.clone(), ProjectOperationOutcome::Failed),
        ],
    );
    let source_operation_id = source.result.operation_id;
    state.activity.latest = LatestOpState::Completed {
        log: source,
        retry: RetryAvailability::Available(ActivityRetryAction::ReviewSmartPull {
            source_operation_id,
            project_ids: vec![first.id.clone(), second.id.clone()],
        }),
    };
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::ActivitySmartPullPreparation)
        .expect("acquire preparation lease");
    let preparation = SmartPullRetryPreparation {
        id: RetryPreparationId(1),
        workspace_id,
        source_operation_id,
        lease_id,
        eligible_ids: vec![first.id.clone(), second.id.clone()],
        exclusions: Vec::new(),
    };
    state.sync.retry_preparation = Some(preparation.clone());
    state.sync.phase = SyncPhase::RetryPreparing;
    state.active_modal = ActiveModal::Pull;
    (preparation, first, second)
}

fn complete_smart_pull_preparation(
    state: &mut AppState,
    preparation: &SmartPullRetryPreparation,
    statuses: Vec<knotra_vcs::ProjectStatus>,
) {
    dispatch(
        state,
        Message::Background(BackgroundMessage::SmartPullRetryStatusReady {
            request_id: preparation.id,
            workspace_id: preparation.workspace_id,
            lease_id: preparation.lease_id,
            statuses,
        }),
    );
}

#[test]
fn smart_pull_retry_rejects_duplicate_missing_and_unexpected_status_ids() {
    for case in ["duplicate", "missing", "unexpected"] {
        let mut state = make_state();
        let (preparation, first, second) = install_correlated_smart_pull_preparation(&mut state);
        let statuses = match case {
            "duplicate" => vec![
                make_project_status(first.id.clone(), Some("origin/main")),
                make_project_status(first.id.clone(), Some("origin/main")),
            ],
            "missing" => vec![make_project_status(first.id.clone(), Some("origin/main"))],
            "unexpected" => vec![
                make_project_status(first.id.clone(), Some("origin/main")),
                make_project_status(ProjectId::new(), Some("origin/main")),
            ],
            _ => unreachable!(),
        };
        complete_smart_pull_preparation(&mut state, &preparation, statuses);
        assert!(matches!(
            state.sync.phase,
            SyncPhase::RetryPreparationFailed
        ));
        assert!(state.sync.retry_preparation.is_none());
        assert!(!state.operation_interlock.is_busy());
        assert_ne!(first.id, second.id);
    }
}

#[test]
fn smart_pull_retry_accepts_a_reordered_complete_unique_status_set() {
    let mut state = make_state();
    let (preparation, first, second) = install_correlated_smart_pull_preparation(&mut state);
    complete_smart_pull_preparation(
        &mut state,
        &preparation,
        vec![
            make_project_status(second.id, Some("origin/main")),
            make_project_status(first.id, Some("origin/main")),
        ],
    );

    assert!(matches!(state.sync.phase, SyncPhase::AwaitingConfirm(_)));
    assert!(state.sync.retry_preparation.is_none());
    assert!(!state.operation_interlock.is_busy());
}

#[test]
fn smart_pull_retry_escape_releases_lease_and_ignores_late_completion() {
    let mut state = make_state();
    let (preparation, first, second) = install_correlated_smart_pull_preparation(&mut state);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));
    assert_eq!(state.active_modal, ActiveModal::None);
    assert!(matches!(state.sync.phase, SyncPhase::Idle));
    assert!(!state.operation_interlock.is_busy());

    complete_smart_pull_preparation(
        &mut state,
        &preparation,
        vec![
            make_project_status(first.id, Some("origin/main")),
            make_project_status(second.id, Some("origin/main")),
        ],
    );
    assert!(matches!(state.sync.phase, SyncPhase::Idle));
    assert_eq!(state.active_modal, ActiveModal::None);
}

/// RFC-068 D4/D5: `main.rs`'s `APP_ID` (the Wayland app ID / X11 class set
/// on Linux) and `packaging/linux/<APP_ID>.desktop`'s own basename are one
/// constant used in two places — proven here by reading the real file from
/// disk, not by repeating the same literal twice.
#[test]
fn app_id_matches_the_desktop_file_name() {
    let desktop_file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packaging/linux")
        .join(format!("{}.desktop", crate::APP_ID));
    assert!(
        desktop_file.is_file(),
        "expected {} to exist, named after APP_ID",
        desktop_file.display()
    );
}

// -----------------------------------------------------------------------
// RFC-073 Amendment A5 §2: "History size" takes effect at once.
// -----------------------------------------------------------------------

/// A minimal `OperationLog` at an explicit second — `make_operation_log`'s
/// own `Timestamp::now()` cannot give these tests the distinct, orderable
/// instants a newest-first merge needs to prove anything.
fn make_operation_log_at(seconds: i64) -> OperationLog {
    let ts = Timestamp::from_second(seconds).unwrap();
    OperationLog {
        result: OperationResult {
            operation_id: OperationId::new(),
            kind: OperationKind::Fetch,
            started_at: ts,
            finished_at: ts,
            per_project: Vec::new(),
            rollback_attempted: false,
            rollback_succeeded: None,
        },
        recovery_hints: Vec::new(),
    }
}

/// Lowering truncates `operation_logs` at once — no new operation needs to
/// complete first — and drops the truncated-away ids from
/// `history_expanded`, the one place in `knotra-app` that refers to an
/// entry by id outside the list itself.
#[test]
fn lowering_max_log_entries_truncates_at_once_and_drops_expanded_ids() {
    let mut state = make_state();
    let logs: Vec<OperationLog> = (0..5).map(|i| make_operation_log_at(1000 + i)).collect();
    let kept_id = logs[0].result.operation_id;
    let dropped_id = logs[4].result.operation_id;
    state.history_expanded.insert(kept_id);
    state.history_expanded.insert(dropped_id);
    state.operation_logs = logs;

    dispatch(
        &mut state,
        Message::Settings(SettingsMessage::MaxLogEntriesChanged(2)),
    );

    assert_eq!(state.operation_logs.len(), 2);
    assert!(
        state.history_expanded.contains(&kept_id),
        "an id still present in the list must stay expanded"
    );
    assert!(
        !state.history_expanded.contains(&dropped_id),
        "a truncated-away id must not linger in history_expanded"
    );
}

/// Raising re-reads from disk (`BackgroundMessage::HistoryLogsReloaded`,
/// driven directly — this is the merge logic's own test, not a test of
/// `tokio::task::spawn_blocking` plumbing the code itself already shows is
/// a plain, trusted wrapper around `load_recent_logs`) and merges the
/// result with whatever is already in memory, newest first, by
/// `operation_id`, truncated to the new limit. An operation that finishes
/// while the read is running — modelled here as an entry already in
/// `state.operation_logs` that the simulated disk read does not carry —
/// must not be lost, and must not be duplicated if the disk read also
/// names its id.
#[test]
fn raising_max_log_entries_merges_disk_and_in_memory_losing_nothing() {
    let mut state = make_state();
    state.config.max_log_entries = 5;

    let older_on_disk_only = make_operation_log_at(1000);
    let shared_both_copies_in_memory = make_operation_log_at(2000);
    let shared_both_copies_on_disk = {
        // The disk's own copy of the same operation — same id, so the
        // merge must keep exactly one, not both.
        let mut log = shared_both_copies_in_memory.clone();
        log.result.started_at = Timestamp::from_second(1999).unwrap();
        log
    };
    let finished_during_the_read = make_operation_log_at(3000);

    // In memory: only the entry that finished *during* the simulated read,
    // plus the one copy the two share — the state the previous, smaller
    // `max_log_entries` would have left it in.
    state.operation_logs = vec![
        finished_during_the_read.clone(),
        shared_both_copies_in_memory.clone(),
    ];

    let loaded = crate::persistence::LoadedLogs {
        logs: vec![shared_both_copies_on_disk, older_on_disk_only.clone()],
        unreadable: 0,
        directory_unreadable: false,
    };

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::HistoryLogsReloaded(loaded)),
    );

    let ids: Vec<_> = state
        .operation_logs
        .iter()
        .map(|l| l.result.operation_id)
        .collect();
    assert_eq!(state.operation_logs.len(), 3, "{ids:?}");
    assert_eq!(
        ids,
        vec![
            finished_during_the_read.result.operation_id,
            shared_both_copies_in_memory.result.operation_id,
            older_on_disk_only.result.operation_id,
        ],
        "newest first; the in-memory copy of the shared id wins, no duplicate"
    );
    // The surviving copy of the shared id is the in-memory one (started_at
    // 2000), not the disk one (1999) the read raced against.
    assert_eq!(
        state.operation_logs[1].result.started_at,
        shared_both_copies_in_memory.result.started_at
    );
}
