//! Application state — single source of truth.

pub mod add_project_search;
pub mod changelog;
pub mod conflict_ops;
pub mod context;
pub mod dashboard;
pub mod detail_panel;
pub mod freezer;
pub mod layer;
pub mod palette;
pub mod sync;
pub mod topology;
pub mod workspace_mgr;

use std::collections::HashSet;

use knotra_ui::KnotraTheme;
use knotra_ui::i18n::Catalog;
use knotra_vcs::{
    OperationId, WorkspaceStatus,
    model::{
        operation::{OperationLog, ProjectOperationResult, RetryExclusionReason},
        project::ProjectId,
        workspace::Workspace,
    },
};

use crate::{
    config::{AppConfig, AppPaths, ConfigRead},
    message::{FilterMessage, StatusFilter},
    view::dashboard::WidthMode,
};

// ---------------------------------------------------------------------------
// Window size
// ---------------------------------------------------------------------------

/// The window size `main.rs` configures at startup. A single named constant
/// so `main.rs`'s `window::Settings` and `AppState`'s initial `width_mode`
/// (no resize event fires before the first frame) can never silently drift
/// apart (RFC-035 R8).
pub const INITIAL_WINDOW_SIZE: iced::Size = iced::Size::new(1100.0, 720.0);

// ---------------------------------------------------------------------------
// Screen
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Dashboard,
    History,
    Settings,
}

/// RFC-075 stage 2 §3: which of the Arrange panel's two selects, if any,
/// is open — `AppState::arrange_select_open`'s own value type. At most one
/// is ever open at a time (the panel's own rule); opening either closes
/// the other, by construction, since this is `Option<ArrangeSelect>`, not
/// two independent booleans.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrangeSelect {
    Group,
    Sort,
}

/// RFC-075 stage 4 §2: which of Settings' seven selects, if any, is open —
/// `AppState::settings_select_open`'s own value type, the same "at most one
/// at a time" shape [`ArrangeSelect`] already gives the Arrange panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSelect {
    Locale,
    Theme,
    Zoom,
    RefreshAuto,
    MaxConcurrent,
    MaxLogs,
    FsDebounce,
}

// ---------------------------------------------------------------------------
// Filter state
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct FilterState {
    pub search_text: String,
    pub active_group: Option<String>,
    pub status_filters: Vec<StatusFilter>,
}

impl FilterState {
    pub fn is_active(&self) -> bool {
        !self.search_text.is_empty()
            || self.active_group.is_some()
            || !self.status_filters.is_empty()
    }
    pub fn has_status_filter(&self, sf: &StatusFilter) -> bool {
        self.status_filters.contains(sf)
    }
}

// ---------------------------------------------------------------------------
// Dialog states
// ---------------------------------------------------------------------------

/// Which step of the Add Project flow is active.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum AddProjectStep {
    /// Step 1: choose a folder.
    #[default]
    ChooseFolder,
    /// The folder is a project: give it a display name.
    NameProject,
    /// RFC-076 D1/D2/D3: the folder is not a project — searching inside
    /// it, then its list.
    Search(add_project_search::SearchState),
}

#[derive(Debug, Clone, Default)]
pub struct AddProjectDialog {
    pub step: AddProjectStep,
    pub name: String,
    pub path: String,
    pub error: Option<String>,
    /// RFC-076 D4: set when `NameProject`'s own folder already matches a
    /// project in the workspace (`knotra_vcs::scan::same_folder`) — the
    /// name step then shows "This folder is already in this workspace."
    /// and offers no "Add project".
    pub already_in_workspace: bool,
    /// The next search's generation tag (RFC-076 stage 2 §2) — kept on
    /// the dialog itself, not reset per search, so two searches in the
    /// same dialog session never share a tag.
    pub next_search_generation: u64,
}

#[derive(Debug, Clone)]
pub struct ConfirmRemoveDialog {
    pub project_id: ProjectId,
    pub project_name: String,
}

/// A recently removed project that can be undone before the snackbar expires.
#[derive(Debug, Clone)]
pub struct UndoableRemoval {
    pub project: knotra_vcs::Project,
    /// Project status snapshot so re-adding restores display immediately.
    pub status_snapshot: Option<knotra_vcs::ProjectStatus>,
}

/// RFC-076 stage 3 D6: the one thing `recent_change` ever holds — a single
/// removal, or a batch of additions from the search's own list. Only one
/// Undo is ever offered, and it undoes whichever of these is latest; a new
/// change of either kind replaces whatever was here before.
#[derive(Debug, Clone)]
pub enum UndoableChange {
    Removed(Box<UndoableRemoval>),
    /// `ids` is what Undo actually removes (filtered to whichever are
    /// still in the workspace); `count` is what the snackbar's own text
    /// reports, fixed at the moment of the add.
    Added {
        ids: Vec<knotra_vcs::ProjectId>,
        count: usize,
    },
}

// ---------------------------------------------------------------------------
// Load phase
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadPhase {
    Startup,
    Refreshing,
    Ready,
}

// ---------------------------------------------------------------------------
// Settings edit buffer
// ---------------------------------------------------------------------------

/// Temporary edit buffer for the Settings screen.
/// Mirrors `AppConfig` but stores text fields as raw Strings for input widgets.
///
/// RFC-073 D12: `refresh_interval_secs`/`max_concurrent_reads`/
/// `max_log_entries`/`fs_debounce_secs` are gone from here — each is a
/// select now, drawn straight from `state.config`'s own value (the same
/// way `zoom_percent`/`theme`/`locale` already were), with no typed text
/// to buffer or validate.
#[derive(Debug, Clone)]
pub struct SettingsEdit {
    pub external_editor: String,
    pub external_merge_tool: String,
}

impl SettingsEdit {
    pub fn from_config(cfg: &AppConfig) -> Self {
        SettingsEdit {
            external_editor: cfg.external_editor.clone().unwrap_or_default(),
            external_merge_tool: cfg.external_merge_tool.clone().unwrap_or_default(),
        }
    }
}

/// Everything a loaded [`AppConfig`] drives in [`AppState`]: the config
/// itself, the theme, the catalog, and [`SettingsEdit`] -- computed in
/// this one place (RFC-079 Amendment A1 F1). Before this, `AppState::
/// new_with_paths` (start-up) and `app::startup_banner::read_config_again`
/// each rebuilt `theme`/`catalog` independently, and only `new_with_paths`
/// also rebuilt `settings_edit` -- so after Read again, Settings' own
/// editor/merge-tool text fields kept showing whatever was in effect
/// before, not the file's new values. A pure function
/// returning the four values, rather than an `&mut AppState` method,
/// because `new_with_paths` builds the whole struct as one literal and
/// cannot call a mutating method mid-construction.
pub struct ConfigApplied {
    pub theme: KnotraTheme,
    pub catalog: Catalog,
    pub settings_edit: SettingsEdit,
    pub config: AppConfig,
}

/// RFC-087 D3: `system` is the system's last known answer, passed in
/// rather than read fresh here — this function has no `&AppState` of its
/// own to read it from, and both callers already hold the right value:
/// `AppState::new_with_paths` has none yet (`SystemAppearance::default()`,
/// "no preference" on both axes, the same starting point `AppState`'s own
/// field below takes), `read_config_again` has whatever the subscription
/// has reported so far and must not reset it.
pub fn config_applied(config: AppConfig, system: snora::system::SystemAppearance) -> ConfigApplied {
    ConfigApplied {
        theme: KnotraTheme::from_choice(config.theme, system),
        catalog: Catalog::for_locale(config.locale),
        settings_edit: SettingsEdit::from_config(&config),
        config,
    }
}

// ---------------------------------------------------------------------------
// Tag push pending state
// ---------------------------------------------------------------------------

/// Tracks a pending offer to push freeze tags to the remote after success.
#[derive(Debug, Clone)]
pub struct PendingTagPush {
    pub freeze_name: String,
    pub project_ids: Vec<knotra_vcs::ProjectId>,
    pub is_pushing: bool,
}

// ---------------------------------------------------------------------------
// RFC-0009 — Selection model
// ---------------------------------------------------------------------------

/// Which projects the user has selected (checkboxes).
/// Drives the selection bar and bulk-action modals.
#[derive(Debug, Clone, Default)]
pub struct SelectionState {
    pub selected_ids: HashSet<knotra_vcs::ProjectId>,
    /// Last card clicked without Shift — for range-select anchor.
    pub anchor_id: Option<knotra_vcs::ProjectId>,
}

impl SelectionState {
    pub fn toggle(&mut self, id: knotra_vcs::ProjectId) {
        if self.selected_ids.contains(&id) {
            self.selected_ids.remove(&id);
            if self.selected_ids.is_empty() {
                self.anchor_id = None;
            } else if self.anchor_id.as_ref() == Some(&id) {
                self.anchor_id = self.selected_ids.iter().next().cloned();
            }
        } else {
            self.selected_ids.insert(id.clone());
            self.anchor_id = Some(id);
        }
    }

    pub fn clear(&mut self) {
        self.selected_ids.clear();
        self.anchor_id = None;
    }
    pub fn contains(&self, id: &knotra_vcs::ProjectId) -> bool {
        self.selected_ids.contains(id)
    }

    /// RFC-074 Amendment A1: whether no project is ticked **at all**,
    /// hidden ones included — the question "should selection mode end"
    /// needs, as opposed to `SelectionSummary::selected_count`'s "how many
    /// are ticked and shown", which actions use instead.
    pub fn is_empty(&self) -> bool {
        self.selected_ids.is_empty()
    }

    /// Select all projects.
    pub fn select_all(&mut self, ids: &[knotra_vcs::ProjectId]) {
        for id in ids {
            self.selected_ids.insert(id.clone());
        }
        if self.anchor_id.is_none() {
            self.anchor_id = ids.first().cloned();
        }
    }

    pub fn retain_ids(&mut self, ids: &HashSet<knotra_vcs::ProjectId>) {
        self.selected_ids.retain(|id| ids.contains(id));
        if self
            .anchor_id
            .as_ref()
            .is_some_and(|anchor| !self.selected_ids.contains(anchor))
        {
            self.anchor_id = self.selected_ids.iter().next().cloned();
        }
        if self.selected_ids.is_empty() {
            self.anchor_id = None;
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SelectionSummary {
    pub selected_count: usize,
    pub selected_ids: Vec<knotra_vcs::ProjectId>,
    pub visible_ids: Vec<knotra_vcs::ProjectId>,
    pub fetchable_ids: Vec<knotra_vcs::ProjectId>,
    pub has_upstream: bool,
}

// ---------------------------------------------------------------------------
// RFC-0011 — Activity strip
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub enum LatestOpState {
    #[default]
    Idle,
    Running {
        operation_id: OperationId,
        label: String,
        done: usize,
        total: usize,
    },
    Completed {
        log: OperationLog,
        retry: RetryAvailability,
    },
}

#[derive(Debug, Clone)]
pub enum ActivityRetryAction {
    FetchFailed {
        source_operation_id: OperationId,
        project_ids: Vec<ProjectId>,
    },
    ReviewSmartPull {
        source_operation_id: OperationId,
        project_ids: Vec<ProjectId>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryUnavailableReason {
    NoEligibleTargets,
    ContextSwitch,
    Freeze,
    FreezeRollback,
    StatusRefresh,
}

impl RetryUnavailableReason {
    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::NoEligibleTargets => "plain.activity.none_available",
            Self::ContextSwitch => "plain.activity.retry_context_again",
            Self::Freeze | Self::FreezeRollback => "plain.activity.retry_freeze_again",
            Self::StatusRefresh => "plain.activity.retry_refresh_again",
        }
    }
}

#[derive(Debug, Clone)]
pub enum RetryAvailability {
    Available(ActivityRetryAction),
    Unavailable(RetryUnavailableReason),
    NotApplicable,
}

#[derive(Debug, Clone)]
pub struct RetryExclusion {
    pub project_id: ProjectId,
    pub reason: RetryExclusionReason,
}

#[derive(Debug, Clone)]
pub struct FetchRetryRun {
    pub operation_id: OperationId,
    pub lease_id: OperationLeaseId,
    pub started_at: jiff::Timestamp,
    pub total: usize,
    pub completed: Vec<ProjectOperationResult>,
    pub exclusions: Vec<RetryExclusion>,
}

#[derive(Debug, Clone, Default)]
pub struct ActivityStripState {
    pub latest: LatestOpState,
    /// Seconds since the last operation completed (for auto-fade).
    pub completed_secs: u32,
    pub fetch_retry: Option<FetchRetryRun>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OperationLeaseId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationOwner {
    SingleFetch,
    BulkFetch,
    SmartPullPreparation,
    SmartPullExecution,
    ContextSwitch,
    FreezeValidation,
    FreezeExecution,
    ConflictMutation,
    TagPush,
    ActivityFetchRetry,
    ActivitySmartPullPreparation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationLease {
    pub id: OperationLeaseId,
    pub owner: OperationOwner,
}

#[derive(Debug, Default)]
pub struct OperationInterlock {
    active: Option<OperationLease>,
    next_id: u64,
}

impl OperationInterlock {
    pub fn try_acquire(&mut self, owner: OperationOwner) -> Option<OperationLeaseId> {
        if self.active.is_some() {
            return None;
        }
        self.next_id = self.next_id.checked_add(1)?;
        let id = OperationLeaseId(self.next_id);
        self.active = Some(OperationLease { id, owner });
        Some(id)
    }

    pub fn release_if_matches(&mut self, id: OperationLeaseId) -> bool {
        if self.active.is_some_and(|lease| lease.id == id) {
            self.active = None;
            true
        } else {
            false
        }
    }

    pub fn is_busy(&self) -> bool {
        self.active.is_some()
    }
}

// ---------------------------------------------------------------------------
// RFC-0012 — Command palette
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteEntryKind {
    Project,
    Workspace,
    Action,
}

#[derive(Debug, Clone)]
pub struct PaletteEntry {
    pub kind: PaletteEntryKind,
    pub label: String,
    /// Machine-readable id for dispatching (e.g. project id, action key).
    pub payload: String,
    /// i18n key for why this row cannot currently run.
    pub disabled_reason_key: Option<&'static str>,
}

#[derive(Debug, Clone, Default)]
pub struct PaletteState {
    pub open: bool,
    pub query: String,
    pub results: Vec<PaletteEntry>,
    /// Last disabled/no-op reason shown in the palette.
    pub notice_key: Option<&'static str>,
    /// RFC-075 stage 3 §4: which result ↓/↑ has highlighted, if any. Real
    /// focus never leaves the search field — this is a second cursor,
    /// drawn with snora's own ring tokens so it looks like focus without
    /// being a Tab stop.
    pub highlighted: Option<usize>,
}

impl PaletteState {
    pub fn open_palette(&mut self) {
        self.open = true;
        self.query.clear();
        self.notice_key = None;
        self.highlighted = None;
    }
    pub fn close(&mut self) {
        self.open = false;
        self.notice_key = None;
        self.highlighted = None;
    }
}

// ---------------------------------------------------------------------------
// RFC-0013 — Active modal discriminant
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ActiveModal {
    #[default]
    None,
    Pull,
    Tag,
    Switch,
    Resolve(knotra_vcs::ProjectId),
    Changelog,
}

/// Whether the keyboard cheat-sheet overlay is open.
#[derive(Debug, Clone, Default)]
pub struct KeyboardState {
    pub cheat_sheet_open: bool,
}

// ---------------------------------------------------------------------------
// AppState
// ---------------------------------------------------------------------------

pub struct AppState {
    pub screen: Screen,
    pub config: AppConfig,
    /// Filesystem paths used for config, workspace, and history persistence.
    pub paths: AppPaths,
    pub catalog: Catalog,
    pub theme: KnotraTheme,
    /// RFC-087 D3: the system's last answer, from the always-on
    /// `snora::system::appearance_changes()` subscription
    /// (`app::subscription`) — starts as [`Default`], "no preference" on
    /// both axes, matching a system that has genuinely answered that way,
    /// so a not-yet-answered start draws exactly as D2's own "nothing, or
    /// no answer" row does. `Message::SystemAppearanceChanged`'s handler
    /// is this field's only writer; `config_applied` is the only place
    /// that reads it to build `theme`, so start-up, Settings, "Read
    /// again", and a change in the system all build `theme` from the
    /// same pair (`config.theme`, this field) through the same function.
    pub system_appearance: snora::system::SystemAppearance,
    /// RFC-079 D1: what the most recent `load_config` found — at startup,
    /// or after Read again/Use default settings (RFC-079 Commit 3).
    /// `app/shared.rs::persist_config` reads this to decide whether, and
    /// how, a setting change may write `config.toml` (D2); the startup
    /// banner (Commit 3) reads it to compose its own sentence.
    pub config_read: ConfigRead,
    /// RFC-079 D2: once `Some`, the path `config.toml`'s original bytes
    /// were kept under this session (`config::keep_unreadable_copy`) —
    /// `persist_config`'s own write gate makes this copy at most once per
    /// distinct [`Self::config_read`] episode, never again once it is
    /// `Some`.
    pub config_kept_copy_path: Option<std::path::PathBuf>,
    /// RFC-079 D2: `true` once keeping that copy has failed — `config.toml`
    /// is never written for the rest of this run, and the banner shows
    /// `startup.settings_session_only` instead of saving silently failing
    /// over and over.
    pub config_session_only: bool,
    /// RFC-079 D3: `×` closed the startup banner for this run — it comes
    /// back only on the next start, per D3's own text, so this is never
    /// reset mid-session once set.
    pub config_banner_closed: bool,
    /// RFC-079 D3: "Show details" is open — the parser's own raw message
    /// (case b) and/or each unreadable workspace file's path and error
    /// (Commit 4), both otherwise hidden.
    pub startup_banner_details_open: bool,
    /// RFC-079 D3's "Unresolvable folders" case: `AppPaths::resolve`'s own
    /// warning, when the usual config/data directories could not be
    /// determined — the startup banner's `startup.folders_unresolved`
    /// sentence, read alongside [`Self::config_read`] rather than through
    /// `status_bar`.
    pub paths_unresolved_warning: Option<String>,
    /// RFC-079 D4: `persistence::load_workspaces`'s own per-file errors
    /// (each entry already combines that file's path and its own read/
    /// parse error) — reported by the startup banner's `startup.workspace_
    /// unreadable`, under Show details, rather than only `tracing::warn!`.
    /// Populated from Commit 4 on; always empty through Commits 1-3.
    pub workspace_unreadable: Vec<String>,
    pub workspace: Option<Workspace>,
    pub workspace_status: Option<WorkspaceStatus>,
    pub load_phase: LoadPhase,
    pub filter: FilterState,
    pub operation_logs: Vec<OperationLog>,
    /// RFC-047 D2: entries `load_recent_logs` could not read or parse,
    /// within the most-recent-`max_log_entries` window loaded at startup.
    /// Deliberately not folded into `operation_logs` — this is a startup
    /// fact about the history directory, not a property of the in-memory
    /// list, and five other sites read `operation_logs` (including
    /// `background/mod.rs`, which appends to it at runtime as operations
    /// complete) without needing to know or preserve this count.
    pub history_unreadable_count: usize,
    /// RFC-047 D3: the history directory itself could not be read, distinct
    /// from a directory that has simply never been created (genuinely "no
    /// history yet" — see `persistence::LoadedLogs`'s own doc comment).
    pub history_directory_unreadable: bool,
    pub history_search: String,
    pub status_bar: Option<String>,
    pub add_project_dialog: Option<AddProjectDialog>,
    pub confirm_remove_dialog: Option<ConfirmRemoveDialog>,
    pub fetching_projects: HashSet<ProjectId>,
    pub is_refreshing: bool,
    /// History: which log entry IDs are currently expanded.
    pub history_expanded: std::collections::HashSet<knotra_vcs::OperationId>,
    /// Settings: in-progress edit buffer (mirrors config until saved).
    pub settings_edit: SettingsEdit,
    /// Settings: last save result message.
    pub settings_save_msg: Option<String>,
    /// Sync Center state.
    pub sync: sync::SyncCenterState,
    /// Context Operations state.
    pub context_ops: context::ContextOpsState,
    /// Freezer state.
    pub freezer: freezer::FreezerState,
    /// Conflict resolution state.
    pub conflict_ops: conflict_ops::ConflictOpsState,
    /// Changelog aggregation state.
    pub changelog: changelog::ChangelogState,
    /// Dependency topology state.
    pub topology: topology::TopologyState,
    /// All loaded workspaces (active index = active_workspace_idx).
    pub all_workspaces: Vec<knotra_vcs::Workspace>,
    /// Index into `all_workspaces` for the currently active workspace.
    pub active_workspace_idx: usize,
    /// Workspace management dialog state.
    pub workspace_mgr: workspace_mgr::WorkspaceMgrState,
    /// Missing-path projects detected at last refresh.
    pub missing_projects: std::collections::HashSet<knotra_vcs::ProjectId>,
    /// Post-freeze: offer to push tags to remote.
    pub pending_tag_push: Option<PendingTagPush>,
    /// Global ownership guard for VCS launch paths.
    pub operation_interlock: OperationInterlock,
    /// File-system change poller (used by the FS-watch Subscription).
    pub fs_poller: knotra_vcs::FsPoller,
    // ------------------------------------------------------------------
    // RFC-0009 selection model
    // ------------------------------------------------------------------
    pub selection: SelectionState,
    // ------------------------------------------------------------------
    // RFC-0011 activity strip
    // ------------------------------------------------------------------
    pub activity: ActivityStripState,
    // ------------------------------------------------------------------
    // RFC-0012 command palette
    // ------------------------------------------------------------------
    pub palette: PaletteState,
    // RFC-0016 keyboard state
    // ------------------------------------------------------------------
    pub keyboard: KeyboardState,
    // ------------------------------------------------------------------
    // RFC-0014 project detail panel
    // ------------------------------------------------------------------
    pub detail_panel: detail_panel::DetailPanelState,
    // ------------------------------------------------------------------
    // RFC-0013 active modal
    // ------------------------------------------------------------------
    pub active_modal: ActiveModal,
    /// True = selection mode active (checkboxes visible, selection bar shown).
    /// Off by default — cards are clean until the user explicitly selects.
    pub selection_mode: bool,
    /// Whether to show technical command details in modal result views.
    /// Toggled by the "Show details" / "Hide details" button in result screens.
    pub show_op_details: bool,
    /// RFC-035 R8, renamed by RFC-073 D2: whether the
    /// "Arrange" disclosure holding the grouping/sorting selects is open.
    /// RFC-073 Amendment A6 §1 removed the toolbar's only other such flag
    /// (the compact chip overflow, `⋯`) — Compact now shares this same
    /// control and this same flag with Standard/Wide. Not cleared on
    /// resize (a stale `true` while the panel happens to be hidden is
    /// harmless).
    pub dashboard_arrange_open: bool,
    /// RFC-075 stage 2 §3: which Arrange select is open, if any — `None`
    /// whenever the panel itself is closed (`ArrangeToggled`'s own
    /// handler clears it), and always cleared on leaving the dashboard
    /// (`Message::Navigate`), so it can never point at a select that is
    /// not drawn. Escape closes only the open select, never this plus the
    /// panel: snora's own `Select` captures Escape itself while open and
    /// answers with `on_open_change(false)` directly (confirmed from its
    /// own doc comment, `select.rs`), before knotra's subscription-level
    /// `ShortcutMessage::Close` could ever see the key — so no extra
    /// routing is needed here for that rule to hold.
    pub arrange_select_open: Option<ArrangeSelect>,
    /// RFC-073 D11: whether Settings' "Advanced" disclosure is open.
    /// **Not saved** — `app.rs`'s `Message::Navigate` resets this to
    /// `false` every time Settings is entered, so it is always closed on
    /// a fresh visit, the same as this field's own default.
    pub settings_advanced_open: bool,
    /// RFC-075 stage 4 §2: which of Settings' own selects, if any, is open
    /// — reset to `None` whenever `screen != Screen::Settings`
    /// (`app.rs`'s `Message::Navigate`), the same lifetime
    /// `arrange_select_open` already has for the dashboard.
    pub settings_select_open: Option<SettingsSelect>,
    /// The latest removal or addition still eligible for undo — one slot
    /// for either (RFC-076 stage 3 D6), cleared by the next action, an
    /// explicit Dismiss, or any workspace change (switching, creating,
    /// deleting — without this, Undo could cross from the
    /// workspace a removal happened in into whichever one is open now).
    pub recent_change: Option<UndoableChange>,
    // ------------------------------------------------------------------
    // RFC-036 keyboard focus traversal — retired RFC-075 stage 3: every
    // window's own controls are real snora focus targets now, with no
    // knotra-focus value left anywhere to track (`app/focus_ops.rs`).
    // ------------------------------------------------------------------
    /// RFC-075 stage 3 Amendment A1 §2: whether the window on top right now
    /// (`layer::top_layer`) was reached "from the keyboard" or by a click —
    /// `None` while no window is open. Lives beside `top_layer`'s own
    /// concerns (`state/layer.rs`); `app/focus_ops.rs::settle_layer_focus`
    /// is its only reader and its only writer.
    pub window_focus_mode: Option<layer::WindowFocusMode>,
    // ------------------------------------------------------------------
    // RFC-035 R8 responsive mode
    // ------------------------------------------------------------------
    /// The dashboard's width-derived presentation mode (RFC-035 R8).
    /// **Reversed from a `responsive`-computed, `AppState`-excluded value
    /// (RFC-035's original Internal Design §Responsive strategy) to a real
    /// state field, fed by `Message::WindowResized`**: `focus_order` runs
    /// inside `update()`, where
    /// no `responsive` closure's `Size` is reachable, so keyboard order and
    /// rendering could not derive from the same value under the original
    /// mechanism. See `width_mode.rs`'s module doc for the full history.
    pub width_mode: WidthMode,
    /// The window's current width in logical pixels (RFC-051 D1) — kept
    /// alongside `width_mode` rather than only the derived band, so overlay
    /// sizing (`OverlayWidth::pixels`) can scale continuously with the
    /// window instead of only in `WidthMode`'s coarse steps. Set on the same
    /// line as `width_mode` in `Message::WindowResized`'s handler, and
    /// seeded here from the same `INITIAL_WINDOW_SIZE` — the two must never
    /// be set independently, which is what R2's pairing test checks.
    pub window_width: f32,
    /// The window's current height in logical pixels — the same
    /// kind of value `window_width` already is, for the same reason: a
    /// `responsive`-computed height would be unreachable from `update()`
    /// (the same gap RFC-035 found for width, which is why
    /// `window_width` is a real state field rather than `responsive`'s own
    /// closure argument; see `width_mode.rs`'s module doc for that history).
    /// `iced::window::resize_events()` already reports a *logical* size —
    /// confirmed by instrument: at 150% zoom, a 1280×720
    /// physical window resizes to `Size { width: 853.3333, height: 480.0 }`,
    /// `iced_winit`'s own `to_logical(scale_factor)` conversion already
    /// dividing out knotra's zoom before `Message::WindowResized` ever
    /// carries it. So this needs no separate zoom division of its own —
    /// set on the same line as `window_width`, straight from
    /// `Message::WindowResized`'s own `size.height`. Used by
    /// `knotra_ui::widget::overlay::surface` to bound a dialog's body
    /// height to what the window actually gives it, replacing the fixed
    /// `BODY_MAX_HEIGHT` constant that only held at 100% zoom.
    pub window_height: f32,
}

impl AppState {
    #[cfg(test)]
    pub fn new(config: AppConfig) -> Self {
        Self::new_with_paths(config, AppPaths::resolve().0)
    }

    pub fn new_with_paths(config: AppConfig, paths: AppPaths) -> Self {
        let system_appearance = snora::system::SystemAppearance::default();
        let applied = config_applied(config, system_appearance);

        // RFC-033 Amendment A3: seeded from `INITIAL_WINDOW_SIZE` divided
        // by the *saved* zoom, not from `INITIAL_WINDOW_SIZE` unmodified —
        // `iced_winit`'s own `to_logical(scale_factor)` conversion already
        // divides knotra's zoom out of every real `Message::WindowResized`
        // (confirmed in `window_height`'s own doc comment below), but the
        // very first frame renders before that message ever arrives, so
        // without this a saved zoom other than 100% left `width_mode` and
        // `window_width`/`window_height` wrong for exactly one frame —
        // long enough to squeeze a control that reads them on that frame
        // alone (confirmed live: a saved 150% zoom at the default
        // 1100x720 window squeezed the shell header's own Settings button
        // on this first frame). `zoom_percent` is always one of
        // `ZOOM_STEPS` (never 0) once loaded, so this division is safe.
        let zoom_scale = applied.config.zoom_percent as f32 / 100.0;
        let initial_window_width = INITIAL_WINDOW_SIZE.width / zoom_scale;
        let initial_window_height = INITIAL_WINDOW_SIZE.height / zoom_scale;

        AppState {
            screen: Screen::Dashboard,
            catalog: applied.catalog,
            theme: applied.theme,
            system_appearance,
            config_read: ConfigRead::AllRead,
            config_kept_copy_path: None,
            config_session_only: false,
            config_banner_closed: false,
            startup_banner_details_open: false,
            paths_unresolved_warning: None,
            workspace_unreadable: Vec::new(),
            workspace: None,
            workspace_status: None,
            load_phase: LoadPhase::Startup,
            filter: FilterState::default(),
            operation_logs: Vec::new(),
            history_unreadable_count: 0,
            history_directory_unreadable: false,
            history_search: String::new(),
            status_bar: None,
            add_project_dialog: None,
            confirm_remove_dialog: None,
            fetching_projects: HashSet::new(),
            is_refreshing: false,
            history_expanded: std::collections::HashSet::new(),
            settings_edit: applied.settings_edit,
            settings_save_msg: None,
            sync: sync::SyncCenterState::default(),
            context_ops: context::ContextOpsState::default(),
            freezer: freezer::FreezerState::default(),
            conflict_ops: conflict_ops::ConflictOpsState::default(),
            changelog: changelog::ChangelogState::default(),
            topology: topology::TopologyState::default(),
            all_workspaces: Vec::new(),
            active_workspace_idx: 0,
            workspace_mgr: workspace_mgr::WorkspaceMgrState::default(),
            missing_projects: std::collections::HashSet::new(),
            pending_tag_push: None,
            operation_interlock: OperationInterlock::default(),
            fs_poller: knotra_vcs::FsPoller::default(),
            selection: SelectionState::default(),
            activity: ActivityStripState::default(),
            palette: PaletteState::default(),
            keyboard: KeyboardState::default(),
            detail_panel: detail_panel::DetailPanelState::default(),
            active_modal: ActiveModal::default(),
            selection_mode: false,
            show_op_details: false,
            dashboard_arrange_open: false,
            arrange_select_open: None,
            settings_advanced_open: false,
            settings_select_open: None,
            recent_change: None,
            window_focus_mode: None,
            width_mode: WidthMode::from_width(initial_window_width),
            window_width: initial_window_width,
            window_height: initial_window_height,
            paths,
            config: applied.config,
        }
    }

    pub fn t(&self, key: &'static str) -> &'static str {
        self.catalog.t(key)
    }

    pub fn apply_filter(&mut self, msg: FilterMessage) {
        match msg {
            FilterMessage::SearchChanged(s) => self.filter.search_text = s,
            FilterMessage::StatusFilterToggled(sf) => {
                if let Some(pos) = self.filter.status_filters.iter().position(|f| f == &sf) {
                    self.filter.status_filters.remove(pos);
                } else {
                    self.filter.status_filters.push(sf);
                }
            }
            FilterMessage::AllFiltersCleared => self.filter = FilterState::default(),
        }
    }

    pub fn visible_project_ids(&self) -> Vec<knotra_vcs::ProjectId> {
        self.dashboard_display().ordered_selectable_ids
    }

    /// RFC-035 R15, extended by RFC-073 D16 W3. Returns
    /// the **catalog key**, not translated text — it did call
    /// `self.t(...)` and hand back the already-resolved string, which the
    /// command palette's own call site (`state/palette.rs::
    /// visible_projects_available`) then wrapped straight into
    /// `PaletteAvailability::Disabled`, a field documented and everywhere
    /// else used to hold a key the palette's view later translates itself
    /// (`view/command_palette.rs`'s `state.t(reason_key)`). Translating
    /// twice is usually harmless (a key that resolves to real text is
    /// idempotent under `t()` only by accident — nothing guarantees a
    /// translated sentence is never itself, coincidentally, also a valid
    /// key — but did not happen to break here), **except** that `Catalog::t`
    /// asserts its *input* is a registered key: in a debug build, calling it
    /// on already-translated text (which registers as no key at all) fires
    /// `debug_assert!` and panics, as the owner hit doing exactly this
    /// through the RFC-075 comparison build.
    ///
    /// The one other caller, the toolbar's Select control
    /// (`view/dashboard/toolbar.rs::select_mode_reason`), is fixed to
    /// translate the key itself where it renders — so the two surfaces
    /// still cannot pick different wording for the same cause (the reason
    /// this method exists at all), each now translating its own copy of the
    /// same key exactly once.
    ///
    /// `None` when at least one project is currently selectable.
    pub fn visible_projects_unavailable_reason_key(&self) -> Option<&'static str> {
        if !self.visible_project_ids().is_empty() {
            return None;
        }
        let no_projects_registered = self
            .workspace
            .as_ref()
            .is_none_or(|workspace| workspace.projects.is_empty());
        if no_projects_registered {
            return Some("plain.selection.no_projects_registered");
        }
        let display = self.dashboard_display();
        let all_in_closed_groups = !display.sections.is_empty()
            && display.sections.iter().all(|section| section.collapsed);
        Some(if all_in_closed_groups {
            "plain.selection.all_in_closed_groups"
        } else {
            "plain.selection.no_visible_projects"
        })
    }

    /// A project's *current* name, looked up by id across every
    /// registered workspace — not only the active one, since a logged
    /// operation can name a project that now lives in a different
    /// workspace, or that was moved since. Used both to fill
    /// `ProjectOperationResult.project_name` at construction time, for a
    /// site that starts with only an id (`app/background/mod.rs`'s
    /// `skipped_retry_result`), and as the "current name" branch of
    /// History's own three-way resolver (`view/history.rs`'s
    /// `resolve_project_name`).
    pub fn find_project_name(&self, id: &knotra_vcs::ProjectId) -> Option<String> {
        self.all_workspaces
            .iter()
            .flat_map(|ws| &ws.projects)
            .find(|p| &p.id == id)
            .map(|p| p.name.clone())
    }

    /// RFC-071 D5: a status filter chip's own count.
    pub fn status_filter_count(&self, filter: &StatusFilter) -> usize {
        let projects = self
            .workspace
            .as_ref()
            .map(|ws| ws.projects.as_slice())
            .unwrap_or(&[]);
        dashboard::count_for_filter(
            projects,
            self.workspace_status.as_ref(),
            &self.missing_projects,
            filter,
        )
    }

    pub fn dashboard_display(&self) -> dashboard::DashboardDisplay<'_> {
        let projects = self
            .workspace
            .as_ref()
            .map(|ws| ws.projects.as_slice())
            .unwrap_or(&[]);
        dashboard::build_dashboard_display(
            projects,
            self.workspace_status.as_ref(),
            &self.missing_projects,
            &self.filter,
            dashboard::DashboardDisplayOptions {
                grouping: self.config.dashboard_grouping,
                sort: self.config.dashboard_sort,
                in_progress_collapsed: self.config.dashboard_in_progress_collapsed,
                all_set_collapsed: self.config.dashboard_all_set_collapsed,
            },
        )
    }

    pub fn selection_summary(&self) -> SelectionSummary {
        let visible_ids = self.visible_project_ids();
        let selected_ids: Vec<_> = visible_ids
            .iter()
            .filter(|id| self.selection.selected_ids.contains(*id))
            .cloned()
            .collect();

        let fetchable_ids: Vec<_> = selected_ids
            .iter()
            .filter(|id| !self.missing_projects.contains(*id))
            .cloned()
            .collect();

        let has_upstream = self.workspace_status.as_ref().is_some_and(|status| {
            status.projects.iter().any(|project_status| {
                selected_ids.contains(&project_status.project_id)
                    && project_status.remote.upstream.is_some()
                    && !self.missing_projects.contains(&project_status.project_id)
            })
        });

        SelectionSummary {
            selected_count: selected_ids.len(),
            selected_ids,
            visible_ids,
            fetchable_ids,
            has_upstream,
        }
    }

    /// RFC-074 Amendment A1 (D6): a tick is removed only when its project
    /// is gone from the open workspace — never for being filtered,
    /// grouped into a collapsed section, or temporarily out of a search.
    /// Call this only where a project actually leaves `self.workspace`
    /// (today, only `WorkspaceMessage::RemoveProjectConfirmed`); every
    /// other reconciliation call this replaced is simply gone, not moved,
    /// since filtering/grouping/sorting/collapsing/refreshing never
    /// remove a project from the workspace itself.
    pub fn prune_selection_to_existing_projects(&mut self) {
        let existing_ids: HashSet<_> = self
            .workspace
            .as_ref()
            .map(|ws| ws.projects.iter().map(|p| p.id.clone()).collect())
            .unwrap_or_default();
        self.selection.retain_ids(&existing_ids);
    }

    pub fn clear_selection_mode(&mut self) {
        self.selection.clear();
        self.selection_mode = false;
    }
}

#[cfg(test)]
mod tests;
