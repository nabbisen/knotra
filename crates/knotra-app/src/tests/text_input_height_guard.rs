//! RFC-073 handoff Amendment A3 §2: every `text_input(...)` built anywhere
//! in `crates/knotra-app/src/view/` or `crates/knotra-ui/src/widget/` must
//! reach `BUTTON_HEIGHT` — a field you click into is a target like any
//! other (the stage 2 capture's own search field, drawn at iced's unset
//! default, is what prompted this). `text_input` has no `.height(...)`
//! builder, so the rule this guard checks is "`BUTTON_HEIGHT` is named
//! somewhere in the call's own builder chain", by padding — the shape
//! `button_height_guard.rs` already checks for buttons, aimed at fields
//! instead.
//!
//! A call to `styled_text_input(...)` (`knotra-ui/src/widget/field.rs`) is
//! not itself a bare `text_input(` call — `is_text_input_callee` only
//! matches the literal identifier `text_input`, never a longer name ending
//! in it — so every such call site is silently out of this guard's scope:
//! `styled_text_input`'s own definition is what gets scanned, and its own
//! bare `text_input(...)` names `BUTTON_HEIGHT` in its own chain.
//! `FocusTarget::text_input(...)` (a different function on a different
//! type, nothing to do with `iced::widget::text_input`) is excluded the
//! same way a qualified path is always excluded: it ends in `::text_input`.
//!
//! **Text-scanning, not a real parser**, the same tradeoff every guard in
//! this project accepts.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests;
