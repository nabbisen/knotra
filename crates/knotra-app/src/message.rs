//! All `Message` variants for the knotra GUI.

use knotra_vcs::{
    ContextList, ContextSwitchResult, ContextTarget, FreezeResult, FreezeValidation, ProjectId,
    WorkspaceStatus,
    model::operation::{OperationId, OperationLog, SmartPullPlan, SmartPullProgress},
    model::workspace::WorkspaceId,
};

use crate::state::sync::RetryPreparationId;
use crate::state::{OperationLeaseId, Screen};

#[derive(Debug, Clone)]
pub enum Message {
    Navigate(Screen),
    Workspace(WorkspaceMessage),
    Project(ProjectMessage),
    Sync(SyncMessage),
    Context(ContextMessage),
    Freezer(FreezerMessage),
    History(HistoryMessage),
    Settings(SettingsMessage),
    Background(BackgroundMessage),
    Filter(FilterMessage),
    /// Open an external tool (editor or merge tool).
    Launch(LaunchMessage),
    TagPush(TagPushMessage),
    ConflictOps(ConflictOpsMessage),
    Changelog(ChangelogMessage),
    Shortcut(ShortcutMessage),
    Selection(SelectionMessage),
    Activity(ActivityMessage),
    Palette(PaletteMessage),
    Dashboard(DashboardMessage),
    KeyEvent(KeyboardMessage),
    DetailPanel(DetailPanelMessage),
    /// Periodic tick from the FS-watch subscription.
    FsWatchTick,
    /// Request to write text to the system clipboard.
    CopyToClipboard(String),
    /// RFC-080 D3: a Copy beside a shown recovery/finishing command —
    /// writes it to the clipboard and shows "Copied.", the same feedback
    /// `ConflictOpsMessage::CopyFinishCommandRequested` gives the Resolve
    /// sheet's own Copy. Unlike `CopyToClipboard` above, which gives no
    /// feedback at all (History's export text), every command this
    /// carries is itself the one thing the user asked to copy, so saying
    /// so is always right.
    CopyCommand(String),
    /// Toggle "Show details / Hide details" in modal result screens (RFC-0021 Phase 2).
    ToggleOpDetails,
    Tick,
    /// RFC-035 R8: the window resized. Recomputes
    /// `state.width_mode` — iced's own documented subscription shape
    /// (`iced-0.14.0/src/lib.rs:358`), not a knotra-invented mechanism.
    WindowResized(iced::Size),
    /// RFC-087 D3: the system's color scheme/contrast preference, the
    /// current value or a changed one — `snora::system::
    /// appearance_changes()`'s own item, mapped straight through by
    /// `app::subscription`. Stores the new answer in `state.
    /// system_appearance` and rebuilds `state.theme` only when `state.
    /// config.theme` is `ThemeChoice::System` — any other choice means
    /// this changes nothing on screen. Does nothing else: no save, no
    /// status read, no focus change.
    SystemAppearanceChanged(snora::system::SystemAppearance),
    /// RFC-075 stage 3 Amendment A1 §2: a just-opened window's keyboard/
    /// mouse mode, resolved asynchronously (`knotra_ui::widget::keyed::
    /// tab_anchor`'s own result) by `app/focus_ops.rs::settle_layer_focus`
    /// — `update()` can only mutate `state.window_focus_mode` on a message
    /// it dispatches, never from inside the `Task::then` closure that reads
    /// the anchor, so this round-trips the answer back in. Never produced
    /// anywhere else.
    WindowFocusModeResolved(crate::state::layer::WindowFocusMode),
    StartupBanner(StartupBannerMessage),
    /// RFC-075 handoff "Get latest opens with focus" §1: wraps a command a
    /// keyboard activation dispatches as a separate, later message
    /// (`PaletteMessage::EntrySubmitted`'s own handler, so far the only
    /// such dispatch point) — so whichever window that command opens, in
    /// whatever later message that turns out to be, is read by
    /// `app::update`'s own `is_shortcut` check the same as a direct
    /// `Message::Shortcut`, instead of racing `knotra_ui::widget::keyed::
    /// tab_anchor` for an answer that can no longer be right once the
    /// window that dispatched this (the palette) has already closed and
    /// nothing on the page is really focused any more. Unwrapped by
    /// `app::update` before `update_inner` ever sees it — every other
    /// message handler always sees the real, un-wrapped message.
    KeyboardDispatch(Box<Message>),
}

/// RFC-079 D2/D3: the startup banner's own actions.
#[derive(Debug, Clone)]
pub enum StartupBannerMessage {
    /// Case b only: re-reads `config.toml` from disk.
    ReadAgainRequested,
    /// Case b only: keeps the broken file's own bytes, then starts saving
    /// the in-memory (default) settings normally.
    UseDefaultSettingsRequested,
    /// Toggles the parser's own raw message / each unreadable workspace
    /// file's path and error, both otherwise hidden.
    ShowDetailsToggled,
    /// `×`: closes the banner for this run (RFC-079 D3 — it returns on the next
    /// start while the cause remains).
    Dismissed,
}

// --- Workspace ---
#[derive(Debug, Clone)]
pub enum WorkspaceMessage {
    RefreshRequested,
    WorkspaceSwitched(WorkspaceId),
    /// Open/close the shell's workspace-switcher dropdown (RFC-034 R12).
    SwitcherToggled,
    // Project management
    AddProjectDialogOpened,
    AddProjectNameChanged(String),
    AddProjectPathChanged(String),
    /// Advance from Step 1 (folder) to Step 2 (name) in the guided flow.
    AddProjectNextStep,
    AddProjectConfirmed,
    AddProjectCancelled,
    /// "Back" on Step 2 (name): return to Step 1 (folder), keeping it.
    AddProjectBack,
    /// User clicked the folder browse button.
    BrowsePathRequested,
    /// Native folder dialog returned (None = cancelled).
    BrowsePathSelected(Option<String>),
    /// RFC-076 stage 2 §2: a progress tick from the search running for
    /// `generation`, with how many projects it has found so far.
    AddProjectSearchProgress(u64, usize),
    /// RFC-076 stage 2 §2: the search for `generation` finished (or
    /// stopped). Applied only if `generation` still matches the dialog's
    /// current search and the dialog is still open — otherwise dropped
    /// (a stale result, from a closed dialog or a since-superseded
    /// search).
    AddProjectSearchCompleted(u64, knotra_vcs::scan::ScanResult),
    /// "Stop" during a search.
    AddProjectSearchStopRequested,
    /// A found row's own tick, by its path relative to the chosen folder.
    AddProjectSearchTickToggled(std::path::PathBuf),
    /// "All": ticks every found row if any is unticked, else unticks all.
    AddProjectSearchAllToggled,
    /// "Add projects (n)": adds every ticked row.
    AddProjectSearchConfirmed,
    /// "Back" from the search's list (or its "nothing found" line) to
    /// Step 1.
    AddProjectSearchBack,
    RemoveProjectRequested(ProjectId),
    RemoveProjectConfirmed(ProjectId),
    RemoveProjectCancelled,
    /// Undo the most recent change eligible for it — a removal, or a
    /// batch add from the search's list (RFC-0021 Phase 5; RFC-076 stage
    /// 3 D6 generalized this from removal-only to one slot for either).
    UndoRecentChange,
    /// Dismiss the undo snackbar without undoing.
    DismissUndoSnackbar,
    // Multi-workspace management
    CreateWorkspaceDialogOpened,
    CreateWorkspaceNameChanged(String),
    CreateWorkspaceConfirmed,
    CreateWorkspaceCancelled,
    RenameWorkspaceDialogOpened,
    /// RFC-073 D4: Settings' "Workspaces" section lists every workspace,
    /// not only the active one — this opens the same rename dialog, for
    /// the named workspace rather than always the active one.
    RenameWorkspaceDialogOpenedFor(WorkspaceId),
    RenameWorkspaceNameChanged(String),
    RenameWorkspaceConfirmed,
    RenameWorkspaceCancelled,
    DeleteWorkspaceRequested,
    /// RFC-073 D4: the Settings-section counterpart of
    /// `RenameWorkspaceDialogOpenedFor` — same dialog, any workspace.
    DeleteWorkspaceRequestedFor(WorkspaceId),
    DeleteWorkspaceConfirmed,
    DeleteWorkspaceCancelled,
}

// --- Project ---
#[derive(Debug, Clone)]
pub enum ProjectMessage {
    StatusRefreshRequested(ProjectId),
    FetchRequested(ProjectId),
}

// --- Sync ---
#[derive(Debug, Clone)]
pub enum SyncMessage {
    DispositionChanged(ProjectId, knotra_vcs::SmartPullDisposition),
    BulkFetchRequested,
    BulkFetchAllRequested,
    SmartPullPlanRequested,
    SmartPullConfirmed(SmartPullPlan),
    BulkPullRequested,
    /// RFC-074 Stage 3 D3: a dashboard row's own "Get latest safely" —
    /// opens the plan for exactly this one project, never the selection.
    RowPullRequested(ProjectId),
    ExecuteRequested,
    ModalClosed,
    Cancelled,
}

// --- Context ---
#[derive(Debug, Clone)]
pub enum ContextMessage {
    OpenRequested(Option<ProjectId>),
    SearchChanged(String),
    SwitchTargetChosen(ProjectId, ContextTarget, String),
    SwitchConfirmed,
    SwitchCancelled,
    BulkOpenRequested,
    BulkModalClosed,
    /// RFC-075 stage 3 §4: ↓ (`true`)/↑ (`false`) moving the highlight.
    HighlightMoved(bool),
}

// --- Freezer ---
#[derive(Debug, Clone)]
pub enum FreezerMessage {
    /// User navigated to the Freezer screen.
    OpenRequested,
    /// User typed in the freeze-point name field.
    NameChanged(String),
    /// User typed in the optional tag annotation message field.
    TagMessageChanged(String),
    BulkOpenRequested,
    BulkModalClosed,
    /// User requested pre-execution validation.
    ValidateRequested,
    /// User confirmed execution after seeing the validation results.
    ExecuteConfirmed,
}

// --- History ---
#[derive(Debug, Clone)]
pub enum HistoryMessage {
    SearchChanged(String),
    EntryToggled(OperationId),
}

// --- Settings ---
#[derive(Debug, Clone)]
pub enum SettingsMessage {
    LocaleChanged(knotra_ui::i18n::Locale),
    ThemeChanged(knotra_ui::ThemeChoice),
    /// RFC-071 D11: the Settings "Zoom" select, and the zoom shortcuts
    /// (`app.rs`'s `ShortcutMessage::ZoomIn`/`ZoomOut`/`ZoomReset` all
    /// dispatch through this same message, having already computed the new
    /// percent) — one saving path for both, per D11's "saved like every
    /// other setting".
    ZoomChanged(u16),
    // RFC-073 D12: these four now carry the already-valid value selected
    // from a fixed list (`config.rs`'s own `*_STEPS` arrays) — the same
    // shape as `ZoomChanged` above, not RFC-038 Stage 2's typed text any
    // more. There is no unparseable case left to carry or validate.
    RefreshAutoChanged(u32),
    MaxConcurrentChanged(usize),
    ExternalEditorChanged(String),
    ExternalMergeToolChanged(String),
    MaxLogEntriesChanged(usize),
    FsWatchEnabledChanged(bool),
    FsDebounceSecs(u32),
    /// RFC-073 D11: Settings' "Advanced" disclosure.
    AdvancedToggled,
    /// RFC-075 stage 4 §2: one Settings select's own `on_open_change` —
    /// `true` opens it (closing any other, `AppState::settings_select_open`
    /// being an `Option`, not seven booleans), `false` closes it (the
    /// trigger pressed again while open, or snora's own Escape handling).
    /// Each "Changed" handler above additionally closes its own select on
    /// choosing — unlike `DashboardMessage::ArrangeSelectOpenChanged`'s own
    /// siblings, which do not (RFC-073, untouched by this stage).
    SelectOpenChanged(crate::state::SettingsSelect, bool),
}

// --- Background ---
#[derive(Debug, Clone)]
pub enum BackgroundMessage {
    WorkspaceStatusRefreshed(WorkspaceStatus),
    SingleFetchCompleted {
        lease_id: OperationLeaseId,
        log: OperationLog,
    },
    /// `progress` is boxed — `SmartPullProgress` embeds a
    /// `ProjectOperationResult` by value, so it grew with that struct too,
    /// and was already `Message`'s actual size driver (confirmed by
    /// measuring `std::mem::size_of` directly). See
    /// `BackgroundMessage::ConflictOperationCompleted`'s own doc comment
    /// for why a targeted box here, not `Message::Background` as a whole.
    SmartPullProjectCompleted {
        lease_id: OperationLeaseId,
        progress: Box<SmartPullProgress>,
    },
    /// `result` is boxed, same reasoning as
    /// `ConflictOperationCompleted`'s own doc comment.
    ActivityFetchRetryProjectCompleted {
        lease_id: OperationLeaseId,
        operation_id: OperationId,
        result: Box<knotra_vcs::model::operation::ProjectOperationResult>,
    },
    SmartPullRetryStatusReady {
        request_id: RetryPreparationId,
        workspace_id: WorkspaceId,
        lease_id: OperationLeaseId,
        statuses: Vec<knotra_vcs::ProjectStatus>,
    },
    SmartPullPlanReady(SmartPullPlan),
    ContextListLoaded(ContextList),
    /// Conflict file list loaded, with which Git operations are in
    /// progress for the same project — fetched together so the
    /// Resolve sheet's "Stop this fix attempt" is never enabled from stale
    /// or missing data.
    ConflictFilesLoaded {
        detail: knotra_vcs::ProjectConflictDetail,
        operations: Vec<knotra_vcs::OperationInProgress>,
        /// RFC-089 Amendment A3 D10: the id [`ConflictOpsState::start_read`]
        /// gave the read this is an answer to — stale otherwise.
        read_id: u64,
    },
    /// Conflict mutation completed, with refreshed conflict state and which
    /// Git operations are in progress afterward.
    ///
    /// `result` is boxed — `ProjectOperationResult` grew by one
    /// field (`project_name`), which pushed `Message`'s own largest-vs-
    /// second-largest variant gap over clippy's `large_enum_variant`
    /// threshold. Boxing just this one field (the actual size driver,
    /// confirmed by measuring `std::mem::size_of` directly rather than
    /// guessing) fixes it without boxing the whole `BackgroundMessage`
    /// payload, which `Message::Background`'s ~40 call sites would have
    /// made a far larger change for the same result.
    ConflictOperationCompleted {
        lease_id: OperationLeaseId,
        result: Box<knotra_vcs::model::operation::ProjectOperationResult>,
        detail: knotra_vcs::ProjectConflictDetail,
        operations: Vec<knotra_vcs::OperationInProgress>,
        /// RFC-077 D4: `Some(op)` when this completion is Stop's own —
        /// the operation it stopped, read before the mutation (the same
        /// cached fetch the Stop control's enabled state was decided
        /// from) — so a successful Stop can show the right one of the
        /// five Stopped sentences. `None` for every other conflict
        /// mutation (Mark done).
        stopped_operation: Option<knotra_vcs::GitOperation>,
    },
    /// Changelog draft generated.
    ChangelogDraftReady {
        request_id: u64,
        draft: knotra_vcs::ChangelogDraft,
    },
    /// Topology graph scanned.
    TopologyScanned(knotra_vcs::DependencyGraph),
    /// Tag push completed for all offered projects.
    TagPushCompleted {
        lease_id: OperationLeaseId,
        success_count: usize,
        fail_count: usize,
    },
    /// Validation phase completed.
    FreezeValidationDone {
        lease_id: OperationLeaseId,
        validation: FreezeValidation,
    },
    /// Execution phase completed.
    FreezeExecutionDone {
        lease_id: OperationLeaseId,
        result: FreezeResult,
    },
    /// `result` is boxed, same reasoning as
    /// `ConflictOperationCompleted`'s own doc comment —
    /// `ContextSwitchResult` also embeds a `ProjectOperationResult` by
    /// value (`operation_result`), and was the actual remaining size
    /// driver once the three sibling variants above were boxed.
    ContextSwitchDone {
        lease_id: OperationLeaseId,
        result: Box<ContextSwitchResult>,
    },
    /// Recent-commits list loaded for the detail panel (RFC-039 D4).
    RecentCommitsLoaded(knotra_vcs::RecentCommits),
    /// RFC-073 Amendment A5 §2: "Operation log size" raised — the larger
    /// window re-read from disk, off the update path.
    HistoryLogsReloaded(crate::persistence::LoadedLogs),
}

// --- Filter ---
#[derive(Debug, Clone)]
pub enum FilterMessage {
    SearchChanged(String),
    StatusFilterToggled(StatusFilter),
    AllFiltersCleared,
}

// RFC-073 D5: `Conflict` is gone — every project needing a resolution
// choice already needs help (`DashboardCause::Conflict` still carries
// that reason on the "Needs help" row itself; only the chip/filter that
// duplicated it as its own meaning is removed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusFilter {
    AllSet,
    Behind,
    Ahead,
    Dirty,
    NeedsHelp,
}
impl StatusFilter {
    pub fn label_key(&self) -> &'static str {
        match self {
            StatusFilter::AllSet => "filter.all_set",
            StatusFilter::Behind => "filter.behind",
            StatusFilter::Ahead => "filter.ahead",
            StatusFilter::Dirty => "filter.dirty",
            StatusFilter::NeedsHelp => "filter.needs_help",
        }
    }
}

#[derive(Debug, Clone)]
pub enum DashboardMessage {
    GroupingChanged(crate::config::DashboardGrouping),
    SortChanged(crate::config::DashboardSort),
    TierToggled(crate::state::dashboard::DashboardTier),
    /// RFC-035 R8, renamed by RFC-073 D2: the
    /// "Arrange" disclosure holding the grouping/sorting selects.
    ArrangeToggled,
    /// RFC-075 stage 2 §3: one Arrange select's own `on_open_change` —
    /// `true` opens it (closing the other, since `AppState::
    /// arrange_select_open` is an `Option`, not two booleans), `false`
    /// closes it (the trigger pressed again while open, a choice made, or
    /// snora's own Escape handling — see that field's own doc comment).
    ArrangeSelectOpenChanged(crate::state::ArrangeSelect, bool),
}

// --- Conflict resolution ---
#[derive(Debug, Clone)]
pub enum ConflictOpsMessage {
    OpenRequested(Option<ProjectId>),
    ProjectSelected(ProjectId),
    MarkResolvedRequested {
        project_id: ProjectId,
        file_path: String,
    },
    AbortMergeRequested(ProjectId),
    /// RFC-067: "Stop this fix attempt" — enters `ConfirmStop`, runs nothing.
    StopRequested(ProjectId),
    /// RFC-067: "Keep fixing", Escape, or the scrim from `ConfirmStop` — returns to
    /// `Browsing`, runs nothing.
    StopCancelled,
    /// RFC-0021 Phase 3: open a conflicted file in the configured external editor.
    OpenInEditorRequested(String),
    /// Open a conflicted file in the configured merge tool.
    OpenInMergeToolRequested(String),
    /// RFC-0013: close the resolve panel.
    PanelClosed,
    /// RFC-077 D2: "Ready to finish"'s own Copy — the finish command
    /// itself, already chosen by the view (`finish_command`), so the
    /// handler only writes it to the clipboard and shows "Copied."
    CopyFinishCommandRequested(String),
}

// --- Changelog ---
#[derive(Debug, Clone)]
pub enum ChangelogMessage {
    BulkOpenRequested,
    SinceRefChanged(String),
    ProjectToggled(ProjectId, bool),
    GenerateRequested,
    CopyRequested,
    CollectRequested,
    ModalClosed,
}

// --- Tag push (post-freeze) ---
#[derive(Debug, Clone)]
pub enum TagPushMessage {
    /// User accepted the push.
    PushConfirmed,
    /// User declined.
    PushDeclined,
}

// --- External tool launch ---
#[derive(Debug, Clone)]
pub enum LaunchMessage {
    /// Open a file path in the configured external editor.
    OpenInEditor(String),
    /// Open a file path in the configured merge tool.
    OpenInMergeTool(String),
}

// --- Shortcuts ---
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutMessage {
    Refresh,
    OpenContextOps,
    OpenFreezer,
    /// `Ctrl`/`Cmd`+`/` — unconditional, unchanged from before RFC-036.
    FocusSearch,
    Close,
    /// RFC-036 R1: Tab.
    FocusNext,
    /// RFC-036 R1: Shift-Tab.
    FocusPrevious,
    /// RFC-036 R4: bare `/`, gated on text-input focus so a literal `/`
    /// typed into a field is never intercepted.
    FocusSearchBare,
    /// RFC-035 R22, `j` only as of RFC-066 D5 (`↓` is now
    /// [`ShortcutMessage::ArrowDown`]) — card arrow-navigation, coarser
    /// than Tab (moves between dashboard rows only, skipping their
    /// internal controls). Gated on text-input focus in `handle_shortcut`,
    /// consistent with `FocusSearchBare` even though iced 0.14's
    /// `text_input` does not itself consume `j`/`k` — the gate
    /// is for the user's typing, not to resolve a widget-level key
    /// conflict. D5: does nothing while a window is
    /// open — already true today, since `advance_card_focus` already
    /// no-ops whenever `top_layer` is `Some`.
    CardFocusNext,
    /// `k` only. See [`ShortcutMessage::CardFocusNext`].
    CardFocusPrevious,
    /// RFC-066 D5: `↓`. Card arrow-navigation on the dashboard (same as
    /// `CardFocusNext` there, unchanged); inside a window, the same as
    /// Tab — advances that window's own order. Split from `CardFocusNext`
    /// because the two must now differ while a window is open, where they
    /// used to be identical.
    ArrowDown,
    /// RFC-066 D5: `↑`. See [`ShortcutMessage::ArrowDown`].
    ArrowUp,
    /// RFC-071 D11: `Ctrl+Plus`/`Ctrl+=`. Does nothing while a window is
    /// open (RFC-066's rule, same gate as `OpenContextOps`/`OpenFreezer`).
    ZoomIn,
    /// RFC-071 D11: `Ctrl+Minus`. See [`ShortcutMessage::ZoomIn`].
    ZoomOut,
    /// RFC-071 D11: `Ctrl+0`. See [`ShortcutMessage::ZoomIn`].
    ZoomReset,
}

// ---------------------------------------------------------------------------
// RFC-0009 — Selection messages
// ---------------------------------------------------------------------------
#[derive(Debug, Clone)]
pub enum SelectionMessage {
    Toggled(ProjectId),
    SelectAll,
    Clear,
    /// Enter selection mode (show checkboxes).
    ModeEntered,
    /// Exit selection mode and clear selection.
    ModeExited,
}

// ---------------------------------------------------------------------------
// RFC-0011 — Activity strip messages
// ---------------------------------------------------------------------------
#[derive(Debug, Clone)]
pub enum ActivityMessage {
    RetryRequested { source_operation_id: OperationId },
    DetailsRequested { operation_id: OperationId },
}

// ---------------------------------------------------------------------------
// RFC-0012 — Command palette messages
// ---------------------------------------------------------------------------
#[derive(Debug, Clone)]
pub enum PaletteMessage {
    Opened,
    Closed,
    QueryChanged(String),
    /// A real mouse click on a result row's own button (`on_press`).
    EntryClicked(usize),
    /// RFC-075 handoff "Get latest opens with focus" §1: the same result,
    /// activated by a real Enter press on the search field instead
    /// (`styled_text_input`'s own `on_submit`) — results are not Tab stops
    /// of their own (this window's only entry is the search field), so this
    /// is the one and only way a keyboard reader ever activates one.
    /// Carried as its own variant, not folded into [`EntryClicked`], so the
    /// dispatch handler can tell a keyboard activation from a mouse click
    /// and wrap the command it dispatches in [`Message::KeyboardDispatch`]
    /// — marking the window that command goes on to open as reached from
    /// the keyboard — a click never does.
    EntrySubmitted(usize),
    /// RFC-075 stage 3 §4: ↓ (`true`)/↑ (`false`) moving the highlight.
    HighlightMoved(bool),
}

// ---------------------------------------------------------------------------
// RFC-0016 — Keyboard messages
// ---------------------------------------------------------------------------
#[derive(Debug, Clone)]
pub enum KeyboardMessage {
    CheatSheetToggled,
}

// ---------------------------------------------------------------------------
// RFC-0014 — Detail panel messages
// ---------------------------------------------------------------------------
#[derive(Debug, Clone)]
pub enum DetailPanelMessage {
    Opened(ProjectId),
    Closed,
}
