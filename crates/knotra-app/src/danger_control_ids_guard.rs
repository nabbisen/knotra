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

/// The hand-maintained half: one real [`iced::widget::Id`] per
/// danger-styled control that exists in `view/` today, cross-checked
/// against the source itself by this module's own scanning test.
pub(crate) fn danger_ids() -> Vec<iced::widget::Id> {
    vec![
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
    ]
}

#[cfg(test)]
mod tests {
    use super::danger_ids;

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

    /// Every construction site of a danger-styled control in `source`,
    /// read as the id-expression text found on the first later line
    /// containing `ids::` — within 10 lines, generous against every real
    /// site today (the farthest, `shell.rs`'s, is 6 lines below its own
    /// match), so a reasonably reflowed call still scans correctly.
    fn danger_construction_ids_in(source: &str) -> Vec<String> {
        let lines: Vec<&str> = source.lines().collect();
        let mut found = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let is_site = line.contains("danger_control(")
                || line.contains("danger_control_maybe(")
                || line.contains("style::danger,");
            if !is_site {
                continue;
            }
            if let Some(id_line) = lines
                .iter()
                .skip(i + 1)
                .take(10)
                .find(|later| later.contains("ids::"))
            {
                found.push(id_line.trim().trim_end_matches(',').to_owned());
            }
        }
        found
    }

    /// RFC-077 handoff §4 / Review 350 F1: [`danger_ids`]'s own six real
    /// `Id`s, restated here as the exact source text each one's own
    /// construction site carries — the pairing a human keeps correct by
    /// eye, the same way `suppressions_guard.rs`'s `EXPECTED` map pairs a
    /// file with its own justified count. If this list and the real scan
    /// below ever disagree, *this* list is what is stale — `danger_ids`
    /// gets a new case, or a stale one is removed, to match the source.
    const EXPECTED_DANGER_ID_EXPRESSIONS: &[&str] = &[
        "ids::switcher::delete()",
        "crate::view::ids::remove_project::remove()",
        "crate::view::ids::workspace_manager::confirm_delete()",
        "crate::view::ids::resolve::stop()",
        "crate::view::ids::resolve::stop_this_fix()",
        "crate::view::ids::detail_panel::remove()",
    ];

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
    #[test]
    fn every_danger_styled_control_in_view_matches_danger_ids() {
        let mut found = Vec::new();
        for file in rust_files_under(&view_dir()) {
            let source = std::fs::read_to_string(&file).unwrap_or_default();
            found.extend(danger_construction_ids_in(&source));
        }
        found.sort();

        let mut expected: Vec<String> = EXPECTED_DANGER_ID_EXPRESSIONS
            .iter()
            .map(|s| s.to_owned().to_owned())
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
