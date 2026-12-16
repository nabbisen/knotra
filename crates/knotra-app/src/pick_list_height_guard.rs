//! RFC-075 stage 5 §3: this guard's own original job — catching a bare
//! `pick_list(...)` built with no `BUTTON_HEIGHT` anywhere in its own
//! builder chain — is now vacuous: `styled_pick_list`, the one place that
//! ever called `pick_list` directly, retired with the rest of the old
//! focus model (handoff §1), and nothing else in `view/`/`widget/` calls
//! `pick_list` at all (`select_control`, the sole surviving select
//! primitive, is built on `snora::design::select` instead — confirmed,
//! `grep -rn 'pick_list(' crates/knotra-app/src/view crates/knotra-ui/src/
//! widget` finds nothing). The scanner itself (`rust_files_under`/
//! `check_source`/`Violation` and the two tests proving its own matching
//! rules) is gone with it, rather than left to pass on an empty scan
//! forever and tell no one why.
//!
//! What remains answers the same underlying question a different way —
//! not a text scan, since `select_control` never calls `pick_list(` for
//! one to find, and `Select` exposes no `.height(...)` builder to scan for
//! either: a rendered measurement, reading the drawn control's own height
//! back from pixels.

#[cfg(test)]
mod tests;
