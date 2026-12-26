//! The short handlers (RFC-040 Stage 3 commit 7): project, history, settings,
//! external-tool launch, tag push, selection, palette, and dashboard-display
//! messages, plus the one helper used only by the last of those. Grouped by
//! size, not by a shared domain - each function here still owns exactly one
//! `Message` variant group end to end, same as every other `app/` module;
//! they are simply too small individually to each warrant their own file
//! (RFC-040 D1).
//!
//! RFC-043: the documented `misc -> workspace` edge (RFC-040
//! D7) existed solely for
//! `DashboardMessage::ErrorRetryRequested`'s call into
//! `handle_workspace`. That variant is gone with the rest of the dashboard
//! error path (`LoadPhase::Error` had zero production constructors), so
//! the edge and the `workspace` import it justified are gone too.
//!
//! RFC-044: `handle_topology` (`TopologyMessage::ScanRequested`) is gone —
//! scanning is automatic now (`shared::scan_topology_task`), triggered from
//! workspace load and every place the project set changes, not a message a
//! user sends.

use iced::Task;
use iced::widget::operation;
use knotra_vcs::{
    VcsAdapter,
    model::operation::{OperationId, OperationKind, OperationLog, OperationResult},
};

use super::shared;
use crate::{
    config::DashboardGrouping,
    message::{
        BackgroundMessage, DashboardMessage, HistoryMessage, LaunchMessage, Message,
        PaletteMessage, ProjectMessage, SelectionMessage, SettingsMessage, TagPushMessage,
    },
    persistence::load_recent_logs,
    state::{AppState, OperationOwner},
};

pub(super) fn handle_project(state: &mut AppState, msg: ProjectMessage) -> Task<Message> {
    match msg {
        ProjectMessage::StatusRefreshRequested(id) => {
            shared::refresh_single_project_status_task(state, &id)
        }
        ProjectMessage::FetchRequested(id) => {
            let project = shared::find_project(state, &id);
            if let Some(p) = project {
                let Some(lease_id) = shared::acquire_operation(state, OperationOwner::SingleFetch)
                else {
                    return Task::none();
                };
                state.fetching_projects.insert(id.clone());
                Task::perform(
                    async move {
                        let started = jiff::Timestamp::now();
                        let op_id = OperationId::new();
                        let result = VcsAdapter::fetch(&p).await;
                        OperationLog {
                            result: OperationResult {
                                operation_id: op_id,
                                kind: OperationKind::Fetch,
                                started_at: started,
                                finished_at: jiff::Timestamp::now(),
                                per_project: vec![result],
                                rollback_attempted: false,
                                rollback_succeeded: None,
                            },
                            recovery_hints: vec![],
                        }
                    },
                    move |log| {
                        Message::Background(BackgroundMessage::SingleFetchCompleted {
                            lease_id,
                            log,
                        })
                    },
                )
            } else {
                state.fetching_projects.remove(&id);
                Task::none()
            }
        }
    }
}

pub(super) fn handle_history(state: &mut AppState, msg: HistoryMessage) -> Task<Message> {
    match msg {
        HistoryMessage::SearchChanged(s) => {
            state.history_search = s;
        }
        HistoryMessage::EntryToggled(id) => {
            if state.history_expanded.contains(&id) {
                state.history_expanded.remove(&id);
            } else {
                state.history_expanded.insert(id);
            }
        }
    }
    Task::none()
}

/// RFC-071 Amendment A7: every setting is saved when it changes — no
/// separate "Save settings" step. Each arm below applies the change to
/// `state.config` and then calls [`persist_config`], the one function every
/// setting-changing path in this app saves through — this one, zoom's
/// shortcuts (`app.rs`'s `ShortcutMessage::ZoomIn`/`ZoomOut`/`ZoomReset`,
/// which dispatch back into this function's `ZoomChanged` arm), and the
/// dashboard's Group/Sort/collapse (`handle_dashboard` below).
///
/// RFC-073 D12: `RefreshAutoChanged`/`MaxConcurrentChanged`/
/// `MaxLogEntriesChanged`/`FsDebounceSecs` now carry an already-valid
/// value chosen from a fixed list (one of `config.rs`'s own `*_STEPS`
/// arrays), the same shape `ZoomChanged` already had — RFC-038 Stage 2's
/// "parse the typed text, keep the edit buffer on failure" dance these four
/// used to do is gone with the typed fields themselves.
pub(super) fn handle_settings(state: &mut AppState, msg: SettingsMessage) -> Task<Message> {
    match msg {
        SettingsMessage::LocaleChanged(l) => {
            state.config.locale = l;
            state.catalog = knotra_ui::i18n::Catalog::for_locale(l);
            shared::persist_config(state);
            // RFC-075 stage 4 §2: "choosing closes it" — the select's own
            // id does not change across the rebuild this triggers, so
            // `knotra_ui::widget::focus_by_id_page` keeps real focus on it
            // by construction; only the open/closed flag needs clearing.
            state.settings_select_open = None;
        }
        SettingsMessage::ThemeChanged(choice) => {
            state.config.theme = choice;
            // RFC-087 D3: `state.system_appearance` is whatever the
            // subscription has already reported — choosing Same as
            // system applies it at once, with no wait for a fresh
            // answer.
            state.theme = knotra_ui::KnotraTheme::from_choice(choice, state.system_appearance);
            shared::persist_config(state);
            state.settings_select_open = None;
        }
        SettingsMessage::ZoomChanged(percent) => {
            state.config.zoom_percent = percent;
            shared::persist_config(state);
            state.settings_select_open = None;
        }
        SettingsMessage::RefreshAutoChanged(secs) => {
            state.config.refresh_interval_secs = secs;
            shared::persist_config(state);
            state.settings_select_open = None;
        }
        SettingsMessage::MaxConcurrentChanged(n) => {
            state.config.max_concurrent_reads = n;
            shared::persist_config(state);
            state.settings_select_open = None;
        }
        SettingsMessage::ExternalEditorChanged(s) => {
            state.settings_edit.external_editor = s.clone();
            state.config.external_editor = if s.trim().is_empty() {
                None
            } else {
                Some(s.trim().to_owned())
            };
            shared::persist_config(state);
        }
        SettingsMessage::ExternalMergeToolChanged(s) => {
            state.settings_edit.external_merge_tool = s.clone();
            state.config.external_merge_tool = if s.trim().is_empty() {
                None
            } else {
                Some(s.trim().to_owned())
            };
            shared::persist_config(state);
        }
        SettingsMessage::MaxLogEntriesChanged(n) => {
            state.config.max_log_entries = n;
            shared::persist_config(state);
            state.settings_select_open = None;
            // RFC-073 Amendment A5 §2: takes effect at once, both ways —
            // no setting needs a restart once this one does not (D13's
            // own result, below, becomes "none").
            if state.operation_logs.len() > n {
                // Lowering: truncate now, the same insert-then-truncate
                // `persist_log` already does for a newly completed
                // operation — here nothing new completed, so the
                // truncation has to happen in this handler instead. Drop
                // the truncated-away ids from `history_expanded` too:
                // nothing else in `knotra-app` refers to an entry by
                // position (`history.rs` and `detail_panel.rs` both only
                // ever `.iter()`/`.filter()` the list; `history_expanded`
                // is keyed by `OperationId`), so this is the one place
                // that needs it.
                let dropped = state.operation_logs.split_off(n);
                for log in &dropped {
                    state.history_expanded.remove(&log.result.operation_id);
                }
            } else if state.operation_logs.len() < n {
                // Raising: the in-memory list may already be shorter than
                // the new `n` (truncated to the previous, smaller limit),
                // so the rest has to come back from disk — as a `Task`,
                // off this update path.
                let paths = state.paths.clone();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || load_recent_logs(&paths, n))
                            .await
                            .expect("blocking task must not panic")
                    },
                    |loaded| Message::Background(BackgroundMessage::HistoryLogsReloaded(loaded)),
                );
            }
        }
        SettingsMessage::FsWatchEnabledChanged(v) => {
            // RFC-073 handoff Amendment A5 §5: the control is a checkbox
            // now, not a button whose own label already said "Disabled" —
            // its own checked/unchecked state is the status, so the extra
            // status-bar message (and `plain.activity.fs_watch_disabled`
            // with it) is gone.
            state.config.fs_watch_enabled = v;
            shared::persist_config(state);
        }
        SettingsMessage::FsDebounceSecs(secs) => {
            state.config.fs_debounce_secs = secs;
            shared::persist_config(state);
            state.settings_select_open = None;
        }
        SettingsMessage::AdvancedToggled => {
            state.settings_advanced_open = !state.settings_advanced_open;
        }
        SettingsMessage::SelectOpenChanged(which, opened) => {
            state.settings_select_open = opened.then_some(which);
        }
    }
    Task::none()
}

pub(super) fn handle_launch(state: &mut AppState, msg: LaunchMessage) -> Task<Message> {
    let (tool_path, file_path) = match msg {
        LaunchMessage::OpenInEditor(path) => (state.config.external_editor.clone(), path),
        LaunchMessage::OpenInMergeTool(path) => (state.config.external_merge_tool.clone(), path),
    };

    let Some(tool) = tool_path else {
        state.status_bar = Some(state.t("tool.not_configured").to_owned());
        return Task::none();
    };

    match knotra_vcs::process::host_command(&tool, None)
        .arg(&file_path)
        .spawn()
    {
        Ok(_) => {
            state.status_bar = Some(format!(
                "{} {} {:?}",
                state.t("plain.activity.launched"),
                tool,
                file_path
            ));
        }
        Err(e) => {
            state.status_bar = Some(format!("{} {}: {e}", state.t("tool.launch_failed"), tool));
        }
    }
    Task::none()
}

pub(super) fn handle_tag_push(state: &mut AppState, msg: TagPushMessage) -> Task<Message> {
    match msg {
        TagPushMessage::PushConfirmed => {
            let push = match &state.pending_tag_push {
                Some(p) => p.clone(),
                None => return Task::none(),
            };
            let Some(lease_id) = shared::acquire_operation(state, OperationOwner::TagPush) else {
                return Task::none();
            };
            if let Some(ref mut p) = state.pending_tag_push {
                p.is_pushing = true;
            }

            let projects: Vec<_> = push
                .project_ids
                .iter()
                .filter_map(|id| shared::find_project(state, id))
                .collect();
            let tag_name = push.freeze_name.clone();
            let max = state.config.max_concurrent_reads;

            Task::perform(
                async move {
                    use std::sync::Arc;
                    use tokio::sync::Semaphore;

                    let sem = Arc::new(Semaphore::new(max));
                    let mut handles = Vec::new();
                    for project in projects {
                        let sem = Arc::clone(&sem);
                        let tag = tag_name.clone();
                        handles.push(tokio::spawn(async move {
                            let _permit = sem.acquire().await.expect("open");
                            knotra_vcs::VcsAdapter::push_tag(&project, &tag).await
                        }));
                    }
                    let mut results = Vec::new();
                    for h in handles {
                        if let Ok(r) = h.await {
                            results.push(r);
                        }
                    }
                    let success = results.iter().filter(|r| r.success).count();
                    let failed = results.iter().filter(|r| !r.success).count();
                    (success, failed)
                },
                move |(success_count, fail_count)| {
                    Message::Background(BackgroundMessage::TagPushCompleted {
                        lease_id,
                        success_count,
                        fail_count,
                    })
                },
            )
        }

        TagPushMessage::PushDeclined => {
            if state
                .pending_tag_push
                .as_ref()
                .is_some_and(|push| push.is_pushing)
            {
                return Task::none();
            }
            state.pending_tag_push = None;
            Task::none()
        }
    }
}

pub(super) fn handle_selection(state: &mut AppState, msg: SelectionMessage) -> Task<Message> {
    let ordered: Vec<knotra_vcs::ProjectId> = state.visible_project_ids();

    match msg {
        // RFC-033 Amendment A2 D4: Select is about to disappear (hidden
        // while selection mode is on), so focus moves to the next thing
        // to do — the first shown project's checkbox — rather than being
        // left to land wherever the general page mechanism happens to
        // put it. Leaving selection mode, by any way, is
        // `settle_selection_mode_focus`'s own job in `focus_ops.rs`, run
        // after every message, so it catches every way out without this
        // function naming each one.
        SelectionMessage::ModeEntered => {
            state.selection_mode = true;
            return match ordered.first() {
                Some(id) => operation::focus(crate::view::ids::row::checkbox(id)),
                None => Task::none(),
            };
        }
        SelectionMessage::ModeExited => state.clear_selection_mode(),
        SelectionMessage::Toggled(id) => {
            let active_ids: std::collections::HashSet<_> = ordered.iter().cloned().collect();
            if !active_ids.contains(&id) {
                return Task::none();
            }
            state.selection_mode = true; // selecting anything enters mode
            state.selection.toggle(id);
        }
        SelectionMessage::SelectAll => {
            state.selection_mode = true;
            let ids = state.visible_project_ids();
            state.selection.clear();
            state.selection.select_all(&ids);
        }
        SelectionMessage::Clear => state.clear_selection_mode(),
    }
    Task::none()
}

pub(super) fn handle_palette(state: &mut AppState, msg: PaletteMessage) -> Task<Message> {
    match msg {
        PaletteMessage::Opened => {
            state.palette.open_palette();
            crate::state::palette::update_results(state);
        }
        PaletteMessage::Closed => state.palette.close(),
        PaletteMessage::QueryChanged(q) => {
            state.palette.query = q;
            state.palette.notice_key = None;
            state.palette.highlighted = None;
            crate::state::palette::update_results(state);
        }
        PaletteMessage::EntryClicked(i) => return dispatch_palette_entry(state, i, false),
        PaletteMessage::EntrySubmitted(i) => return dispatch_palette_entry(state, i, true),
        PaletteMessage::HighlightMoved(forward) => {
            crate::state::palette::move_highlight(state, forward);
        }
    }
    Task::none()
}

/// RFC-075 handoff "Get latest opens with focus" §1: shared by
/// `EntryClicked` (a mouse click) and `EntrySubmitted` (a real Enter press
/// on the search field) — the two ways a result is ever activated. Only
/// `from_keyboard` differs: when set, the dispatched command is wrapped in
/// `Message::KeyboardDispatch` so whichever window it opens, in whatever
/// later message that turns out to be, is read as reached from the
/// keyboard (see that variant's own doc).
fn dispatch_palette_entry(
    state: &mut AppState,
    index: usize,
    from_keyboard: bool,
) -> Task<Message> {
    match crate::state::palette::dispatch_entry(state, index) {
        crate::state::palette::PaletteDispatch::Dispatched(msg) => {
            state.palette.close();
            let msg = if from_keyboard {
                Message::KeyboardDispatch(Box::new(msg))
            } else {
                msg
            };
            Task::done(msg)
        }
        crate::state::palette::PaletteDispatch::Disabled(reason) => {
            state.palette.notice_key = Some(reason);
            Task::none()
        }
        crate::state::palette::PaletteDispatch::Noop => {
            state.palette.notice_key = Some("palette.disabled.unavailable");
            Task::none()
        }
    }
}

pub(super) fn handle_dashboard(state: &mut AppState, msg: DashboardMessage) -> Task<Message> {
    match msg {
        DashboardMessage::GroupingChanged(grouping) => {
            state.config.dashboard_grouping = grouping;
            // RFC-075 handoff "an open list can be used" §3: choosing
            // closes the list, same as every `SettingsMessage::*Changed`
            // handler already does for `settings_select_open` — this one
            // never did, so the open-list acceptance test caught it.
            state.arrange_select_open = None;
            shared::persist_config(state);
            Task::none()
        }
        DashboardMessage::SortChanged(sort) => {
            state.config.dashboard_sort = sort;
            state.arrange_select_open = None;
            shared::persist_config(state);
            Task::none()
        }
        DashboardMessage::TierToggled(tier) => {
            if state.config.dashboard_grouping == DashboardGrouping::Attention {
                match tier {
                    // RFC-073 A8 handoff D21: `Loading` carries no collapse
                    // toggle either — `section.rs` never dispatches this for
                    // it, same as `NeedsHelp` below.
                    crate::state::dashboard::DashboardTier::Loading => {}
                    crate::state::dashboard::DashboardTier::NeedsHelp => {}
                    crate::state::dashboard::DashboardTier::InProgress => {
                        state.config.dashboard_in_progress_collapsed =
                            !state.config.dashboard_in_progress_collapsed;
                    }
                    crate::state::dashboard::DashboardTier::AllSet => {
                        state.config.dashboard_all_set_collapsed =
                            !state.config.dashboard_all_set_collapsed;
                    }
                }
                shared::persist_config(state);
            }
            Task::none()
        }
        DashboardMessage::ArrangeToggled => {
            state.dashboard_arrange_open = !state.dashboard_arrange_open;
            // RFC-075 stage 2 §3: closing the panel closes whichever
            // select was open inside it too — it is about to stop being
            // drawn at all.
            if !state.dashboard_arrange_open {
                state.arrange_select_open = None;
            }
            // RFC-075 stage 2 Amendment A2 §2: revealing/removing the
            // panel inserts/removes a sibling in the toolbar's own
            // `column![row![...], arrange_panel]`, the same shape of
            // change `knotra_ui::widget::focus_by_id_page` (`view.rs`'s own
            // wrap of the page body) now keeps "Arrange" focused across
            // on its own; the explicit `operation::focus` stage 2 shipped
            // for this is removed (its own test still passes against the
            // general mechanism).
            Task::none()
        }
        DashboardMessage::ArrangeSelectOpenChanged(which, opened) => {
            state.arrange_select_open = opened.then_some(which);
            Task::none()
        }
    }
}
