//! RFC-073 Amendment A2: catches a `button(...)` built in
//! `crates/knotra-app/src/view/`/`crates/knotra-ui/src/widget/` whose own
//! builder chain never calls `.style(...)` — the gap A1 found: an
//! unstyled button falls back to iced's default, which this app's theme
//! renders filled, indistinguishable from `style::primary` by eye, with
//! nothing naming that choice. `button_label_guard.rs`'s discipline and
//! directory roots, applied to a different question.
//!
//! A call to a knotra helper that builds its own `button(...)` internally
//! (`select_mode_button(...)`, `centered_button_label(...)`, …) is not
//! itself a bare `button(` call —
//! `is_button_callee` only matches the literal identifier `button`, never
//! a longer name ending in it — so every such call site is silently out
//! of this guard's scope, exactly as intended: the helper's own
//! definition is what gets scanned and must supply the `.style(...)`.
//!
//! **Text-scanning, not a real parser**, the same tradeoff every guard in
//! this project accepts. The one shape assumption: `.style(...)` must
//! appear **somewhere** in the chain directly following `button(...)`'s
//! own closing paren, at the same bracket depth — inside a `move |...| { … }`
//! closure body passed to a *later* `.style(...)` call is still "this
//! chain", since the closure's own braces nest one level deeper and the
//! scan does not stop there; a `.style(...)` belonging to a *different*,
//! unrelated button (reached only after this chain's own statement ends)
//! is outside it, because the scan stops at the first `;` or
//! depth-negative bracket at the chain's own depth.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests;
