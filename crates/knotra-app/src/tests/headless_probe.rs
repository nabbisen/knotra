//! Task 108 §3 — probes whether `iced_test` 0.14's `Simulator` gives knotra
//! a level-2 (headless UI) harness, per the owner's updated
//! `.git-exclude/rules/project-instructions-gui-common.md`.
//!
//! Five questions, each its own test (or an `#[ignore]`d one with the
//! reason it cannot run everywhere): does it render knotra's view at all;
//! does Escape in a dialog behave the way a real window does today (it
//! does not yet — see §2's own comment); can it give a widget's bounds;
//! what can be varied (size/theme/language/zoom); and does a snapshot
//! stay stable.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary. Unlike the guards elsewhere in this file's siblings, these are
//! not text-scanning — they drive a real (headless) `iced` widget tree.

#[cfg(test)]
mod tests;
