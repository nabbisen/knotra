//! RFC-033 Amendment A1 handoff §2 R1: "Every unavailable control says why,
//! or is hidden." A guard in the shape of `danger_control_ids_guard.rs`: a
//! scan of every disabled-capable call site, cross-checked against a
//! hand-reviewed count so a new site cannot slip in unreviewed.
//!
//! **The scan**, run over every `.rs` file under `src/view/` with each
//! file's own `mod tests` (and everything after it) cut off first — the
//! same convention every file in this tree follows, so the one real
//! `#[cfg(test)]` module always sits at the end:
//!
//! ```text
//! for f in $(find crates/knotra-app/src/view -name "*.rs"); do
//!   line=$(grep -n "^mod tests" "$f" | head -1 | cut -d: -f1)
//!   [ -n "$line" ] && head -n "$((line-1))" "$f" || cat "$f"
//! done | grep -v '^[[:space:]]*//' | grep -oE \
//!   "on_press_maybe\(|on_submit_maybe\(|secondary_control_maybe\(|primary_control_maybe\(|danger_control_maybe\(|ghost_control_maybe\(|reasoned_control_maybe\(" \
//!   | wc -l
//! ```
//!
//! gives **38** real disabled-capable call sites (this module's own
//! [`tests::disableable_call_count`] is that same scan, minus the shell
//! pipeline). Every one, read by eye against this list while it was
//! written:
//!
//! **On `reasoned_control_maybe` already (a reason is structural, not
//! optional — Review 355's own R1 ask is satisfied by construction for
//! all of these, each checked that its `reason` argument's own condition
//! matches its `on_press` argument's):**
//! `add_project_modal.rs` (`next`, `add`, `add_btn`), `changelog.rs`
//! (`generate`), `context_switch.rs` (`switch`), `conflict.rs` (editor,
//! merge tool, `stop_control`, and `done_close` — Amendment A1 added the
//! last), `freezer.rs` (`validate_or_spinner`, `save`, and `share_action`
//! — Amendment A1 added the last), `smart_pull.rs` (`review_retry` —
//! Amendment A1's own fix for the handoff's "known now" case), `shell.rs`
//! (the switcher's active-workspace row — Amendment A1 added this one,
//! reusing `plain.switch.reason_current`), `detail_panel.rs` (`fetch_btn`
//! — Amendment A1 added this one), `dashboard/toolbar.rs`
//! (`toolbar_get_latest` — Amendment A1 added this one).
//!
//! **A hand-rolled equivalent (the same `column![control, text(reason)]`
//! shape `reasoned_control_maybe` itself builds, kept local to its own
//! call site instead — `workspace_manager.rs`'s own `confirm_shows_
//! reason`, `smart_pull.rs`'s `start_btn`, `settings.rs`'s `remove_btn`
//! (RFC-073 D4/Amendment A5 §6: the reason is a sibling *below the row*,
//! not inside it, so Rename and Remove keep one shared top edge —
//! R3-shaped already), `selection_bar.rs`'s four buttons
//! (`contextual_reasons`, one shared line per cause, not four repeated
//! ones), `context_switch.rs`'s `candidate_btn` (`reason_key`),
//! `command_palette.rs`'s result rows (`disabled_reason_key`).**
//!
//! **Exempt — never actually reachable with `None` today (read at the
//! call site, not assumed from the function's own generic `_maybe`
//! signature): `settings.rs`'s `rename_btn`/`add_workspace`,
//! `shell.rs`'s `icon_control_with_tooltip`/`header_icon_control` (both
//! generic builders; every real caller in the header bar passes a bare
//! `Message`, never a conditional), `command_palette.rs`'s own
//! `on_submit_maybe` (submits whatever is highlighted; nothing to
//! explain when nothing is — Enter is simply a no-op, not a drawn,
//! visibly-disabled control).**
//!
//! **Exempt — self-evident from what is already on screen, no second
//! copy needed: `smart_pull.rs`'s disposition toggle
//! (`current_or_control`'s own already-selected look *is* the reason,
//! the same as a pressed radio button never explaining itself in text);
//! `changelog.rs`'s project-toggle rows (disabled only while
//! `Collecting`, the same read-only-during-submit convention no field
//! anywhere else in the app narrates either); `freezer.rs`'s
//! `done_close` (disabled exactly while `push_is_running`, the same
//! condition that already puts "Sharing…" on screen in the same
//! breath — never one without the other).**
//!
//! **Exempt — a prior, deliberate decision this handoff does not reopen:
//! `dashboard/row.rs`'s per-row action (RFC-035 R13/Handoff 030 §6.2):
//! many rows on screen at once would each repeat the same "Busy" text,
//! so none of them say it — the control still disables correctly, it
//! just stopped re-explaining why. `toolbar_get_latest` and
//! `detail_panel.rs`'s `fetch_btn` are **not** the same case (each is
//! the one such control in its own view, not one of many repeated rows,
//! matching `context_switch.rs`'s own single-control precedent instead)
//! — which is why Amendment A1 gave *those* two a reason rather than
//! citing R13 for them too.**
//!
//! Text-scanning, not a real parser — the same tradeoff
//! `danger_control_ids_guard.rs` and `dialog_footer_order_guard.rs`
//! already accept. `#[cfg(test)]`-only.

#[cfg(test)]
mod tests {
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

    /// Every real disabled-capable call site in `source` — `mod tests`
    /// and everything after it cut off first (this tree's one real
    /// `#[cfg(test)]` module always sits at the end; an earlier,
    /// item-level `#[cfg(test)]`, like `dashboard/row.rs`'s own gated
    /// `use`, is not this boundary), whole-line comments dropped next (a
    /// mention of one of these names in prose is not a call).
    fn disableable_call_count(source: &str) -> usize {
        let live = match source.find("\nmod tests") {
            Some(at) => &source[..at],
            None => source,
        };
        const NAMES: &[&str] = &[
            "on_press_maybe(",
            "on_submit_maybe(",
            "secondary_control_maybe(",
            "primary_control_maybe(",
            "danger_control_maybe(",
            "ghost_control_maybe(",
            "reasoned_control_maybe(",
        ];
        live.lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .map(|line| NAMES.iter().filter(|name| line.contains(*name)).count())
            .sum()
    }

    /// Restated here as a bare count — this guard's real job (per the
    /// module doc above) is the by-eye review of what each site does
    /// when disabled; what a scan can cheaply keep honest going forward
    /// is that no site was added or removed without updating that
    /// review.
    const EXPECTED_DISABLEABLE_CALL_COUNT: usize = 38;

    #[test]
    fn every_disableable_call_site_was_reviewed_in_the_module_doc() {
        let mut total = 0;
        for file in rust_files_under(&view_dir()) {
            let Ok(source) = std::fs::read_to_string(&file) else {
                continue;
            };
            total += disableable_call_count(&source);
        }
        assert_eq!(
            total, EXPECTED_DISABLEABLE_CALL_COUNT,
            "found {total} real disabled-capable call sites under view/, \
             expected {EXPECTED_DISABLEABLE_CALL_COUNT} (this module's own \
             doc comment reviews each one by name) — a site was added or \
             removed without updating that review"
        );
    }
}
