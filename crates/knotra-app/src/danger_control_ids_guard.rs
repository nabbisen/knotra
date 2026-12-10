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
mod tests {
    use super::danger_ids;
    use super::generated::EXPECTED_DANGER_ID_EXPRESSIONS;

    /// Recursively collect every `.rs` file under `dir` — the same small
    /// hand-rolled walk `suppressions_guard.rs` and `button_style_guard.rs`
    /// each keep their own copy of, rather than a shared dependency.
    fn rust_files_under(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut files = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return files;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                files.extend(rust_files_under(&path));
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                files.push(path);
            }
        }
        files
    }

    fn view_dir() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/view")
    }

    /// RFC-033 Amendment A3, H2: both sides of the comparison below name
    /// the same control in different spellings — a real call site's own
    /// text (shortened where that file's `use` already shortens it) and
    /// a `stringify!($id)` expansion of the macro's always-fully-
    /// qualified `$id` (spaced around every token). Stripping all
    /// whitespace and keeping only the suffix from `"ids::"` onward
    /// normalizes both to the same canonical form without needing a
    /// hand-typed stand-in for either one.
    fn normalize_id_expression(expr: &str) -> String {
        let no_whitespace: String = expr.chars().filter(|c| !c.is_whitespace()).collect();
        match no_whitespace.find("ids::") {
            Some(i) => no_whitespace[i..].to_owned(),
            None => no_whitespace,
        }
    }

    /// Every construction site of a danger-styled control in `source`,
    /// read as the id-expression text found on the first later line
    /// containing `ids::` — within 10 lines, generous against every real
    /// site today (the farthest, `shell.rs`'s, is 6 lines below its own
    /// match), so a reasonably reflowed call still scans correctly.
    ///
    /// RFC-033 Amendment A3, H2: a site whose `ids::` line this scan
    /// cannot find within that window is still recorded — as an
    /// `<unresolved: file:line>` marker naming exactly where — rather
    /// than silently omitted. Review 360 H2's own finding: omitting it
    /// let the guard merely fail to notice a real, unresolvable site
    /// instead of failing loudly on it; a marker can never coincidentally
    /// match a real, normalized `ids::` expression, so it always shows up
    /// as a mismatch, with its own file and line named in the message.
    fn danger_construction_ids_in(file: &std::path::Path, source: &str) -> Vec<String> {
        let lines: Vec<&str> = source.lines().collect();
        let mut found = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let is_site = line.contains("danger_control(")
                || line.contains("danger_control_maybe(")
                || line.contains("style::danger,");
            if !is_site {
                continue;
            }
            match lines
                .iter()
                .skip(i + 1)
                .take(10)
                .find(|later| later.contains("ids::"))
            {
                Some(id_line) => {
                    found.push(normalize_id_expression(
                        id_line.trim().trim_end_matches(','),
                    ));
                }
                None => {
                    found.push(format!("<unresolved: {}:{}>", file.display(), i + 1));
                }
            }
        }
        found
    }

    /// RFC-033 Amendment A1 Commit 4: the `danger_controls!` macro
    /// generates `danger_ids()` and `EXPECTED_DANGER_ID_EXPRESSIONS` from
    /// the same one list, so this can no longer fail by the two drifting
    /// apart in count — it still checks that the macro's own expansion
    /// did what it claims.
    #[test]
    fn danger_ids_has_one_entry_per_expected_expression() {
        assert_eq!(
            danger_ids().len(),
            EXPECTED_DANGER_ID_EXPRESSIONS.len(),
            "danger_ids() and EXPECTED_DANGER_ID_EXPRESSIONS must name the same controls, \
             one for one"
        );
    }

    /// The guard itself: scans every `.rs` file under `src/view/` for a
    /// danger-styled construction site and asserts the set found is
    /// exactly [`EXPECTED_DANGER_ID_EXPRESSIONS`] — unordered, since the
    /// scan's own file-system walk order is not meaningful. A new
    /// `danger_control`/`danger_control_maybe`/`style::danger,` call
    /// anywhere under `view/` changes what this finds, failing until
    /// [`danger_ids`] and this expected list both gain its id.
    ///
    /// RFC-033 Amendment A1 Commit 4 / Amendment A3 H2: both failure modes
    /// `danger_controls!` is still meant to catch, each confirmed directly
    /// in a temporary, reverted edit (never committed):
    /// - **an unlisted site** — a fake `danger_control_maybe(`/`ids::`
    ///   pair added as a comment in `freezer.rs`, not added to the macro,
    ///   failed here (`left` grew a seventh entry `right` does not have).
    /// - **an unresolvable site** — a fake `danger_control_maybe(` added
    ///   as a comment in `freezer.rs` with no `ids::` line anywhere in
    ///   its own 10-line window, so the scan cannot read its id at all.
    ///   Before H2's fix this one *vanished* from `found` silently (the
    ///   `continue`/no-op branch Review 360 found) rather than failing —
    ///   confirmed directly: with the old code, that mutation still
    ///   failed only by coincidence (a real count mismatch from adding
    ///   the comment at all, not from the unresolvable site itself being
    ///   named). With the `<unresolved: file:line>` marker in place, this
    ///   mutation fails and names the exact file and line that could not
    ///   be resolved — the loud failure H2 requires, not a silent skip.
    #[test]
    fn every_danger_styled_control_in_view_matches_danger_ids() {
        let mut found = Vec::new();
        for file in rust_files_under(&view_dir()) {
            let source = std::fs::read_to_string(&file).unwrap_or_default();
            found.extend(danger_construction_ids_in(&file, &source));
        }
        found.sort();

        let mut expected: Vec<String> = EXPECTED_DANGER_ID_EXPRESSIONS
            .iter()
            .map(|s| normalize_id_expression(s))
            .collect();
        expected.sort();

        assert_eq!(
            found, expected,
            "a danger-styled control's construction site in view/ no longer matches \
             EXPECTED_DANGER_ID_EXPRESSIONS (and danger_ids()) — update both to match the \
             real source"
        );
    }
}
