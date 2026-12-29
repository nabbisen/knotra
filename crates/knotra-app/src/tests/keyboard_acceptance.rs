//! RFC-075 handoff stage 2 §5 — the page's own keyboard acceptance tests:
//! the real `Message`/`update`/`view` path, driven through `iced_runtime`'s
//! `UserInterface` directly, exactly the shape the handoff's own table asks
//! for ("the key's message through `update`, then every widget operation
//! in the returned task, run on `view(&state)` in the harness").
//!
//! **Not `knotra_ui::test_support::Harness`**: that type stores a
//! `UserInterface<'static, ...>` across calls, which is right for a test
//! whose root `Element` is genuinely `'static` (every other primitive test
//! in this workspace), but wrong here — `app_view(&state)` borrows from
//! `state`, and `state` is mutated between presses (`update` itself needs
//! `&mut AppState`), so a `'static` view of it can only be had by lying to
//! the borrow checker about the borrow's own length, found by
//! exactly that lie (two `unsafe fn extend` transmutes), which asked for a
//! design the borrow checker proves instead of one a comment argues for.
//!
//! [`Rig`] is that design: it keeps only what can genuinely outlive any one
//! view (the render cache, the renderer, the published messages) and takes
//! `state` — and therefore the view built from it — **by reference, for
//! the duration of one call only**. [`rebuild`] is the one place a view
//! ever exists; its own return type's lifetime is tied to `state`'s
//! borrow, never to `&mut Rig`, so the caller's very next line can take
//! `&mut state` again with nothing left to alias. No `unsafe` block
//! appears anywhere in this file — `git grep -n unsafe -- 'crates/*.rs'`
//! finds only `knotra-vcs/src/process.rs`'s own documented case, as
//! Amendment A1 §2 asked.

use crate::message::Message;
use crate::state::AppState;
use crate::view::app_view;
use iced::advanced::widget::operation::{self, Outcome};
use iced::advanced::widget::{Id, Operation};
use iced::keyboard::key::Named;
use iced::{Theme, mouse};
use iced_test::core::clipboard;
use iced_test::core::renderer::Headless;
use iced_test::core::{Font, Pixels, Rectangle, Size};
use iced_test::runtime::user_interface::{self, UserInterface};

/// What [`rebuild`] needs across calls, and nothing a view ever borrows:
/// the render cache iced's own `UserInterface::into_cache`/`build` pair
/// carries a tree's widget state through a rebuild, the renderer, every
/// message published so far, and the (fixed, headless) cursor and size
/// every call here uses.
pub(crate) struct Rig {
    cache: user_interface::Cache,
    renderer: iced::Renderer,
    messages: Vec<Message>,
    cursor: mouse::Cursor,
    size: Size,
}

impl Rig {
    pub(crate) fn new(size: Size) -> Self {
        use iced_test::renderer::graphics::text::font_system;
        font_system()
            .write()
            .expect("write to the font system")
            .load_font(std::borrow::Cow::Borrowed(
                knotra_ui::widget::icon::FONT_BYTES,
            ));

        // "tiny-skia", never wgpu's default — see
        // `knotra-ui/src/test_support.rs`'s own comment on the same call
        // for why.
        let renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            Font::with_name("Noto Sans"),
            Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("the default headless renderer starts");

        Self {
            cache: user_interface::Cache::default(),
            renderer,
            messages: Vec::new(),
            cursor: mouse::Cursor::Unavailable,
            size,
        }
    }

    fn messages(&self) -> &[Message] {
        &self.messages
    }
}

/// Builds `app_view(state)` on `rig`'s own carried-over cache. The
/// returned `UserInterface` borrows `state` (that is the whole reason a
/// generic lifetime is named at all) and **not** `rig` — `rig.size` is
/// read before the call, `rig.renderer`/`rig.cache` are taken by value —
/// so a caller holding this return value can still drive it with
/// `&mut rig.renderer`/`&mut rig.messages` in the same scope, and once it
/// is dropped (every call site below does this before its own function
/// returns), nothing stops the next `&mut state` a message handler needs.
fn rebuild<'s>(
    rig: &mut Rig,
    state: &'s AppState,
) -> UserInterface<'s, Message, Theme, iced::Renderer> {
    let root = app_view(state);
    let cache = std::mem::take(&mut rig.cache);
    UserInterface::build(root, rig.size, cache, &mut rig.renderer)
}

/// Delivers one `RedrawRequested`, the event every real frame sends
/// through `UserInterface::update` before drawing (`iced_winit`'s own
/// shell loop, `lib.rs` around its `let redraw_event = core::Event::
/// Window(window::Event::RedrawRequested(..))`) — and the *only* event
/// `knotra_ui::widget::keyed`'s own `FollowsId` widget acts on to
/// reconcile focus. Without sending this, nothing here would ever
/// exercise Amendment A1's own mechanism at all, Task-driven widget
/// operations (`ui.operate`) being a different, narrower channel that
/// never carries a `Window` event through a widget's `update()`.
fn redraw(rig: &mut Rig, ui: &mut UserInterface<'_, Message, Theme, iced::Renderer>) {
    let events = [iced::Event::Window(iced::window::Event::RedrawRequested(
        std::time::Instant::now(),
    ))];
    let _ = ui.update(
        &events,
        rig.cursor,
        &mut rig.renderer,
        &mut clipboard::Null,
        &mut rig.messages,
    );
}

struct FindFocused(Option<(Id, Rectangle)>);

impl Operation for FindFocused {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if state.is_focused() {
            self.0 = id.map(|id| (id.clone(), bounds));
        }
    }
}

/// The focused control's own `.id()` and rendered bounds, or `None` if
/// nothing is focused (or the focused control has no id of its own) —
/// rebuilds the current view against `state` to ask, same as every other
/// query here. RFC-033 "every Tab stop can be seen" handoff: the bounds
/// are what lets a caller walking Tab check each stop's own size and
/// placement without a second rebuild.
pub(crate) fn focused_id_and_bounds(rig: &mut Rig, state: &AppState) -> Option<(Id, Rectangle)> {
    let mut ui = rebuild(rig, state);
    redraw(rig, &mut ui);
    let mut found = FindFocused(None);
    ui.operate(&rig.renderer, &mut found);
    rig.cache = ui.into_cache();
    found.0
}

/// The focused control's own `.id()`, or `None`.
fn focused_id(rig: &mut Rig, state: &AppState) -> Option<Id> {
    focused_id_and_bounds(rig, state).map(|(id, _)| id)
}

/// Drives `msg` through the real `app::update` (mutating `state`
/// synchronously, exactly as the live app does), then runs every widget
/// operation the returned `Task` yields against a view rebuilt from the
/// state `update` left behind — the one path every test below uses to
/// move or query real focus. This is the one function in this file where
/// a message changes `state`; every other helper only ever reads it.
pub(crate) fn drive(rig: &mut Rig, state: &mut AppState, msg: Message) {
    use iced::futures::StreamExt;

    let task = crate::app::update(state, msg);
    let mut ui = rebuild(rig, state);
    if let Some(mut stream) = iced_test::runtime::task::into_stream(task) {
        loop {
            match iced::futures::executor::block_on(stream.next()) {
                Some(iced_test::runtime::Action::Widget(mut op)) => loop {
                    ui.operate(&rig.renderer, &mut operation::black_box(op.as_mut()));
                    match op.finish() {
                        Outcome::None | Outcome::Some(()) => break,
                        Outcome::Chain(next) => op = next,
                    }
                },
                Some(_) => continue,
                None => break,
            }
        }
    }
    redraw(rig, &mut ui);
    rig.cache = ui.into_cache();
}

/// Like [`drive`], but also feeds every `Message` a returned `Task` itself
/// publishes (`Action::Output` — `Task::done`, and `.then`'s own closure)
/// back through a further `drive_following_outputs` call of its own,
/// recursively, instead of silently discarding it the way `drive` does.
/// This is what the real app does between one `update()` call and the
/// next; `drive` cannot, since its loop only runs `Action::Widget`
/// operations and ignores everything else.
///
/// **Not folded into `drive` itself**: most of this file's own tests
/// drive a message chain one hop at a time *on purpose*, asserting state
/// in between each one — folding this in there would silently re-run every
/// later hop a second time the moment a test drove an earlier one. Reach
/// for this instead only when the real, unmodified chain of messages a
/// `Task` produces is itself what is under test (RFC-075 handoff "Get
/// latest opens with focus" §1 — a window's own open-mode resolution,
/// which async-round-trips through more than one message of its own) —
/// exactly where sending an intermediate message like
/// `WindowFocusModeResolved` by hand instead would hide the very ordering
/// bug this exists to catch.
fn drive_following_outputs(rig: &mut Rig, state: &mut AppState, msg: Message) {
    use iced::futures::StreamExt;

    let task = crate::app::update(state, msg);
    let mut ui = rebuild(rig, state);
    if let Some(mut stream) = iced_test::runtime::task::into_stream(task) {
        loop {
            match iced::futures::executor::block_on(stream.next()) {
                Some(iced_test::runtime::Action::Widget(mut op)) => loop {
                    ui.operate(&rig.renderer, &mut operation::black_box(op.as_mut()));
                    match op.finish() {
                        Outcome::None | Outcome::Some(()) => break,
                        Outcome::Chain(next) => op = next,
                    }
                },
                Some(iced_test::runtime::Action::Output(next)) => {
                    rig.cache = ui.into_cache();
                    drive_following_outputs(rig, state, next);
                    ui = rebuild(rig, state);
                }
                Some(_) => continue,
                None => break,
            }
        }
    }
    redraw(rig, &mut ui);
    rig.cache = ui.into_cache();
}

/// A single named key (Enter, Space, an arrow), delivered directly to the
/// real widget tree — the same event path a user's keyboard driver would
/// produce, for the controls (text fields, snora's own `Select`) that
/// capture a key themselves rather than going through `app::update`.
fn key(rig: &mut Rig, state: &AppState, named: Named) {
    let mut ui = rebuild(rig, state);
    let events = [iced_test::simulator::press_key(named, None)];
    let _ = ui.update(
        &events,
        rig.cursor,
        &mut rig.renderer,
        &mut clipboard::Null,
        &mut rig.messages,
    );
    redraw(rig, &mut ui);
    rig.cache = ui.into_cache();
}

/// `text`'s own characters, delivered directly to the real widget tree —
/// the same path `key` uses for a named key, and (RFC-073 A8 handoff
/// Amendment A4 §1) the fix for a test that claimed "real
/// keystrokes" while actually sending a `SearchChanged` message straight
/// into `app::update`: that tests message handling, never the text field's
/// own key handling (cursor position, which key produces which character).
fn type_text(rig: &mut Rig, state: &AppState, text: &str) {
    let mut ui = rebuild(rig, state);
    let events: Vec<_> = iced_test::simulator::typewrite(text).collect();
    let _ = ui.update(
        &events,
        rig.cursor,
        &mut rig.renderer,
        &mut clipboard::Null,
        &mut rig.messages,
    );
    redraw(rig, &mut ui);
    rig.cache = ui.into_cache();
}

struct FindText<'a> {
    want: &'a str,
    found: Option<Rectangle>,
}

impl Operation for FindText<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn text(&mut self, _id: Option<&Id>, bounds: Rectangle, text: &str) {
        if text == self.want {
            self.found = Some(bounds);
        }
    }
}

/// The rendered bounds of the first plain-text widget whose content is
/// exactly `label` — `UserInterface::operate`'s own two-part body (the
/// root tree, then whatever overlay is open right now, `iced_runtime`'s
/// `user_interface.rs`) reaches an open list's own items this way even
/// though they carry no id of their own: the dropdown is a genuine
/// overlay, visited by this top-level `operate` call the same as any
/// other, unlike [`keyed::FollowsId`]'s own *internal* survey (a
/// `Widget::operate` call on its own `content` alone, which never visits
/// a sibling overlay) — confirmed by reading `snora_widgets::form::Skin::
/// label` directly: every item is a plain `iced::widget::text`, whose own
/// `operate` reports itself through `Operation::text` (`iced_core::
/// widget::text::Text::operate`), the hook this reads.
fn find_text_bounds(rig: &mut Rig, state: &AppState, label: &str) -> Rectangle {
    let mut ui = rebuild(rig, state);
    redraw(rig, &mut ui);
    let mut found = FindText {
        want: label,
        found: None,
    };
    ui.operate(&rig.renderer, &mut found);
    rig.cache = ui.into_cache();
    found
        .found
        .unwrap_or_else(|| panic!("no rendered text matches {label:?}"))
}

/// A real mouse click on the open list's own item labelled `label` — press,
/// a redraw, then release, another redraw (RFC-075 handoff §3: "a click on
/// each item chooses it, with a redraw between press and release" — the
/// shape that told a live click apart from a headless one in §1's own
/// triage).
fn click_item(rig: &mut Rig, state: &AppState, label: &str) {
    let bounds = find_text_bounds(rig, state, label);
    click_at(rig, state, bounds.center());
}

/// Like [`click_item`], at an arbitrary point rather than a found item's
/// own centre — RFC-075 Amendment A2 §3: a click over the empty part of an
/// open list's own card, which is on no item at all.
pub(crate) fn click_at(rig: &mut Rig, state: &AppState, point: iced::Point) {
    rig.cursor = mouse::Cursor::Available(point);

    let mut ui = rebuild(rig, state);
    let press = [iced::Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))];
    let _ = ui.update(
        &press,
        rig.cursor,
        &mut rig.renderer,
        &mut clipboard::Null,
        &mut rig.messages,
    );
    redraw(rig, &mut ui);
    rig.cache = ui.into_cache();

    let mut ui = rebuild(rig, state);
    let release = [iced::Event::Mouse(mouse::Event::ButtonReleased(
        mouse::Button::Left,
    ))];
    let _ = ui.update(
        &release,
        rig.cursor,
        &mut rig.renderer,
        &mut clipboard::Null,
        &mut rig.messages,
    );
    redraw(rig, &mut ui);
    rig.cache = ui.into_cache();
}

struct CollectCustomBounds(Vec<Rectangle>);

impl Operation for CollectCustomBounds {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn custom(&mut self, id: Option<&Id>, bounds: Rectangle, _state: &mut dyn std::any::Any) {
        // Every real control (`snora-interaction::control.rs`'s generic
        // button wrapper, confirmed by reading it directly) also reports
        // its own bounds through this same hook, but always with
        // `Some(&self.id)` -- only `Dropdown::operate`'s own `None`-id
        // calls can be the card this is looking for.
        if id.is_none() {
            self.0.push(bounds);
        }
    }
}

/// The real, placed bounds of whichever open dropdown's own card currently
/// covers every one of `items_union`'s own corners — RFC-075 "an open list
/// can be used" Amendment A3 §2: `snora_interaction::menu_anchor::
/// Dropdown::operate` reports its own placed `layout.bounds()` through
/// `Operation::custom` (confirmed by reading it directly) — the real card
/// the fix's own `NoLeakOverlay` wraps, not a guess built from item text
/// bounds. Collected, not taken first: `knotra_ui::widget::keyed::
/// FollowsId` reports its own, unrelated bounds through the same hook
/// (`keyed.rs`'s own `operation.custom(None, layout.bounds(), ...)`) on
/// every dashboard-row-list screen, ahead of the overlay in traversal
/// order — the *smallest* reported rectangle that still contains every
/// item's own bounds is always the dropdown's own card; an outer
/// container like `keyed`'s own row-list area is always larger, so this
/// is never a coincidence of ordering.
pub(crate) fn find_open_card_bounds(
    rig: &mut Rig,
    state: &AppState,
    items_union: Rectangle,
) -> Rectangle {
    let mut ui = rebuild(rig, state);
    redraw(rig, &mut ui);
    let mut found = CollectCustomBounds(Vec::new());
    ui.operate(&rig.renderer, &mut found);
    rig.cache = ui.into_cache();

    found
        .0
        .iter()
        .filter(|b| {
            b.x <= items_union.x + 0.5
                && b.y <= items_union.y + 0.5
                && b.x + b.width >= items_union.x + items_union.width - 0.5
                && b.y + b.height >= items_union.y + items_union.height - 0.5
        })
        .min_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
        .copied()
        .unwrap_or_else(|| {
            panic!(
                "no custom-operation rectangle contains every item's own bounds \
                 ({items_union:?}) -- candidates: {:?}",
                found.0
            )
        })
}

/// Every `scrollable`'s own current translation, anywhere in the tree —
/// RFC-075 Amendment A3 §2's own instrument for "did the page move".
/// `Operation::operate`'s own layout is never adjusted for an ancestor
/// scrollable's translation (confirmed by reading `iced_widget::
/// scrollable::operate` directly: it hands children the same untranslated
/// `content_layout`), so a widget's own reported *position* — [`find_text_
/// bounds`] included — cannot change when a page scrolls, by design, and
/// can never be used to detect one. `Operation::scrollable`'s own
/// `translation` parameter is the one value a scroll genuinely changes.
pub(crate) fn scroll_translations(rig: &mut Rig, state: &AppState) -> Vec<iced::Vector> {
    struct CollectTranslations(Vec<iced::Vector>);
    impl Operation for CollectTranslations {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn scrollable(
            &mut self,
            _id: Option<&Id>,
            _bounds: Rectangle,
            _content_bounds: Rectangle,
            translation: iced::Vector,
            _state: &mut dyn operation::Scrollable,
        ) {
            self.0.push(translation);
        }
    }

    let mut ui = rebuild(rig, state);
    redraw(rig, &mut ui);
    let mut found = CollectTranslations(Vec::new());
    ui.operate(&rig.renderer, &mut found);
    rig.cache = ui.into_cache();
    found.0
}

/// A real mouse wheel scroll at `point`, with a redraw after — RFC-075
/// Amendment A2 §3's own "the wheel over the empty part does not scroll
/// the page" check, [`click_at`]'s own shape for a `WheelScrolled` event
/// instead of a press/release pair.
pub(crate) fn scroll_at(rig: &mut Rig, state: &AppState, point: iced::Point) {
    rig.cursor = mouse::Cursor::Available(point);

    let mut ui = rebuild(rig, state);
    // `iced_widget::scrollable`'s own update negates this and multiplies by
    // 60 before adding it to the offset (confirmed by reading it directly):
    // a positive `y` here subtracts from the offset, which is clamped at 0
    // -- a no-op from a resting position at the top. `y: -1.0` is what
    // actually moves the content down from there.
    let scrolled = [iced::Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
    })];
    let _ = ui.update(
        &scrolled,
        rig.cursor,
        &mut rig.renderer,
        &mut clipboard::Null,
        &mut rig.messages,
    );
    redraw(rig, &mut ui);
    rig.cache = ui.into_cache();
}

/// A widget event only *produces* a [`Message`] (`key`/`type_text` above,
/// via `ui.update`) — `app::update` is what actually changes `state`, same
/// as a live frame. Runs `drive` on every message collected since `before`,
/// in order, so a caller can do `let before = rig.messages().len(); key(...);
/// drive_new_messages(&mut rig, &mut state, before);`.
fn drive_new_messages(rig: &mut Rig, state: &mut AppState, before: usize) {
    let new_messages: Vec<Message> = rig.messages()[before..].to_vec();
    for msg in new_messages {
        drive(rig, state, msg);
    }
}

/// RFC-033 Amendment A4 §2 "The tooltip": the handoff asks to hover
/// Refresh at its own named scenario and read the real, drawn tooltip
/// text. That cannot be built on this file's own `ui.operate()`-based
/// mechanism (every other helper above and in [`squeeze_guard`] uses it)
/// — confirmed by reading the library directly: `iced_core::overlay::
/// Overlay::operate` defaults to an empty body, and `iced_widget::
/// tooltip`'s own private `Overlay` (what `Tooltip::overlay` returns
/// while open) never overrides it, only `layout`/`draw`. A real hover,
/// driven exactly like [`scroll_at`], does flip the tooltip's own
/// `State` to `Open` (confirmed directly too), but no `Operation` of any
/// kind — not `FindText`, not a custom one — can ever see inside it: the
/// traversal that would carry one there simply does not exist. Reading
/// what is actually drawn would need a pixel snapshot (`iced_test::
/// Simulator::snapshot`, OCR or a golden image) or a live capture
/// (`gui-session.sh`); this handoff asked for neither.
///
/// What *is* checkable here, and goes beyond the existing, purely
/// synthetic [`shell_name_budget::refresh_tooltip_carries_the_checking_
/// label_when_status_text_has_no_room`]: `status_text_el` draws no text
/// widget at all when its own `shown` is `false` (a bare `Space`
/// instead) — reachable by the ordinary, non-overlay tree walk every
/// other test here already uses. Rendering the handoff's own named
/// scenario and finding no "再読み込み中…" in the ordinary tree confirms
/// `status_shown == false`; combined with `is_refreshing == true`, the
/// already-locked contract of `status_shown_and_tooltip` (its own
/// `(bool, bool)` pairs are always `(true, false)` or `(false, true)`
/// while refreshing, never `(false, false)`) means `show_refresh_
/// tooltip` must be `true` -- the override this handoff names is active,
/// even though the override's own drawn text is unreachable from here.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner"
)]
fn refresh_tooltip_override_is_active_at_the_handoffs_own_scenario() {
    use knotra_ui::i18n::Locale;
    use knotra_vcs::Workspace;

    let logical = crate::tests::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);

    let config = crate::config::AppConfig {
        zoom_percent: 150,
        ..crate::config::AppConfig::default()
    };
    let mut state = AppState::new(config);
    state.catalog = knotra_ui::i18n::Catalog::for_locale(Locale::Ja);
    let workspace = Workspace::new("Main");
    let other = Workspace::new("Other");
    state.all_workspaces = vec![workspace.clone(), other];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = crate::state::LoadPhase::Ready;
    state.is_refreshing = true;
    crate::tests::headless::resize(&mut state, logical);

    assert_eq!(
        crate::view::dashboard::WidthMode::from_width(logical.width),
        crate::view::dashboard::WidthMode::Compact,
        "this scenario (800x600 at 150%) must land in the compact band -- a wider band would \
         leave real slack for the status text to show in instead of overriding the tooltip"
    );

    let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
    assert!(
        ui.find("再読み込み中…").is_err(),
        "at 800x600/150%/Japanese/two workspaces while refreshing, the handoff's own scenario \
         leaves no room for the status text itself -- it must not show in the ordinary tree, \
         so the refresh button's own tooltip carries it instead"
    );
}

const SIZE: Size = Size {
    width: 1100.0,
    height: 900.0,
};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod findings;

/// RFC-075 stage 3 §3/§7 row 4 — every window's own `entry_id`, called
/// directly against a constructed `AppState` (no `Rig` needed: `entry_id`
/// is a pure function of state, the same one `app/focus_ops.rs::entry_id`
/// dispatches to). Covers "a change is never the entry" for the six named
/// controls, and the general entry-per-phase shape for every window.
#[cfg(test)]
mod stage3_entry_ids;

/// Amendment A1 §1/§5 — the mechanism itself: focus follows its control's
/// id across a rebuild that reorders, adds, or removes rows, rather than
/// whatever happens to sit at the same tree position.
#[cfg(test)]
mod focus_follows_its_id;

/// Amendment A2 §1: "a focus target without an id cannot be followed"
/// (`knotra_ui::widget::keyed`'s own doc comment) — this is what stands
/// behind the claim that it never actually happens on the page, across
/// every layout §4 names, rather than leaving it asserted only in prose.
#[cfg(test)]
mod every_focus_target_has_an_id;

/// RFC-075 stage 3 §7 row 8 ("the single most important test in the
/// table", per the handoff): does focus follow its own control's id
/// *inside a window*, the same guarantee `focus_follows_its_id` already
/// proves for the page, now exercised through a real window — Get latest
/// safely's own plan.
#[cfg(test)]
mod stage3_focus_follows_id_in_windows;

/// RFC-075 stage 3 §7 rows 2-3 — Tab stays inside a window, wrapping at
/// both ends, and never reaches the page beneath it, for a representative
/// sample across every window kind this stage converted (not an
/// exhaustive one-test-per-window-per-phase sweep of inventory §6-§7,
/// which the handoff's own table calls for but is not all built here —
/// see this fork's own report for exactly which windows/phases this
/// covers and which it does not).
#[cfg(test)]
mod stage3_tab_and_confinement;

/// RFC-075 stage 3 §4 — the palette's and "Find work area"'s own
/// highlight cursor (`PaletteState::highlighted`/`ContextOpsState::
/// highlighted`): ↓/↑ move it, skipping disabled/current rows, wrapping
/// at the last, and returning to "nothing" (the field) at/before the
/// first. Both are pure state methods (`state::palette::move_highlight`,
/// `ContextOpsState::move_highlight`), so most of this is tested
/// directly against them — no `Rig` needed; the two cases that are
/// about real widget behaviour (typing, including Space, reaching the
/// field; Enter running whatever is highlighted) use `Rig`/`drive`.
#[cfg(test)]
mod stage3_highlight_cursors;

/// RFC-075 stage 3 §4/§7 row 6 — the workspace menu's own ↓/↑: unlike the
/// palette/"Find work area", these move *real* focus between real Tab
/// stops (`knotra_ui::widget::keyboard::focus_among`), wrapping, and
/// skipping the active workspace's own disabled row.
#[cfg(test)]
mod stage3_workspace_menu_arrows;

/// RFC-075 stage 3 §7 row 7 — the activity strip's own Undo (and the
/// detail panel's own controls, converted the same way this stage
/// converted every window) are real Tab stops, same as any other page
/// control.
#[cfg(test)]
mod stage3_page_controls_reachable_by_tab;

/// RFC-075 stage 3 §3/§7 row 3 — entry by keyboard, the synchronous case:
/// `settle_layer_focus`'s own `(None, Some(layer)) if is_shortcut`
/// branch, which returns `operation::focus(entry)` directly, with no
/// `Task::then` involved — confirmed working. (The phase-change branch's
/// own apparent failure to settle focus, found while writing this
/// module, turned out not to be a `Task::then` problem at all — see
/// `stage3_focus_follows_id_in_windows::
/// entry_is_the_already_selected_and_so_unreachable_disposition_toggle`'s
/// own finding.)
#[cfg(test)]
mod stage3_entry_by_shortcut;

/// RFC-075 stage 3 Amendment A1 §3 ("Return on close, tested") — every row
/// of the handoff's own table, each opened and closed by driving the exact
/// `Message` a real key press on a real control would publish (never by
/// poking `AppState` fields to fake a layer open), and "opened by a click"
/// reproduced the way the handoff itself prescribes: `drive()` directly,
/// with nothing given real focus first (RFC-121: a click presses without
/// focusing), so `tab_anchor`'s own real-focus check correctly reports
/// none.
///
/// **`drive()`'s own documented limit, worked around here every time it
/// matters:** `drive()` only ever applies a `Task`'s `Action::Widget`
/// operations, never its `Action::Output` messages (its own doc comment —
/// `stage3_highlight_cursors::enter_runs_the_highlighted_palette_entry`
/// already needs the identical one-more-`drive()`-call workaround for
/// `EntryClicked`'s own chained `DetailPanelMessage::Opened` output).
/// `settle_layer_focus`'s own `(None, Some(layer))` branch, when
/// `is_shortcut` is false, resolves `window_focus_mode` the same way — via
/// `tab_anchor().then(...)`, whose closure emits
/// `Message::WindowFocusModeResolved` as a `Task::done` **output**,
/// batched alongside (not instead of) a focus operation. Every test below
/// that opens a window through a real, non-shortcut key press (or a click)
/// drives that exact follow-up message itself, immediately after — never
/// assumes it happened for free.
#[cfg(test)]
mod stage3_amendment_a1_return_on_close;

/// RFC-075 stage 3 Amendment A1 §4 ("Mouse mode and phases, tested") —
/// every row of the handoff's own table, by the same real-key-path
/// discipline `stage3_amendment_a1_return_on_close`'s own doc comment
/// explains (including its identical need to drive `Message::
/// WindowFocusModeResolved` by hand after any non-shortcut open, since
/// `drive()` never applies a `Task`'s own `Action::Output` messages).
#[cfg(test)]
mod stage3_amendment_a1_mouse_mode_and_phases;

/// RFC-075 stage 3 Amendment A2 §4, rows 2-4 — row 1 is `stage3_amendment_
/// a1_return_on_close::remove_project_confirmed_lands_on_alphas_row_its_
/// neighbour` (that test itself *is* the amendment's own row 1, A2 §1's
/// rewrite of the test it replaces). Same real-key-path discipline as
/// every module above: a message mutates `state` only through `drive()`
/// (`crate::app::update`) or a real `key()` press; `focused_id()` only
/// ever reads the live tree `belongs_on`/`merge_reserved`/`entry_id`
/// themselves are never called directly to assert a result.
#[cfg(test)]
mod stage3_amendment_a2_tests;

/// RFC-075 handoff stage 4 §5, rows 1, 3, 5, 6 — Settings' own Tab
/// sequence, its selects' keyboard behaviour, and its per-workspace
/// Rename/Remove windows. Follows `stage3_tab_and_confinement`'s/
/// `stage3_amendment_a1_return_on_close`'s own conventions (`tab`/
/// `shift_tab`/`tab_to`/`assert_tab_sequence_wraps`/`last_message`, each a
/// small hand-rolled copy rather than a shared export, matching this
/// file's own established per-module precedent).
///
/// Every fixture here builds its own `AppState` on a fresh `tempfile::
/// TempDir`, never the real, resolved `AppPaths` `AppState::new` would
/// otherwise reach for — `SettingsMessage::*Changed`'s own handlers
/// (`app/misc.rs::handle_settings`) call `persist_config` on every choice,
/// and the workspace Rename/Remove flows call `save_workspace`/
/// `delete_workspace_file`, all genuine disk I/O. Driving those messages
/// for real (the whole point of this file, over calling `handle_settings`
/// by hand) must never touch the person's own real config/workspace files.
#[cfg(test)]
mod stage4_settings_tab_and_selects;

/// RFC-075 handoff stage 4 §5, rows 2 and 4 — History's own Tab sequence,
/// and the `FollowsId`-by-id mechanism (already proven for dashboard rows
/// in `focus_follows_its_id`) written for History's own per-entry
/// controls, keyed by each entry's stable key, its `OperationId`
/// (`view/ids.rs::history`'s own module doc comment).
#[cfg(test)]
mod stage4_history;

/// RFC-075 stage 4 Amendment A1 §2 — every row in the amendment's own
/// test table, each driven through the
/// real key/message path, on the dashboard's own plain `Column` (never
/// keyed) — `focus_belongs_to_reader` (`knotra_ui::widget::keyed.rs`) is
/// what every one of these actually exercises.
#[cfg(test)]
mod stage4_amendment_a1;

/// RFC-075 handoff "Get latest opens with focus" §1 — a window opened by a
/// command chosen from the keyboard in another window (so far, only the
/// Command Palette) must end up in `Keyboard` focus mode, however many
/// messages its own opening takes and whatever order they settle in.
/// Driven through [`drive_following_outputs`], never by hand-sending
/// `Message::WindowFocusModeResolved` — that is exactly what let the
/// pre-existing palette test in `stage3_amendment_a1_return_on_close`
/// pass despite the defect this covers.
#[cfg(test)]
mod stage3_get_latest_opens_with_focus;

/// RFC-075 handoff "Get latest opens with focus" Amendment A1 §1 — a
/// window that opens before its own plan/list is ready must land on
/// whatever entry it has once the keyboard/mouse answer arrives, not the
/// one (if any) it had when it opened. Both possible arrival orders of
/// `Message::WindowFocusModeResolved` and the window's own "content is
/// ready" message, each its own test; every control named in the
/// handoff's own §1; a second instance of the same defect class, found
/// by instrument (`ChangeWorkArea`'s own `LoadingList` phase).
#[cfg(test)]
mod stage3_amendment_a1_focus_when_the_answer_arrives;

/// RFC-087 handoff "Same as system" §4/R4: a system appearance change,
/// with a window open and a control focused and text already typed into
/// a real field, changes colors only — focus and the typed text are
/// exactly as they were.
#[cfg(test)]
mod system_appearance_preserves_focus_and_text;

/// RFC-087 stage 2 "the first screen asks for the theme" §4 — the
/// welcome screen's own Theme list: Tab order, apply/save/close/focus on
/// choosing, Escape, the `Navigate` same-screen fix, writing nothing to
/// disk on a bare system answer, and staying undrawn once a project
/// exists.
#[cfg(test)]
mod welcome_screen_theme_choice;

/// RFC-075 handoff "an open list can be used" §3 — one table of every real
/// list in the app (Language, Theme, Zoom, Refresh, Simultaneous reads,
/// Log size, the watch delay, Group, Sort, and Theme on the welcome
/// screen), each checked for ↓/↑/Home/End, Enter-and-focus-returns,
/// Escape-changes-nothing, and a click with a redraw between press and
/// release. Amendment A3: every list's own open card, swept by a dense
/// grid of clicks and checked against a wheel scroll, against its own
/// real, measured bounds rather than a guess from item text.
#[cfg(test)]
mod open_list_navigation;
