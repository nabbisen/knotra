//! RFC-033 Amendment A1 §1: every real `dialog_footer(` call site's own
//! `cancel` argument is built through `ghost_control`/`ghost_control_maybe`
//! — "Cancel, and Close in a dialog that only reports, are both plain
//! text (ghost) everywhere" — paired with
//! `widget::overlay::tests::dialog_footer_places_cancel_left_of_primary_
//! both_in_the_right_half` (`knotra-ui`), which checks the one thing this
//! module cannot: the real rendered *position* of Cancel relative to
//! Primary. `dialog_footer` itself guarantees that position for every
//! caller by construction (D3 item 3: "do it once, where the footer is
//! built") — this module's own job is the other half, the one fact
//! `dialog_footer` cannot enforce on its caller's behalf: which *style*
//! each call site hands it as `cancel`.
//!
//! Every `dialog_footer(` call site, enumerated by
//! `grep -rn "dialog_footer(" crates/knotra-app/src/view/*.rs crates/knotra-app/src/view/overlays/*.rs`
//! (23 real call sites):
//!
//! ```text
//! view/workspace_manager.rs:150   (create workspace)
//! view/workspace_manager.rs:237   (delete workspace)
//! view/remove_project_dialog.rs:57
//! view/overlays/conflict.rs:190   (ConfirmStop)
//! view/overlays/conflict.rs:556   (the main resolve-panel footer)
//! view/overlays/context_switch.rs:193   (BrowsingList)
//! view/overlays/context_switch.rs:237   (ConfirmSwitch)
//! view/overlays/context_switch.rs:369   (Done)
//! view/add_project_modal.rs:145   (Path)
//! view/add_project_modal.rs:202   (AlreadyInWorkspace)
//! view/add_project_modal.rs:255   (Name)
//! view/add_project_modal.rs:311   (Search, running)
//! view/add_project_modal.rs:340   (Search, no matches)
//! view/add_project_modal.rs:536   (Search, found)
//! view/overlays/smart_pull.rs:138   (RetryPreparationFailed)
//! view/overlays/smart_pull.rs:339   (AwaitingConfirm)
//! view/overlays/smart_pull.rs:693   (Done, pull_result_view)
//! view/overlays/changelog.rs:115   (Idle)
//! view/overlays/changelog.rs:132   (Collecting)
//! view/overlays/changelog.rs:181   (Ready)
//! view/overlays/freezer.rs:157   (Idle/Validating)
//! view/overlays/freezer.rs:323   (ValidationReady)
//! view/overlays/freezer.rs:489   (Done)
//! ```
//!
//! Each one's own `cancel` argument was read by eye against this exact
//! list while writing it (not inferred from the call's own shape): every
//! one is either a `ghost_control(`/`ghost_control_maybe(` call inline,
//! or a local `cancel_btn`/`cancel` binding whose own right-hand side is
//! one of those two calls, a few lines above (`workspace_manager.rs`'s
//! two `cancel_btn`s, `add_project_modal.rs`'s one `cancel_btn` shared by
//! its three search-phase branches). No call site here passes
//! `primary_control`, `danger_control` or `secondary_control` as
//! `cancel`.
//!
//! Text-scanning, not a real parser — the same tradeoff
//! `danger_control_ids_guard.rs`, `suppressions_guard.rs` and
//! `button_style_guard.rs` already accept. `#[cfg(test)]`-only (gated at
//! its own `mod` declaration in `main.rs`): this module never compiles
//! into the shipped binary.

#[cfg(test)]
mod tests;
