//! RFC-071 D2: catches a text `Weight` set anywhere outside the one place
//! permitted — `strong()` in `knotra-ui/src/widget/layout.rs`. The shape of
//! `text_size_guard.rs`: text-scanning, skips comment lines (the same
//! reasoning — a doc comment describing this guard's own pattern is prose,
//! not a call site), and asserts an exact expected map rather than "zero
//! everywhere", so the one legitimate site is pinned by name and count, not
//! merely allowed to slip past a looser "nothing outside view/" rule.
//!
//! **Scans the whole `crates/` tree**, not only `view/`/`widget/` the way
//! `text_size_guard.rs` does — a weight is not inherently a view-layer
//! concern the way a text size is, so RFC-071 D2's "No view names a weight
//! itself" is read at its widest: nowhere in any of the three crates names
//! one, except the single helper this guard pins.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests;
