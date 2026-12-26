//! Top-level Elm-architecture implementation for knotra.

mod activity;
mod background;
mod changelog;
mod conflict_ops;
mod context;
mod detail_panel;
mod focus_ops;
mod freezer;
mod misc;
mod shared;
mod startup_banner;
mod sync;
mod workspace;

// `resolve_project_file_path` moved to `conflict_ops` (its only in-crate,
// non-test caller); re-exported here, gated the same as its only consumer
// (`tests.rs`, `#[cfg(test)]` in main.rs), so `crate::app::resolve_project_file_path`
// keeps resolving for the three call sites there (RFC-040 R3) without an
// unused-import warning in a normal build, where nothing else uses this path.
#[cfg(test)]
pub(crate) use conflict_ops::resolve_project_file_path;

// RFC-077 handoff §4: `keyboard_acceptance.rs`'s own
// dialog-enumeration test calls the exact function `app::update` dispatches
// to (above), rather than re-deriving the same `Layer` match a second time
// — the same reasoning the re-export above already follows.
#[cfg(test)]
pub(crate) use focus_ops::entry_id;

use iced::{Element, Subscription, Task, clipboard, keyboard, time};
use std::time::Duration;

use knotra_vcs::model::workspace::Workspace;

use crate::{
    config::{AppPaths, load_config},
    fs_watcher::fs_watch_subscription,
    message::{
        BackgroundMessage, ContextMessage, FreezerMessage, KeyboardMessage, Message,
        SettingsMessage, ShortcutMessage, WorkspaceMessage,
    },
    persistence::{load_recent_logs, load_workspaces},
    state::{AppState, LoadPhase},
    view::app_view,
    view::dashboard::WidthMode,
};

// ---------------------------------------------------------------------------
// Init
// ---------------------------------------------------------------------------

pub fn init() -> (AppState, Task<Message>) {
    let (paths, paths_warning) = AppPaths::resolve();
    let (config, config_read) = load_config(&paths);
    let mut state = AppState::new_with_paths(config.clone(), paths.clone());
    // RFC-079 D1/D3: `config_read` and `paths_warning` each have their own
    // home on `AppState` now, read directly by `view::startup_banner`
    // rather than joined into one `status_bar` string (P2's own defect:
    // unlocalized, un-dismissable, drawn over the list at 150%).
    state.config_read = config_read;
    state.paths_unresolved_warning = paths_warning;

    let (workspaces, ws_errors) = load_workspaces(&paths);
    // RFC-079 D4: routed into the startup banner too, alongside this log
    // line rather than instead of it, since a log line survives after the
    // banner is dismissed or the app closes.
    for e in &ws_errors {
        tracing::warn!("workspace load error: {e}");
    }
    state.workspace_unreadable = ws_errors;

    // RFC-087 stage 3: before anything is drawn, so a system that is actually dark is never shown
    // a light frame first — the subscription installed below answers the same question again,
    // asynchronously, and would otherwise be the only source of truth until its first item lands.
    apply_startup_system_appearance(&mut state, startup_system_appearance);

    let mut ws_list = workspaces;
    if ws_list.is_empty() {
        // RFC-079 D4: still made, and still the active workspace below, even when
        // every file was unreadable (`state.workspace_unreadable` then
        // names every one of them) -- so the app is usable, not just
        // informative about why its one workspace starts empty.
        ws_list.push(Workspace::new("My Workspace"));
    }
    state.all_workspaces = ws_list;
    state.active_workspace_idx = 0;
    state.workspace = state.all_workspaces.first().cloned();
    state.load_phase = LoadPhase::Refreshing;
    state.is_refreshing = true;
    let loaded_logs = load_recent_logs(&paths, config.max_log_entries);
    state.operation_logs = loaded_logs.logs;
    state.history_unreadable_count = loaded_logs.unreadable;
    state.history_directory_unreadable = loaded_logs.directory_unreadable;

    let task = Task::batch([
        shared::refresh_workspace_task(&state),
        shared::scan_topology_task(&mut state),
    ]);
    (state, task)
}

/// RFC-087 stage 3: `read`'s one-shot answer, if `state.config.theme` is
/// [`knotra_ui::ThemeChoice::System`], replaces `state.system_appearance`'s own starting default
/// (`SystemAppearance::default()`, set by `AppState::new_with_paths`) and rebuilds `state.theme`
/// from it, through the same `KnotraTheme::from_choice` call `Message::SystemAppearanceChanged`'s
/// own handler already makes once the subscription's first item lands. With any other theme
/// choice, `read` is never called — the answer would never be used. `read` taken as a parameter
/// (rather than calling `startup_system_appearance` directly) so a test can supply one that
/// answers at once, answers `None`, or panics if called at all, with no real `mundy` call in any
/// of them.
fn apply_startup_system_appearance(
    state: &mut AppState,
    read: impl FnOnce() -> Option<snora::system::SystemAppearance>,
) {
    if state.config.theme != knotra_ui::ThemeChoice::System {
        return;
    }
    let Some(appearance) = read() else {
        return;
    };
    state.system_appearance = appearance;
    state.theme = knotra_ui::KnotraTheme::from_choice(state.config.theme, appearance);
}

/// The real `read` `apply_startup_system_appearance` is given in production: one blocking call to
/// the system, bounded to 100 ms. `mundy`'s own doc comment: on Linux the bound holds; on macOS
/// and Windows `mundy` ignores it and answers directly, so this never waits the full 100 ms there.
/// `None` on a timeout or when the system cannot answer — the default `state` already carries
/// stands, and the subscription's own later answer (if one ever comes) still applies normally
/// through `Message::SystemAppearanceChanged`. Must run on the main thread (`mundy`'s own
/// requirement, and why this is called from `init`, not spawned elsewhere).
fn startup_system_appearance() -> Option<snora::system::SystemAppearance> {
    let preferences = mundy::Preferences::once_blocking(
        mundy::Interest::ColorScheme | mundy::Interest::Contrast,
        Duration::from_millis(100),
    )?;
    Some(system_appearance_from_mundy(preferences))
}

/// `mundy::Preferences` as the `SystemAppearance` `snora::system::appearance_changes()` would
/// itself report for the same values — kept in step, case by case, with snora's own (private)
/// `scheme_from`/`contrast_from` in `snora-0.72.0/src/system.rs`: light/dark map to themselves,
/// anything else (including a preference `mundy` may add later) is "no preference", never a guess;
/// `Contrast::More` is the one request snora reports, everything else (including `mundy`'s
/// web-only `Less` and its unused `Custom`) is "no preference" too.
fn system_appearance_from_mundy(
    preferences: mundy::Preferences,
) -> snora::system::SystemAppearance {
    let mut appearance = snora::system::SystemAppearance::default();
    if let Some(scheme) = match preferences.color_scheme {
        mundy::ColorScheme::Light => Some(snora::design::Scheme::Light),
        mundy::ColorScheme::Dark => Some(snora::design::Scheme::Dark),
        _ => None,
    } {
        appearance = appearance.with_scheme(scheme);
    }
    let contrast = match preferences.contrast {
        mundy::Contrast::More => snora::system::SystemContrast::More,
        _ => snora::system::SystemContrast::NoPreference,
    };
    appearance.with_contrast(contrast)
}

// ---------------------------------------------------------------------------
// Subscription
// ---------------------------------------------------------------------------

pub fn subscription(state: &AppState) -> Subscription<Message> {
    let tick_sub = if state.config.refresh_interval_secs > 0 {
        time::every(Duration::from_secs(u64::from(
            state.config.refresh_interval_secs,
        )))
        .map(|_| Message::Tick)
    } else {
        Subscription::none()
    };

    // RFC-066 Amendment A2: `filter_map`, not `map` — a key event that is
    // not a shortcut (a release, a modifiers change, any other letter)
    // produces no message at all now, where it used to fall through to
    // `Message::Tick` and start a full workspace status read. See
    // `shortcut_for`'s own doc comment for the defect this replaces.
    let keyboard_sub =
        keyboard::listen().filter_map(|event| shortcut_for_event(event).map(Message::Shortcut));

    let fs_sub = fs_watch_subscription(state);

    // RFC-035 R8: iced's own documented resize subscription
    // shape (`iced-0.14.0/src/lib.rs:358`) — feeds `state.width_mode`,
    // reversed from the original `responsive`-based mechanism (see
    // `width_mode.rs`'s module doc for why).
    let resize_sub = iced::window::resize_events().map(|(_id, size)| Message::WindowResized(size));

    // RFC-087 D3: the only reader of the system's appearance — always on,
    // regardless of `state.config.theme` (so choosing Same as system is
    // right at once, with no wait for a fresh answer) — never also `iced`'s
    // own system-theme reading, per snora's own "read the system once"
    // rule.
    let system_appearance_sub =
        snora::system::appearance_changes().map(Message::SystemAppearanceChanged);

    Subscription::batch([
        tick_sub,
        keyboard_sub,
        fs_sub,
        resize_sub,
        system_appearance_sub,
    ])
}

/// The `Event`-level half of the keyboard subscription's mapping: only a
/// key *press* can be a shortcut (RFC-066 Amendment A2) — a release or a
/// modifiers-change event reaches this subscription too, and must produce
/// no message, not `Message::Tick`'s old fallback. Split from
/// [`shortcut_for`] so the latter's pure `Key`/`Modifiers` -> `ShortcutMessage`
/// mapping is independently testable without constructing a full
/// `keyboard::Event`, and keeps the shape Stage 3's own `shortcut_for`
/// (RFC D7) reuses directly.
fn shortcut_for_event(event: keyboard::Event) -> Option<ShortcutMessage> {
    match event {
        keyboard::Event::KeyPressed { key, modifiers, .. } => shortcut_for(&key, modifiers),
        keyboard::Event::KeyReleased { .. } | keyboard::Event::ModifiersChanged(_) => None,
    }
}

/// The keyboard shortcuts this app recognizes, as a pure function of the key
/// and its modifiers — `None` for anything that is not one (RFC-066
/// Amendment A2's fix: an un-mapped key used to fall through to
/// `Message::Tick` in the subscription closure this was extracted from,
/// starting a full workspace status read on every unrelated keystroke,
/// including every key *release*).
fn shortcut_for(key: &keyboard::Key, modifiers: keyboard::Modifiers) -> Option<ShortcutMessage> {
    use keyboard::key::Named;
    let ctrl = modifiers.control() || modifiers.command();
    match key {
        keyboard::Key::Named(Named::Escape) => Some(ShortcutMessage::Close),
        // RFC-036 R1: Tab/Shift-Tab traversal.
        keyboard::Key::Named(Named::Tab) if modifiers.shift() => {
            Some(ShortcutMessage::FocusPrevious)
        }
        keyboard::Key::Named(Named::Tab) => Some(ShortcutMessage::FocusNext),
        // RFC-075 §2/§3: Enter/Space are no longer mapped here at all.
        // Every real control (`snora::design::Control`) presses itself on
        // Enter/Space while it holds focus, through the ordinary event
        // path, before `keyboard::listen()` could ever produce a message
        // for this function to map — this case is reached only when
        // nothing holds real focus, where there is nothing to press
        // either. RFC-036 R3/R3a's old `ActivateFocused` retires with it
        // (its replacement is one step below).
        // RFC-035 R22/RFC-066 D5: arrow-key navigation. Confirmed against
        // `iced_widget::text_input`'s own key handling (0.14.2) that
        // it has no `ArrowUp`/`ArrowDown` branch at all — these are
        // gated in `handle_shortcut` anyway, for the user's typing
        // context rather than a widget-level conflict (see
        // `ShortcutMessage::ArrowDown`'s own doc comment). Separate
        // messages from `CardFocusNext`/`Previous` (`j`/`k`) since D5
        // gives arrows a different meaning inside an open window.
        keyboard::Key::Named(Named::ArrowDown) => Some(ShortcutMessage::ArrowDown),
        keyboard::Key::Named(Named::ArrowUp) => Some(ShortcutMessage::ArrowUp),
        keyboard::Key::Character(c) => match c.as_str() {
            "r" | "R" if ctrl => Some(ShortcutMessage::Refresh),
            "k" | "K" if ctrl => Some(ShortcutMessage::OpenContextOps),
            "t" | "T" if ctrl => Some(ShortcutMessage::OpenFreezer),
            "/" if ctrl => Some(ShortcutMessage::FocusSearch),
            // RFC-036 R4: bare `/` (no modifier) — gated in
            // `handle_shortcut`, not here, since only `AppState`
            // knows whether a text input currently holds focus.
            "/" => Some(ShortcutMessage::FocusSearchBare),
            // RFC-035 R22: bare `j`/`k` (vim-style down/up), gated
            // in `handle_shortcut` the same way. `k`/`K` with `Ctrl`
            // is `OpenContextOps` above and must stay first in this
            // match so the guarded arm claims it before this one.
            "j" | "J" => Some(ShortcutMessage::CardFocusNext),
            "k" | "K" => Some(ShortcutMessage::CardFocusPrevious),
            // RFC-071 D11: zoom. `+`/`=` are the two spellings a `Ctrl+=`
            // keypress can arrive as, depending on whether a modifier
            // (Shift) already turned it into `+` before this handler sees
            // it — both step zoom up, matching the handoff's own "Ctrl+Plus
            // (and Ctrl+=)".
            "+" if ctrl => Some(ShortcutMessage::ZoomIn),
            "=" if ctrl => Some(ShortcutMessage::ZoomIn),
            "-" if ctrl => Some(ShortcutMessage::ZoomOut),
            "0" if ctrl => Some(ShortcutMessage::ZoomReset),
            _ => None,
        },
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Update
// ---------------------------------------------------------------------------

pub fn update(state: &mut AppState, message: Message) -> Task<Message> {
    // RFC-075 stage 3 §3: one focus step, run after every message.
    // `before` is the layer on top when this call started; `is_shortcut`
    // is whether `message` itself came from a real keyboard event (never
    // from a mouse click — RFC-130's own `ShortcutMessage` is produced
    // only by `shortcut_for_event`, from `keyboard::Event`), captured here
    // because `message` is moved into `update_inner` next.
    // `settle_layer_focus` compares `before` against the layer on top once
    // `message` has been fully handled and moves focus accordingly — the
    // one place entry, re-entry on a phase change, and (so far as it can
    // from here) return on close happen, replacing the focus calls each
    // open/close site used to make individually.
    let before_layer = crate::state::layer::top_layer(state);
    let before_entry = before_layer
        .as_ref()
        .and_then(|layer| focus_ops::entry_id(state, layer));
    let before_panel = state.detail_panel.open_project_id.clone();
    // RFC-033 Amendment A2 D4: snapshotted the same way as `before_layer`
    // above, for `settle_selection_mode_focus`.
    let before_selection_mode = state.selection_mode;
    // RFC-075 handoff "Get latest opens with focus" §1: a command a
    // keyboard activation dispatched as a separate message (so far only
    // `Message::Palette`'s own `EntrySubmitted` handler) counts the same as
    // a direct shortcut for whatever window it goes on to open — unwrapped
    // here, before `update_inner` (and every handler downstream of it) ever
    // sees it, so nothing else needs to know this wrapper exists.
    let (is_shortcut, message) = match message {
        Message::KeyboardDispatch(inner) => (true, *inner),
        other => (matches!(other, Message::Shortcut(_)), other),
    };
    let task = update_inner(state, message);
    Task::batch([
        task,
        focus_ops::settle_layer_focus(state, before_layer, before_entry, is_shortcut),
        focus_ops::settle_detail_panel_focus(state, before_panel),
        focus_ops::settle_selection_mode_focus(state, before_selection_mode),
    ])
}

fn update_inner(state: &mut AppState, message: Message) -> Task<Message> {
    match message {
        Message::Navigate(screen) => {
            // RFC-073 D11: Settings' "Advanced" disclosure is closed on
            // every visit — not saved, and not left open from a previous
            // visit within the same run either.
            if screen == crate::state::Screen::Settings {
                state.settings_advanced_open = false;
            }
            // RFC-075 stage 2 §3: leaving the dashboard closes an open
            // Arrange select too — same reason as closing the panel
            // itself (`DashboardMessage::ArrangeToggled`'s own handler),
            // just reached a different way.
            if screen != crate::state::Screen::Dashboard {
                state.arrange_select_open = None;
            }
            // RFC-075 stage 4 §2: leaving Settings closes whichever of its
            // own selects was open, the same shape. RFC-087 stage 2 §1:
            // the welcome screen's own Theme list now reuses this exact
            // same flag (Settings and the welcome screen are never drawn
            // together, so one flag safely serves both) —
            // `settings_select_open` can only be `Some` while
            // `state.screen` is already whichever of the two screens
            // opened it, so "leaving the screen closes the list"
            // generalizes to a real screen change (`screen !=
            // state.screen`), not a fixed "unless Settings" check. This
            // also fixes a real bug a fixed two-screen
            // exemption would not: it still closes the list on a genuine
            // Settings-to-Dashboard or Dashboard-to-Settings switch (each
            // truly leaves the screen that opened it), while a same-screen
            // re-`Navigate` — e.g. pressing the shell's still-visible,
            // already-active "Dashboard" nav tab (`shell.rs`'s own
            // `on_press`, unconditional on every press) while the welcome
            // screen's own list is open — no longer silently closes it,
            // matching `arrange_select_open`'s own already-protected
            // equivalent just above.
            if screen != state.screen {
                state.settings_select_open = None;
            }
            state.screen = screen;
            Task::none()
        }
        Message::Tick => handle_tick(state),
        Message::Shortcut(msg) => handle_shortcut(state, msg),
        Message::Workspace(msg) => workspace::handle_workspace(state, msg),
        Message::Project(msg) => misc::handle_project(state, msg),
        Message::Sync(msg) => sync::handle_sync(state, msg),
        Message::Freezer(msg) => freezer::handle_freezer(state, msg),
        Message::History(msg) => misc::handle_history(state, msg),
        Message::Settings(msg) => misc::handle_settings(state, msg),
        Message::Background(msg) => background::handle_background(state, msg),
        Message::Filter(msg) => {
            state.apply_filter(msg);
            Task::none()
        }
        Message::ConflictOps(msg) => conflict_ops::handle_conflict_ops(state, msg),
        Message::Changelog(msg) => changelog::handle_changelog(state, msg),
        Message::TagPush(msg) => misc::handle_tag_push(state, msg),
        Message::FsWatchTick => handle_fs_watch_tick(state),

        // ---------------------------------------------------------------
        // RFC-0009 — Selection
        // ---------------------------------------------------------------
        Message::Selection(sel) => misc::handle_selection(state, sel),

        // ---------------------------------------------------------------
        // RFC-0011 — Activity strip
        // ---------------------------------------------------------------
        Message::Activity(act) => activity::handle_activity(state, act),

        // ---------------------------------------------------------------
        // RFC-0012 — Command palette
        // ---------------------------------------------------------------
        Message::Palette(pal) => misc::handle_palette(state, pal),

        // ---------------------------------------------------------------
        // RFC-032 — Dashboard display controls
        // ---------------------------------------------------------------
        Message::Dashboard(msg) => misc::handle_dashboard(state, msg),

        // ---------------------------------------------------------------
        // RFC-0016 — Keyboard events
        // ---------------------------------------------------------------
        Message::KeyEvent(ke) => handle_key_event(state, ke),

        // ---------------------------------------------------------------
        // RFC-0014 — Detail panel
        // ---------------------------------------------------------------
        Message::DetailPanel(dp) => detail_panel::handle_detail_panel(state, dp),

        Message::CopyToClipboard(text) => clipboard::write(text),
        Message::CopyCommand(text) => {
            state.status_bar = Some(state.t("plain.resolve.copied").to_owned());
            clipboard::write(text)
        }
        Message::ToggleOpDetails => {
            state.show_op_details = !state.show_op_details;
            Task::none()
        }
        Message::Context(msg) => context::handle_context(state, msg),
        Message::Launch(msg) => misc::handle_launch(state, msg),
        Message::WindowResized(size) => {
            state.width_mode = WidthMode::from_width(size.width);
            state.window_width = size.width;
            state.window_height = size.height;
            Task::none()
        }
        // RFC-075 stage 3 Amendment A2 §2: a late `Mouse`
        // answer must never override a `Keyboard` mode the reader's own
        // Tab/arrow already set in the gap before this resolved — once
        // `Keyboard`, a window stays `Keyboard` for the rest of its life
        // (its own documented rule), so this never writes over it, whether
        // the late answer agrees or not.
        //
        // RFC-075 handoff "Get latest opens with focus" Amendment A1 §1:
        // on the one transition that matters — not yet `Keyboard`, becomes
        // `Keyboard` — this is also the one place that focuses the top
        // window's entry, read fresh right now rather than relying on
        // whatever `settle_layer_focus` saw back when the window first
        // opened (which may have had no entry yet, e.g. a plan still being
        // built). If the mode was already `Keyboard`, the guard above has
        // already left it untouched and nothing is re-focused either — the
        // reader has pressed Tab or an arrow since, and focus stays there.
        Message::WindowFocusModeResolved(mode) => {
            let was_keyboard =
                state.window_focus_mode == Some(crate::state::layer::WindowFocusMode::Keyboard);
            if !was_keyboard {
                state.window_focus_mode = Some(mode);
            }
            if !was_keyboard && mode == crate::state::layer::WindowFocusMode::Keyboard {
                focus_ops::focus_top_layer_entry_now(state)
            } else {
                Task::none()
            }
        }
        // RFC-087 D3: stores the new answer, then rebuilds `theme` through
        // the same `config_applied`/`from_choice` path everything else
        // uses — but only when `config.theme` is actually `System`; any
        // other choice means this changes nothing on screen. Nothing else:
        // no save (`system_appearance` is never persisted — it is not a
        // setting), no status read, no focus change.
        Message::SystemAppearanceChanged(appearance) => {
            state.system_appearance = appearance;
            if state.config.theme == knotra_ui::ThemeChoice::System {
                state.theme = knotra_ui::KnotraTheme::from_choice(state.config.theme, appearance);
            }
            Task::none()
        }
        Message::StartupBanner(msg) => startup_banner::handle_startup_banner(state, msg),
        // Always unwrapped by `update` above before `update_inner` is ever
        // called — kept here only so this match stays exhaustive over every
        // `Message` variant, the same way it always has.
        Message::KeyboardDispatch(inner) => update_inner(state, *inner),
    }
}

pub fn view(state: &AppState) -> Element<'_, Message> {
    app_view(state)
}

// ---------------------------------------------------------------------------
// Tick
// ---------------------------------------------------------------------------

fn handle_tick(state: &mut AppState) -> Task<Message> {
    if !state.is_refreshing {
        state.is_refreshing = true;
        state.load_phase = LoadPhase::Refreshing;
        shared::refresh_workspace_task(state)
    } else {
        Task::none()
    }
}

// ---------------------------------------------------------------------------
// Shortcut
// ---------------------------------------------------------------------------

/// RFC-075 Amendment A2 F3: which `focus_by_id` scope Tab's own `traverse_wrapping`
/// should ask — the open window's, or the page's, by the one thing
/// `knotra-ui` itself cannot know: whether a window is open right now.
fn window_or_page_scope(state: &AppState) -> knotra_ui::widget::keyed::Scope {
    if crate::state::layer::top_layer(state).is_some() {
        knotra_ui::widget::keyed::Scope::Window
    } else {
        knotra_ui::widget::keyed::Scope::Page
    }
}

fn handle_shortcut(state: &mut AppState, msg: ShortcutMessage) -> Task<Message> {
    // RFC-075 stage 3 Amendment A1 §2, widened by Amendment A2 §2: a
    // window opened by a click starts in `Mouse` mode (nothing
    // focused, no ring); the reader's first Tab, Shift+Tab, ↓ or ↑ *inside
    // it* switches it to `Keyboard` mode for the rest of its life, so the
    // next phase change focuses its entry. Gated on a window actually being
    // open — these same four keys do something else entirely on the bare
    // dashboard (card navigation), which has no window-focus mode to flip.
    //
    // **Also fires from `None`, not only `Mouse`:** a window opened by a
    // real key press (not a bare shortcut) resolves its mode asynchronously
    // (`settle_layer_focus`'s own `tab_anchor` round trip) — in the gap
    // before that answer arrives, `window_focus_mode` reads `None`. A Tab
    // pressed in that gap must still count as "the keyboard is in use", or
    // a `Mouse` answer that only happens to land after it would stick
    // (`Message::WindowFocusModeResolved`'s own "never overrides `Keyboard`"
    // rule only protects an *already-settled* `Keyboard`, not this
    // in-between `None`).
    if matches!(
        msg,
        ShortcutMessage::FocusNext
            | ShortcutMessage::FocusPrevious
            | ShortcutMessage::ArrowDown
            | ShortcutMessage::ArrowUp
    ) && crate::state::layer::top_layer(state).is_some()
        && state.window_focus_mode != Some(crate::state::layer::WindowFocusMode::Keyboard)
    {
        state.window_focus_mode = Some(crate::state::layer::WindowFocusMode::Keyboard);
    }

    // While any window is open, these shortcuts act on
    // the screen behind it — `Ctrl+T` and `Ctrl+K` can replace or hide a
    // *running* window (its result never shown), and the search/card-focus
    // keys move focus underneath what the user is looking at. Gated on the
    // same predicate that already means "a window is open" for Tab/Enter
    // (R5's confinement); Escape, Tab, Shift+Tab, Enter, Space, and
    // (RFC-066 D5) the arrows are deliberately not in this list — they are
    // how the open window itself is used.
    if crate::state::layer::top_layer(state).is_some()
        && matches!(
            msg,
            ShortcutMessage::Refresh
                | ShortcutMessage::OpenContextOps
                | ShortcutMessage::OpenFreezer
                | ShortcutMessage::FocusSearch
                | ShortcutMessage::FocusSearchBare
                | ShortcutMessage::CardFocusNext
                | ShortcutMessage::CardFocusPrevious
                // RFC-071 D11: zoom "work[s] only when no window is open" —
                // unlike Refresh/OpenContextOps/OpenFreezer (which act on
                // the screen behind an open window), zoom has no
                // such exemption, so it is gated the same as the plain
                // focus-movement shortcuts above it in this list.
                | ShortcutMessage::ZoomIn
                | ShortcutMessage::ZoomOut
                | ShortcutMessage::ZoomReset
        )
    {
        return Task::none();
    }
    match msg {
        // RFC-066 D7: the same message the "Check now" button sends
        // (`workspace.rs`'s own `RefreshRequested` arm), not `handle_tick`
        // — the two were not quite identical (the button also sets
        // `status_bar`), so Ctrl+R used to skip that status line.
        ShortcutMessage::Refresh => {
            workspace::handle_workspace(state, WorkspaceMessage::RefreshRequested)
        }
        ShortcutMessage::OpenContextOps => {
            context::handle_context(state, ContextMessage::OpenRequested(None))
        }
        ShortcutMessage::OpenFreezer => {
            freezer::handle_freezer(state, FreezerMessage::OpenRequested)
        }
        ShortcutMessage::FocusSearch => focus_ops::focus_search(state),
        // R4, RFC-075 §2: a bare `/` must not shadow a literal `/` typed
        // into an already-focused field — `Ctrl+/` stays unconditional
        // (unchanged from before RFC-036) because a modified `/` was never
        // a literal-typing conflict in the first place. **No text-input
        // check here any more**: the search field is a real `text_input`
        // now (the only one on the page), and a focused `text_input`
        // captures a printable character itself, before this
        // subscription-level message could even be produced — confirmed
        // directly in `iced_widget::text_input`'s own `update()`. This
        // message only ever reaches here when the search field does *not*
        // already have real focus.
        ShortcutMessage::FocusSearchBare => focus_ops::focus_search(state),
        // RFC-066 D1: the workspace switcher is `WorkspaceMenu`, a layer
        // like any other now — `close_topmost_layer`'s own exhaustive match
        // closes it, so this no longer needs a special case above that
        // function. Focus return on close is `update()`'s own
        // `settle_layer_focus` step now, not spliced in here (R7).
        ShortcutMessage::Close => focus_ops::close_topmost_layer(state),
        // RFC-075 D1/§2: Tab/Shift-Tab always go through `snora::keyboard::
        // traverse`, wrapping (Amendment A1) — regardless of whether a
        // window is open. Every control everywhere is a real Tab stop now
        // (stage 2's page, stage 3's windows), and `snora::Inert` already
        // confines the real traversal to whichever window is open (the
        // page beneath it reports no focus target at all), so there is no
        // separate window-order fallback left to branch to.
        //
        // **Amendment A2 F3**: `traverse_wrapping`'s own fallback (nothing
        // really focused) asks a `focus_by_id` wrapper's remembered focus —
        // this is the one place that knows, synchronously, which scope is
        // live right now (`top_layer`), so it is the one place that names
        // it, rather than `knotra-ui` guessing between whichever wrapper
        // happens to answer.
        ShortcutMessage::FocusNext => knotra_ui::widget::keyboard::traverse_wrapping(
            keyboard::Key::Named(keyboard::key::Named::Tab),
            keyboard::Modifiers::empty(),
            window_or_page_scope(state),
        )
        .unwrap_or_else(Task::none),
        ShortcutMessage::FocusPrevious => knotra_ui::widget::keyboard::traverse_wrapping(
            keyboard::Key::Named(keyboard::key::Named::Tab),
            keyboard::Modifiers::SHIFT,
            window_or_page_scope(state),
        )
        .unwrap_or_else(Task::none),
        // RFC-035 R22/RFC-066 D5: `advance_card_focus` itself now carries
        // every gate this used to check here first (the window-open and
        // text-input-focused cases included) — it has to, since knowing
        // which, if anything, is focused needs the real tree (see its own
        // doc comment), not a value this match could read synchronously.
        ShortcutMessage::CardFocusNext => focus_ops::advance_card_focus(state, true),
        ShortcutMessage::CardFocusPrevious => focus_ops::advance_card_focus(state, false),
        // RFC-075 stage 3 §4: inside a window, ↓/↑ move a list's own
        // highlight (the palette, "Find work area") or real focus between
        // real Tab stops (the workspace menu) — knotra's old window-order
        // routing (`ShortcutMessage::ArrowDown`/`ArrowUp` → `advance_focus`)
        // retires with it. Every other window: a no-op, by
        // simply not matching any arm below. Outside a window: today's
        // card navigation (D6), unchanged.
        ShortcutMessage::ArrowDown => match crate::state::layer::top_layer(state) {
            Some(crate::state::layer::Layer::Palette) => {
                focus_ops::palette_highlight_moved(state, true)
            }
            Some(crate::state::layer::Layer::ChangeWorkArea) => {
                focus_ops::context_switch_highlight_moved(state, true)
            }
            Some(crate::state::layer::Layer::WorkspaceMenu) => {
                focus_ops::switcher_menu_focus_moved(state, true)
            }
            Some(_) => Task::none(),
            None => focus_ops::advance_card_focus(state, true),
        },
        ShortcutMessage::ArrowUp => match crate::state::layer::top_layer(state) {
            Some(crate::state::layer::Layer::Palette) => {
                focus_ops::palette_highlight_moved(state, false)
            }
            Some(crate::state::layer::Layer::ChangeWorkArea) => {
                focus_ops::context_switch_highlight_moved(state, false)
            }
            Some(crate::state::layer::Layer::WorkspaceMenu) => {
                focus_ops::switcher_menu_focus_moved(state, false)
            }
            Some(_) => Task::none(),
            None => focus_ops::advance_card_focus(state, false),
        },
        // RFC-071 D11: computed here, then dispatched through the same
        // `SettingsMessage::ZoomChanged` the Settings select itself sends —
        // one saving path for both, not two copies of "clamp and persist".
        ShortcutMessage::ZoomIn => {
            let percent = crate::config::zoom_step_up(state.config.zoom_percent);
            misc::handle_settings(state, SettingsMessage::ZoomChanged(percent))
        }
        ShortcutMessage::ZoomOut => {
            let percent = crate::config::zoom_step_down(state.config.zoom_percent);
            misc::handle_settings(state, SettingsMessage::ZoomChanged(percent))
        }
        ShortcutMessage::ZoomReset => {
            misc::handle_settings(state, SettingsMessage::ZoomChanged(100))
        }
    }
}

// ---------------------------------------------------------------------------
// FS watch tick handler
// ---------------------------------------------------------------------------

fn handle_fs_watch_tick(state: &mut AppState) -> Task<Message> {
    // Skip if already refreshing or FS watching is disabled.
    if state.is_refreshing || !state.config.fs_watch_enabled {
        return Task::none();
    }

    // Build project list for the poller.
    let projects: Vec<(knotra_vcs::ProjectId, String)> = state
        .workspace
        .as_ref()
        .map(|ws| {
            ws.projects
                .iter()
                .map(|p| (p.id.clone(), p.path.clone()))
                .collect()
        })
        .unwrap_or_default();

    if projects.is_empty() {
        return Task::none();
    }

    // Prune stale snapshots.
    let ids: Vec<_> = projects.iter().map(|(id, _)| id.clone()).collect();
    state.fs_poller.prune(&ids);

    // Poll for changes.
    let changed = state.fs_poller.poll(&projects);
    if changed.is_empty() {
        return Task::none();
    }

    tracing::debug!(
        "FS change detected in {} project(s) — triggering status refresh",
        changed.len()
    );

    // If only a few projects changed, refresh them individually.
    // Otherwise fall back to a full workspace refresh.
    let _max = state.config.max_concurrent_reads;

    if changed.len() <= 3 {
        let changed_projects: Vec<_> = changed
            .iter()
            .filter_map(|e| shared::find_project(state, &e.project_id))
            .collect();

        let tasks: Vec<Task<Message>> = changed_projects
            .into_iter()
            .map(|project| {
                Task::perform(
                    async move { knotra_vcs::VcsAdapter::read_project_status(&project).await },
                    |s| {
                        Message::Background(BackgroundMessage::WorkspaceStatusRefreshed(
                            knotra_vcs::WorkspaceStatus {
                                projects: vec![s],
                                last_refresh: Some(jiff::Timestamp::now()),
                            },
                        ))
                    },
                )
            })
            .collect();

        Task::batch(tasks)
    } else {
        // Full refresh for large change sets.
        state.is_refreshing = true;
        state.load_phase = LoadPhase::Refreshing;
        shared::refresh_workspace_task(state)
    }
}

// ---------------------------------------------------------------------------
// RFC-0016 — Keyboard / leader-key handler
// ---------------------------------------------------------------------------

fn handle_key_event(state: &mut AppState, msg: KeyboardMessage) -> Task<Message> {
    match msg {
        KeyboardMessage::CheatSheetToggled => {
            state.keyboard.cheat_sheet_open = !state.keyboard.cheat_sheet_open;
        }
    }
    Task::none()
}

#[cfg(test)]
mod tests;
