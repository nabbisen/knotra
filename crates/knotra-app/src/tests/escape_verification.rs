//! Task 107 §4 Level 2 — Escape closes each window exactly once, through
//! snora 0.57's own `on_close_modals`/`on_close_menus`, the same way a
//! real window's `app.rs::subscription`-driven Escape already does
//! (`close_topmost_layer`). Each test builds the state with that window
//! open, taps Escape through the headless harness, asserts the message(s)
//! `into_messages()` gives, then feeds that message to `crate::app::update`
//! and asserts the resulting state — the two-step check Task 107 §4 asks
//! for, not just "a message came out".
//!
//! Every row but one asserts exactly one `Message::Shortcut(ShortcutMessage
//! ::Close)`, matching every other window's own close message
//! (`view.rs`'s `on_close_modals`). The workspace menu is the documented
//! exception: it is a `header_menu`, not a `dialog`/`sheet`, dismissed by
//! `on_close_menus`, wired to `Message::Workspace(WorkspaceMessage::
//! SwitcherToggled)` instead (`view.rs`'s own `.on_close_menus(...)` call).
//!
//! **Task 111:** every window whose entry focus is a text input — the
//! command palette, Add project (both steps), Rename workspace and New
//! workspace — gets a second test starting from that field focused
//! (clicked into first, the same way `click_then_tap_escape` below and
//! `tab_verification.rs`'s Rename test do), proving `escape_first` sees
//! Escape before the field does, not only the unfocused case every row
//! already covered. Before Task 111's fix, `tab_and_escape_in_rename_
//! workspace_with_the_field_focused` (`tab_verification.rs`) showed the
//! defect directly: `Captured`, zero messages — the dialog needed a
//! second press. The focused-field rows here are this file's own
//! equivalent demonstration, one per window, now passing.
//!
//! An input-method composition keeps its own Escape — the module doc on
//! `knotra_ui::widget::escape_first` explains why — exercised at the end
//! of this file.

#[cfg(test)]
mod tests;
