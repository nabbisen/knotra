//! Task 110 §4 — Tab, at level 2, not on a real window.
//!
//! iced 0.14 has no accessibility tree (confirmed: neither `iced` nor
//! `iced_winit` name `accesskit`/`a11y` anywhere, not even behind an
//! unselected optional feature), so the owner's GUI rules' AT-SPI path is
//! closed for this application specifically. At the time this file was
//! written, knotra moved keyboard focus with its own model —
//! `overlay_focus`, inside each layer's own focus order (RFC-066) — never
//! through a snora/iced widget-tree focus at all; RFC-075 retired that
//! model (every window's own controls are real snora focus targets now),
//! but Tab/Shift-Tab's own *routing* is unchanged either way — still
//! `app.rs`'s own subscription-driven `keyboard::listen()`, which this
//! file's own tests exist to confirm snora's overlay machinery does not
//! intercept first. So the snora 0.53 → 0.57 upgrade can change only one
//! thing about Tab: whether the key **reaches** knotra's own
//! `app.rs::subscription`-driven `keyboard::listen()` while a dialog or
//! sheet is open, or whether snora's own overlay machinery now swallows
//! it the way it already swallows Escape (`escape_verification.rs`'s own
//! module doc). The `Simulator` answers that directly: a key tap that
//! reaches no handler in the view tree returns `event::Status::Ignored`
//! from `Simulator::tap_key`, and publishes no message — exactly what a
//! real window's behaviour requires here, since Tab itself is routed
//! entirely by `app.rs`'s subscription, which the `Simulator` never runs
//! at all; snora must not intercept the key before it gets the chance.
//!
//! One test per window in Task 107 §4's own table that takes Tab (Add
//! project at step 1 and step 2, Remove project, Save release point at
//! the ready check, Get latest safely at the plan, the Resolve sheet with
//! Stop's confirmation open, and Rename workspace — the command palette
//! and the workspace menu are excluded: that table's own Tab column
//! reads "—" for both). Each asserts both `Tab` and `Shift+Tab` return
//! `Ignored` and publish nothing.

#[cfg(test)]
mod tests;
