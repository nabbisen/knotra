//! RFC-077 handoff §4 / Review 350 F1: the exact set of danger-styled
//! control ids anywhere in `view/`, kept correct by a scan of the real
//! source rather than a hand list nobody re-checks.
//!
//! [`danger_ids`] is the hand-maintained half — the six ids today, as real
//! [`iced::widget::Id`] values, read by `keyboard_acceptance.rs`'s own
//! dialog-enumeration test (RFC-077 handoff §4's "one test enumerates
//! every dialog") to check that no window's first focus ever lands on one
//! of them. On its own, a hand list like that is exactly what Review 350
//! F1 rejected about request 216's grep table: true today, with nothing
//! keeping it true.
//!
//! So [`tests::every_danger_styled_control_in_view_matches_danger_ids`],
//! below, re-derives the same set from `view/`'s own source at every test
//! run — scanning for `danger_control(`, `danger_control_maybe(` and
//! `style::danger,` (the three ways a control gets this style:
//! `knotra-ui/src/widget/buttons.rs`'s two dedicated constructors, or
//! `style::danger` passed directly into `reasoned_control_maybe`), then
//! reading forward from each match for the first subsequent line naming
//! an `ids::` path — this project's own convention for where a call's id
//! argument lives, confirmed by eye against the six real sites that exist
//! today. If a seventh ever appears — anywhere under `view/`, in any new
//! file — this test's own scan finds it and the assertion fails, exactly
//! where [`danger_ids`] needs a seventh entry added. This guard cannot go
//! stale the way a document can: it runs on every push, against the
//! source itself, not a snapshot of it.
//!
//! Text-scanning, not a real parser — the same tradeoff
//! `suppressions_guard.rs` and `button_style_guard.rs` already accept.
//!
//! `#[cfg(test)]`-only (gated at its own `mod` declaration in `main.rs`):
//! this module never compiles into the shipped binary.

/// RFC-033 Amendment A1 Commit 4: one list instead of two kept in sync by
/// eye. Before this macro, [`danger_ids`]'s six real [`iced::widget::Id`]
/// values and `tests::EXPECTED_DANGER_ID_EXPRESSIONS`' six source-text
/// strings were separate `vec!`/`&[...]` literals — nothing stopped a
/// seventh entry from landing in one and not the other, short of the
/// scanning test itself failing later.
///
/// RFC-033 Amendment A2/A3, H2: each arm used to pair a hand-typed
/// `$source_text` literal alongside `$id`, which Review 360 H2 rejected —
/// a hand-typed copy nobody re-checks is exactly the "one list, not two"
/// problem Commit 4 otherwise fixed, just moved inside one macro
/// invocation instead of removed. Now each arm takes `$id` alone, and
/// `EXPECTED_DANGER_ID_EXPRESSIONS` is derived from it via `stringify!`.
/// `stringify!($id)` cannot be compared character-for-character against
/// the real call site's own text, though: `$id` is always written fully
/// qualified here (this module has no `use crate::view::ids;` of its
/// own), while a real site's text can be shorter where that file's own
/// `use` already shortens it (`shell.rs`'s own `ids::switcher::
/// delete()`, with no `crate::view::` prefix), and `stringify!` itself
/// inserts a space around every token (`"crate :: view :: ids ::
/// switcher :: delete ()"`) that no real source line carries. Both
/// sides are normalized identically by `tests::normalize_id_expression`
/// below before comparing — strip all whitespace, then keep only the
/// suffix starting at `"ids::"` — so a fully-qualified, stringify!'d
/// expression and a shortened, literally-scanned one still compare
/// equal when they name the same control.
macro_rules! danger_controls {
    ($($id:expr),+ $(,)?) => {
        /// The hand-maintained half: one real [`iced::widget::Id`] per
        /// danger-styled control that exists in `view/` today,
        /// cross-checked against the source itself by this module's own
        /// scanning test.
        pub(crate) fn danger_ids() -> Vec<iced::widget::Id> {
            vec![$($id),+]
        }

        #[cfg(test)]
        mod generated {
            /// RFC-077 handoff §4 / Review 350 F1 / RFC-033 Amendment A3
            /// H2: [`super::danger_ids`]'s own six real `Id`s, restated
            /// here as `stringify!($id)` — never a hand-typed copy — so
            /// the two halves cannot drift in content, only ever in
            /// count, which `tests::danger_ids_has_one_entry_per_
            /// expected_expression` still checks.
            pub(crate) const EXPECTED_DANGER_ID_EXPRESSIONS: &[&str] =
                &[$(stringify!($id)),+];
        }
    };
}

danger_controls! {
    // view/shell.rs:370 — the workspace switcher's own "Delete",
    // reached only by further Tab inside the open menu, never its
    // entry (`shell::switcher_menu_entry_id` never returns it).
    crate::view::ids::switcher::delete(),
    // view/remove_project_dialog.rs:63 — "Remove from list"; "Keep"
    // is this dialog's own entry.
    crate::view::ids::remove_project::remove(),
    // view/workspace_manager.rs:205 — "Confirm delete"; Cancel is
    // this dialog's own entry.
    crate::view::ids::workspace_manager::confirm_delete(),
    // view/overlays/conflict.rs:181 (within `resolve_panel`'s
    // `ConfirmStop` body) — "Stop and discard edits"; "Keep fixing"
    // is this phase's own entry.
    crate::view::ids::resolve::stop(),
    // view/overlays/conflict.rs:526 — the main sheet's own "Stop this
    // fix attempt"; RFC-077 D3 exists because this one *was* the
    // entry in "Ready to finish" with nothing left to choose.
    crate::view::ids::resolve::stop_this_fix(),
    // view/detail_panel.rs:376 — "Remove from workspace", inline in
    // the dashboard's detail panel. Not a `Layer` dialog at all, so
    // no dialog-focus test ever needs to check it directly — kept
    // here anyway, so the scan below (which does not know or care
    // what is and is not a `Layer`) has a complete set to match.
    crate::view::ids::detail_panel::remove(),
}

#[cfg(test)]
mod tests;
