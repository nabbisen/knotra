//! RFC-075 stage 3 §3: entry and return, in one place. Replaces RFC-066
//! D3's own `settle_layer_focus` (knotra's declared-order model) with one
//! that returns `operation::focus(id)` directly against real snora focus —
//! every window's own controls are real `Control`/`text_input` targets now
//! (stage 3 §2), so there is no declared order left to advance through.
//!
//! What stays from before this stage (named explicitly, RFC-066 D1/D3's own
//! `Layer`/`top_layer` machinery): [`close_topmost_layer`] (Escape/the
//! scrim), [`smart_pull_is_running`]/[`freezer_is_running`] (RFC-067's own
//! running-operation guards). What retires:
//! `overlay_focus_order`, `layer_focus` (the order+entry dispatcher),
//! `advance_focus`, `activate_focused`, `ring()`, and every window's own
//! `layer_focus`/`focus_order` — replaced by each window's own `entry_id`,
//! dispatched here.

use iced::Task;
use iced::widget::operation;

use crate::{
    message::{ChangelogMessage, ContextMessage, FreezerMessage, Message, SyncMessage},
    state::{
        AppState, Screen,
        freezer::FreezerPhase,
        layer::{self, Layer, WindowFocusMode},
        sync::SyncPhase,
    },
    view::{
        add_project_modal, command_palette, dashboard, ids,
        overlays::{
            changelog_entry_id, conflict_close_message, conflict_entry_id, context_switch_entry_id,
            freezer_entry_id, smart_pull_entry_id,
        },
        remove_project_dialog, shell, shortcuts_overlay, workspace_manager,
    },
};

/// RFC-075 stage 3 §3: `layer`'s own entry control, for whichever phase it
/// is in right now — the one place every window's own `entry_id` is looked
/// up, so [`settle_layer_focus`] always asks the same question every
/// window's own view module answers for itself. `app::update` also calls
/// this directly, *before* dispatching, to snapshot the entry the layer on
/// top had before the message — see [`settle_layer_focus`]'s own doc
/// comment for why. `pub(crate)`, re-exported by `app.rs` under
/// `#[cfg(test)]`: RFC-077 handoff §4's own dialog-enumeration test
/// (`keyboard_acceptance.rs`) calls this exact function, exhaustive over
/// every [`Layer`] variant already, rather than re-deriving the same match
/// a second time where it could drift from this one.
pub(crate) fn entry_id(state: &AppState, layer: &Layer) -> Option<iced::widget::Id> {
    match layer {
        Layer::WorkspaceCreate | Layer::WorkspaceRename | Layer::WorkspaceDelete => {
            workspace_manager::entry_id(state)
        }
        Layer::Palette => command_palette::entry_id(state),
        Layer::AddProject => add_project_modal::entry_id(state),
        Layer::SaveReleasePoint => freezer_entry_id(state),
        Layer::Resolve(id) => conflict_entry_id(state, id),
        Layer::GenerateNotes => changelog_entry_id(state),
        Layer::ChangeWorkArea => context_switch_entry_id(state),
        Layer::GetLatest => smart_pull_entry_id(state),
        Layer::WorkspaceMenu => shell::switcher_menu_entry_id(state),
        Layer::ShortcutsSheet => Some(shortcuts_overlay::entry_id()),
        Layer::RemoveProject => remove_project_dialog::entry_id(state),
    }
}

fn focus_entry(state: &AppState, layer: &Layer) -> Task<Message> {
    match entry_id(state, layer) {
        Some(id) => operation::focus(id),
        None => Task::none(),
    }
}

/// RFC-075 handoff "Get latest opens with focus" Amendment A1 §1: the one
/// place `Message::WindowFocusModeResolved`'s own handler (`app.rs`) calls
/// into when its answer is "Keyboard" — against whichever layer is on top
/// *right now*, and that layer's own entry *right now*, never a value
/// captured earlier. `settle_layer_focus`'s own async branch used to close
/// over the entry it saw the moment a window opened and carry that stale
/// value all the way into this same focus call; a window that opens before
/// its plan is ready (so with no entry yet) kept that `None` even after the
/// plan became ready and a real entry (e.g. Cancel) existed, and the
/// window-answer race left nothing ever focused. Reading both `top_layer`
/// and `entry_id` fresh, only once the answer is actually known, means
/// whichever of "the plan becomes ready" and "the answer arrives" happens
/// second always sees the other's result already applied to `state`.
pub(super) fn focus_top_layer_entry_now(state: &AppState) -> Task<Message> {
    match layer::top_layer(state) {
        Some(layer) => focus_entry(state, &layer),
        None => Task::none(),
    }
}

/// RFC-075 stage 3 §3, revised by Amendment A1 §2: one step, run after every
/// `update()` call with the layer that was on top *before* the message was
/// handled, and whether that message itself was a keyboard shortcut
/// (`Message::Shortcut`, produced only from a real `keyboard::Event` — never
/// from a mouse click). Also the sole reader *and* writer of
/// `state.window_focus_mode` (`Keyboard`/`Mouse`, `None` while no window is
/// open) — no window-opening site anywhere else sets focus or this mode.
/// RFC-075 handoff "Get latest opens with focus" §1 widens what counts as
/// "a keyboard shortcut" here: `app::update` also sets `is_shortcut` for a
/// command a keyboard activation dispatched as its own, later message
/// (`Message::KeyboardDispatch`'s own doc) — a window that command goes on
/// to open, in that very call, is reached from the keyboard exactly like a
/// direct shortcut, with nothing here needing to know the two cases apart.
///
/// - **A different layer is on top** (`before != current`):
///   - **no layer now** (the window closed): `window_focus_mode` resets to
///     `None`. With `snora::Inert`, the page's own `FollowsId` wrap already
///     freezes its memory of what was focused the moment the survey it
///     reads goes empty (the window taking focus is what empties it) and
///     resumes tracking the instant the survey is non-empty again — so
///     "return to the control that opened it, or its neighbour" happens
///     with no explicit code here (see `knotra_ui::widget::keyed::
///     FollowsId::follow`'s own doc). `Inert`'s own native opener-focus
///     restore cannot do this job itself: it parks whatever the page's
///     content holds at the next redraw, but by then this step has already
///     moved focus onto the window's own entry, so the page's own content
///     holds nothing for `Inert` to park — the return must come from the
///     page's own memory, not the engine's. In `Mouse` mode nothing was
///     ever focused inside the window, so there is nothing for `FollowsId`
///     to have frozen either — closing it simply leaves focus wherever it
///     already was.
///   - **a window is now on top, replacing a different one** (both
///     `before` and `current` are `Some`, e.g. a palette command opening a
///     different window outright): **inherits the old window's mode,
///     unchanged** (Amendment A1 §2) — `window_focus_mode` is left exactly
///     as it was, and the new layer's entry is focused only if that
///     inherited mode is `Keyboard`. Before this amendment this always
///     focused the entry regardless of how the first window in the chain
///     was reached.
///   - **a window just opened from nothing** (`before` is `None`): a
///     shortcut (`is_shortcut`) always means `Keyboard` mode, focused
///     synchronously. Otherwise the mode depends on whether a page control
///     held real focus the moment it opened — asked of `knotra_ui::
///     widget::keyed::tab_anchor` (which reflects the page's own
///     last-known focus even while frozen), resolved only *after* this
///     function returns, so the mode itself cannot be written here
///     synchronously; the `Task::then` closure only emits
///     `Message::WindowFocusModeResolved`, never a focus of its own
///     (RFC-075 handoff "Get latest opens with focus" Amendment A1 §1) —
///     a window that opens before its own plan is ready has no entry yet,
///     so capturing one here and focusing it from this closure, once the
///     answer arrives, could only ever focus whatever the window had at
///     the moment it opened, not whatever it has now. `update_inner`'s own
///     `Message::WindowFocusModeResolved` arm is the one place that
///     focuses, reading the top layer's entry fresh at that point
///     (`focus_top_layer_entry_now`) — by which time a plan that raced this
///     answer has either already arrived or has not, and either order
///     reaches the same, correct entry. A click leaves nothing focused
///     (RFC-121: a click presses without focusing), so the anchor reports
///     none, the window resolves to `Mouse` mode, and nothing is focused.
/// - **The same layer is on top, still open:** nothing happens at all
///   unless `window_focus_mode` is `Keyboard` — Amendment A1 §2's "phase
///   change focuses the new entry only in keyboard mode; in mouse mode
///   nothing is focused, and no ring appears". In
///   `Keyboard` mode, compares `before_entry` (the layer's own entry
///   *before* the message, snapshotted by `app::update` while `state`
///   still held it) against this layer's entry *now*. A real phase
///   transition changes this for every window in this file (each one's
///   own `entry_id` is phase-keyed) — a plain edit inside an unchanged
///   phase (typing in a field, toggling a disposition `reserved` already
///   kept focus on) never does. Only on a genuine change does this step
///   run at all; once it does, it focuses the new entry
///   **unconditionally** — RFC-075 stage-3's own rule
///   (`rfcs/handoffs/075-one-keyboard-model/stage-3-windows.md`, §3): "the
///   phase changes inside a window that holds keyboard focus: focus goes
///   to the new phase's entry." An earlier version of this step first
///   asked whether anything was *already* really focused, and skipped the
///   move if so — a condition the rule above never had. iced's own
///   diffing matches widgets by tree position, not id, so after a phase
///   change "something is focused" could mean only that a different
///   control had silently inherited the old one's focus by sitting where
///   it used to sit; `knotra_ui::widget::keyed::FollowsId`'s own id-order
///   fallback then handed that focus to a neighbour by old id order,
///   and the real entry was skipped — found when RFC-033 Amendment A1's
///   footer reorder moved a dialog's Cancel to the same tracked position
///   its next phase's own entry occupies, but true of any window whose
///   phases ever put different controls at the same position
///   (`rfcs/handoffs/033-ui-ux-foundation-shell-and-overlay-contracts/
///   footers-and-reasons-amendment-a1-phase-change-focus.md`). The
///   `entry_now == before_entry` guard just above is still what stops a
///   later, unrelated message from re-focusing anything: nothing here
///   ever fires except on a genuine phase change.
pub(super) fn settle_layer_focus(
    state: &mut AppState,
    before: Option<Layer>,
    before_entry: Option<iced::widget::Id>,
    is_shortcut: bool,
) -> Task<Message> {
    let current = layer::top_layer(state);

    if current != before {
        return match (&before, &current) {
            (_, None) => {
                state.window_focus_mode = None;
                Task::none()
            }
            (Some(_), Some(layer)) => {
                if state.window_focus_mode == Some(WindowFocusMode::Keyboard) {
                    focus_entry(state, layer)
                } else {
                    Task::none()
                }
            }
            (None, Some(layer)) => {
                if is_shortcut {
                    state.window_focus_mode = Some(WindowFocusMode::Keyboard);
                    return focus_entry(state, layer);
                }
                // Amendment A1 §1: no entry is captured here any more —
                // this arm's only job is to find out which mode the
                // window opened in. `Message::WindowFocusModeResolved`'s
                // own handler (`app.rs`) is the one place that focuses,
                // reading the entry fresh once the answer actually
                // arrives (`focus_top_layer_entry_now`) rather than
                // whatever this function saw the moment the window first
                // opened, which may have had no entry at all (e.g. a plan
                // still being built).
                knotra_ui::widget::keyed::tab_anchor(knotra_ui::widget::keyed::Scope::Page).then(
                    |anchor| {
                        let mode = if anchor.is_some_and(|a| a.focused.is_some()) {
                            WindowFocusMode::Keyboard
                        } else {
                            WindowFocusMode::Mouse
                        };
                        Task::done(Message::WindowFocusModeResolved(mode))
                    },
                )
            }
        };
    }

    let Some(layer) = current else {
        return Task::none();
    };
    if state.window_focus_mode != Some(WindowFocusMode::Keyboard) {
        return Task::none();
    }
    let entry_now = entry_id(state, &layer);
    if entry_now == before_entry {
        return Task::none();
    }
    match entry_now {
        Some(id) => operation::focus(id),
        None => Task::none(),
    }
}

/// RFC-075 stage 3 §1: the detail panel's own entry and return — it is
/// not a [`Layer`]/window (it renders inline in the page, under stage 2's
/// one page-wide `focus_by_id` wrap, not through `AppLayout::dialog`/
/// `.sheet`), so [`settle_layer_focus`] never sees it and `snora::Inert`
/// never freezes the page's own memory for it either. It opens only by a
/// press on a project's own name control, or from a palette command — no
/// bare global shortcut reaches it with nothing already focused — so
/// "from the keyboard" here is decided purely by `tab_anchor`: a click
/// never focuses (RFC-121), so only a real prior focus (the row itself,
/// or the palette's own field) can be behind this.
///
/// **Return in the common case**: the panel's own entry
/// (`detail_panel::close()`) is itself one of the page's own tracked ids
/// (the panel is inline, not a separate wrap), so moving focus onto it
/// when the panel opens overwrites the page's own memory of the row that
/// opened it — unlike the window case, nothing here freezes that memory
/// first. So the return is computed explicitly, from `before`'s own
/// project id (`DetailPanelMessage::Opened` is the only way in, always
/// from that exact row's name control) rather than relied on from the
/// page's own tracking. If that row is gone (its project was removed
/// while the panel was open), `operation::focus` on its id simply finds
/// nothing, and the page's own `FollowsId` wrap's general neighbour
/// fallback (A1's own rule, tracking whatever it last remembered) takes
/// over from there — not a precise "neighbour of this exact row", but
/// focus lands somewhere sensible rather than nowhere.
pub(super) fn settle_detail_panel_focus(
    state: &AppState,
    before: Option<knotra_vcs::ProjectId>,
) -> Task<Message> {
    let current = state.detail_panel.open_project_id.clone();
    if current == before {
        return Task::none();
    }
    match (before, current) {
        (None, Some(_)) => knotra_ui::widget::keyed::tab_anchor(
            knotra_ui::widget::keyed::Scope::Page,
        )
        .then(|anchor| {
            if anchor.is_some_and(|a| a.focused.is_some()) {
                operation::focus(crate::view::ids::detail_panel::close())
            } else {
                Task::none()
            }
        }),
        (Some(opener), None) => operation::focus(crate::view::ids::row::name(&opener)),
        _ => Task::none(),
    }
}

/// RFC-033 Amendment A2 D4, made exact by its own Amendment A1: "Leaving
/// selection mode, by any way, puts focus on Select — only where Select
/// is drawn." There are several ways out (found by instrument):
/// `SelectionMessage::ModeExited`/`::Clear`, `Esc` (`close_topmost_layer`'s
/// `None` branch), and a project removal or an undo that empties the
/// selection (`workspace.rs`). Rather than naming each at its own call
/// site, this compares selection mode before and after every message, the
/// same shape as [`settle_layer_focus`] — so a future way out is covered
/// without this function needing to learn about it. Entering selection
/// mode by pressing Select is handled at that one call site instead
/// (`handle_selection`'s own `ModeEntered` arm), since unlike leaving, the
/// destination there depends on *how* it was entered (ticking a row keeps
/// focus where it is; pressing Select moves it to the first checkbox).
///
/// **Amendment A1's own fix**: iced 0.14's `focus` operation unfocuses
/// every focusable whose id is not the target (`iced_core`'s own
/// `focusable.rs`). Focusing Select when it is not drawn is not itself a
/// visible loss — `knotra_ui::widget::keyed::FollowsId::follow` finds
/// nothing really focused afterward and moves focus to a surviving
/// neighbour of whatever it remembers, so no user-visible failure has been
/// shown either way. Asking for focus only where Select is drawn still
/// leaves that choice to the one rule that already decides it, rather than
/// to two rules whose order has to be relied on. Select is drawn only when
/// the Dashboard is showing, no window is open on top, and
/// [`dashboard::select_button_visible`] holds — the same three conditions
/// `view.rs`'s own toolbar render reads, so this and the view cannot
/// disagree about whether Select exists to focus. Anywhere else, this
/// returns `Task::none()` and leaves the page's own focus rules
/// (`settle_layer_focus`, run just before this in `app.rs`'s own
/// `Task::batch`) as the only thing that moved focus.
pub(super) fn settle_selection_mode_focus(state: &AppState, before: bool) -> Task<Message> {
    let select_is_drawn = matches!(state.screen, Screen::Dashboard)
        && layer::top_layer(state).is_none()
        && dashboard::select_button_visible(state);
    if before && !state.selection_mode && select_is_drawn {
        operation::focus(crate::view::ids::toolbar::select_mode())
    } else {
        Task::none()
    }
}

/// RFC-035 R22's card arrow-navigation, RFC-075 D6: `↑`/`↓`/
/// `j`/`k` move real focus among `dashboard::card_focus_ids`'s row-name
/// ids — a distinct, narrower traversal from Tab's. A no-op on any screen
/// but the dashboard, and while a window is open.
///
/// **Not synchronous any more**: with no `state.dashboard_focus` left to
/// read (RFC-075 retires it — nothing on the page tracks its own focus any
/// more, snora's real widget focus is the only copy), "which card, if any,
/// holds focus right now" can only be asked of the live tree, the same way
/// [`knotra_ui::widget::keyboard::traverse_wrapping`] asks it. Also guards
/// the one case D6 and the handoff's §2 both call out: the search field is
/// a real Tab target too (an ordinary `text_input`), and arrow keys must
/// not steal focus away from it — compared by id, since it is the one and
/// only text field in this traversal's reach.
///
/// **Entry from off-card focus** (the toolbar, a section header, the
/// selection bar, or nothing at all — none of which are members of
/// `card_focus_ids`) **always lands on the first card, for either
/// direction** — [`knotra_ui::widget::keyboard::focus_among`]'s own "focus
/// on none of `ids` lands on `ids[0]`" rule, unchanged from the retired
/// synchronous version's own entry behaviour ("first card
/// either way", chosen for being simpler to predict than a
/// direction-dependent entry point).
pub(super) fn advance_card_focus(state: &AppState, forward: bool) -> Task<Message> {
    if layer::top_layer(state).is_some() || !matches!(state.screen, Screen::Dashboard) {
        return Task::none();
    }

    let ids = dashboard::card_focus_ids(state);
    if ids.is_empty() {
        return Task::none();
    }
    let search_id = crate::view::ids::toolbar::search();

    knotra_ui::widget::keyboard::focused_id().then(move |current| {
        if current.as_ref() == Some(&search_id) {
            Task::none()
        } else {
            knotra_ui::widget::keyboard::focus_among(ids.clone(), forward)
        }
    })
}

/// RFC-075 stage 3 §4: ↓/↑ while the command palette is open move its own
/// highlight, not real focus (§4's one exception — the results are plain
/// iced buttons, not Tab stops).
pub(super) fn palette_highlight_moved(state: &mut AppState, forward: bool) -> Task<Message> {
    super::misc::handle_palette(
        state,
        crate::message::PaletteMessage::HighlightMoved(forward),
    )
}

/// RFC-075 stage 3 §4: the same shape as [`palette_highlight_moved`], for
/// Change work area's "Find work area" field and its candidates.
pub(super) fn context_switch_highlight_moved(state: &mut AppState, forward: bool) -> Task<Message> {
    super::context::handle_context(state, ContextMessage::HighlightMoved(forward))
}

/// RFC-075 stage 3 §4: the workspace menu is "a list on its own" — its
/// rows are real snora controls and Tab stops, so ↓/↑ move real focus
/// between them (`knotra_ui::widget::keyboard::focus_among`, the same
/// wrapping/skip-disabled primitive the dashboard's own card navigation
/// uses), rather than a second, non-focus highlight.
pub(super) fn switcher_menu_focus_moved(state: &AppState, forward: bool) -> Task<Message> {
    let ids = shell::switcher_menu_ids(state);
    if ids.is_empty() {
        return Task::none();
    }
    knotra_ui::widget::keyboard::focus_among(ids, forward)
}

/// R4, RFC-075 D6: switches to the dashboard and moves real focus onto the
/// search field. No knotra-focus value to set any more — the search field
/// is a real, ordinary `text_input`, so `operation::focus` alone (via
/// `focus_input`) is enough; nothing reconciles against it because nothing
/// else on the page holds a value that could disagree with it.
pub(super) fn focus_search(state: &mut AppState) -> Task<Message> {
    super::shared::go_to_screen(state, Screen::Dashboard);
    knotra_ui::widget::focus_input(&ids::toolbar::search())
}

/// RFC-066 D1/R1: one exhaustive match over [`layer::top_layer`], sending
/// that window's own Close message in its current phase — RFC-067's
/// per-window Close principle, now keyed by `Layer` instead of a
/// hand-ordered chain of `if`/`else` over individual state fields (which
/// could, and did, drift from `view.rs`'s real stacking order). Each
/// handler still no-ops while its own operation is running; the
/// selection-clearing fallback stays for `None`. This also absorbs the
/// pre-RFC-066 workspace-switcher special case in `app.rs` — `WorkspaceMenu`
/// is a layer like any other now, so `app.rs` no longer checks it before
/// calling this function.
pub(super) fn close_topmost_layer(state: &mut AppState) -> Task<Message> {
    use crate::message::{PaletteMessage, WorkspaceMessage};

    match layer::top_layer(state) {
        None => {
            // RFC-074 Stage 1 D4: the selection bar — the only place this
            // choice is shown — is drawn only on the dashboard now. Escape
            // on History or Settings must not discard a selection the
            // user cannot even see, since there is nothing else open for
            // it to close instead.
            if state.selection_mode && matches!(state.screen, Screen::Dashboard) {
                state.clear_selection_mode();
            }
            Task::none()
        }
        Some(Layer::ShortcutsSheet) => {
            state.keyboard.cheat_sheet_open = false;
            Task::none()
        }
        Some(Layer::Palette) => super::misc::handle_palette(state, PaletteMessage::Closed),
        Some(Layer::AddProject) => {
            super::workspace::handle_workspace(state, WorkspaceMessage::AddProjectCancelled)
        }
        Some(Layer::WorkspaceCreate) => {
            super::workspace::handle_workspace(state, WorkspaceMessage::CreateWorkspaceCancelled)
        }
        Some(Layer::WorkspaceRename) => {
            super::workspace::handle_workspace(state, WorkspaceMessage::RenameWorkspaceCancelled)
        }
        Some(Layer::WorkspaceDelete) => {
            super::workspace::handle_workspace(state, WorkspaceMessage::DeleteWorkspaceCancelled)
        }
        Some(Layer::GetLatest) => super::sync::handle_sync(state, SyncMessage::ModalClosed),
        Some(Layer::SaveReleasePoint) => {
            super::freezer::handle_freezer(state, FreezerMessage::BulkModalClosed)
        }
        Some(Layer::ChangeWorkArea) => {
            super::context::handle_context(state, ContextMessage::BulkModalClosed)
        }
        Some(Layer::GenerateNotes) => {
            super::changelog::handle_changelog(state, ChangelogMessage::ModalClosed)
        }
        Some(Layer::Resolve(id)) => match conflict_close_message(state, &id) {
            Some(msg) => super::conflict_ops::handle_conflict_ops(state, msg),
            None => Task::none(),
        },
        // `WorkspaceToggled` toggles, not closes-only — safe here because
        // `top_layer` only returns `WorkspaceMenu` when `switcher_open` is
        // already `true` (`state/layer.rs`), so this always closes it.
        Some(Layer::WorkspaceMenu) => {
            super::workspace::handle_workspace(state, WorkspaceMessage::SwitcherToggled)
        }
        Some(Layer::RemoveProject) => {
            super::workspace::handle_workspace(state, WorkspaceMessage::RemoveProjectCancelled)
        }
    }
}

pub(super) fn smart_pull_is_running(state: &AppState) -> bool {
    matches!(state.active_modal, crate::state::ActiveModal::Pull)
        && matches!(state.sync.phase, SyncPhase::PullRunning { .. })
}

pub(super) fn freezer_is_running(state: &AppState) -> bool {
    matches!(state.freezer.phase, FreezerPhase::Executing)
        || state
            .pending_tag_push
            .as_ref()
            .is_some_and(|push| push.is_pushing)
}

#[cfg(test)]
mod tests;
