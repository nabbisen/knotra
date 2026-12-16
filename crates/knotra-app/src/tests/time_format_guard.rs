//! Task 120 §1: no view calls `strftime` on a `jiff::Timestamp`/`Zoned`
//! itself — every on-screen time goes through `view/time.rs::format`, the
//! one place that knows whether to show it in the reader's own zone or
//! fall back to labelled UTC. Scoped to `crates/knotra-app/src/view/`
//! only (not `knotra-ui/src/widget/`, which draws no time of its own) —
//! `view/time.rs` itself is the one file allowed to call `.strftime(`
//! directly, since it is the helper being scanned for.
//!
//! **Text-scanning, not a real parser**, the same tradeoff every guard in
//! this project accepts.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests;
