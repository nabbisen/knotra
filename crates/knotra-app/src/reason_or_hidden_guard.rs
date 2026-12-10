//! RFC-033 Amendment A1 handoff §2 R1: "Every unavailable control says why,
//! or is hidden." A guard in the shape of `danger_control_ids_guard.rs`: a
//! scan of every disabled-capable call site under `src/view/`, now checked
//! **individually** (RFC-033 Amendment A2/A3, H2/H3) rather than only by a
//! hand-reviewed total count — Review 360 H3's own finding: a count can go
//! on being right by coincidence (one site lost, a different one gained)
//! long after the review behind it has gone stale, and nothing short of
//! rereading the whole module doc by eye would ever catch that.
//!
//! **The scan**, run over every `.rs` file under `src/view/` with each
//! file's own `mod tests` (and everything after it) cut off first — the
//! same convention every file in this tree follows, so the one real
//! `#[cfg(test)]` module always sits at the end — for a construction site
//! of any of: `on_press_maybe(`, `on_submit_maybe(`, `secondary_control_
//! maybe(`, `primary_control_maybe(`, `danger_control_maybe(`,
//! `ghost_control_maybe(`, `reasoned_control_maybe(`.
//!
//! Every site is checked one of two ways:
//! - **On `reasoned_control_maybe` itself** — reasoned by construction
//!   (Review 355's own R1 ask is satisfied by the function's own shape),
//!   needs nothing further. Six real sites today: `detail_panel.rs`
//!   (`fetch_btn`), `shell.rs` (the switcher's active-workspace row),
//!   `dashboard/toolbar.rs` (`toolbar_get_latest`), `conflict.rs` (editor,
//!   merge tool), `freezer.rs` (`share_action`).
//! - **Everything else** — one of the six bare `_maybe` builders, each
//!   needing a reason that lives somewhere other than its own call —
//!   must appear in [`ALLOW_LIST`] below, named by file and identity, with
//!   a category this module's own
//!   [`tests::every_disableable_call_site_is_reasoned_or_allow_listed`]
//!   checks is one it actually recognizes. A new, unlisted site fails
//!   loudly there, naming the exact file and identity the scan found — not
//!   a count drifting by one with no further clue which site moved.
//!
//! **Categories**, and why each one is not a R1 violation:
//! - `"reasoned-via-dialog-footer"` — the bare button's own `reason`
//!   parameter is always `None` (an `R3:` comment at the call site says
//!   so); the real reason goes to `dialog_footer`'s single `reason` slot
//!   instead, so a reasoned button is never alone taller than its
//!   siblings (RFC-033 Amendment A1's own fix for this). Structurally
//!   reasoned, just not through `reasoned_control_maybe` itself:
//!   `workspace_manager.rs` (`confirm`, `confirm_delete`), `add_project_
//!   modal.rs` (`next`, `add`, `search_add`), `changelog.rs` (`generate`),
//!   `context_switch.rs` (`confirm`), `conflict.rs` (`stop_this_fix`,
//!   `done_close`), `freezer.rs` (`check_readiness`, `save`), `smart_
//!   pull.rs` (`review_retry`, `start`). This module's own prior text
//!   called two of these ("`confirm_shows_reason`", "`start_btn`")
//!   hand-rolled; rereading each one's own `R3:` comment directly (not
//!   trusting that prose) found the same dialog_footer-routed shape as
//!   every sibling in this bucket, so both are recategorized here.
//! - `"hand-rolled"` — the same `column![control, text(reason)]` shape
//!   `reasoned_control_maybe` itself builds, kept local to its own call
//!   site instead: `settings.rs` (`remove_btn`), `selection_bar.rs` (all
//!   four — one shared contextual line per cause, not four repeated
//!   ones), `context_switch.rs` (`candidate_btn`), `command_palette.rs`
//!   (`result_item`'s own row button), `activity_strip.rs` (`retry` — its
//!   reason is collected and rendered on its own line below the row,
//!   never pushed into the row itself, Task 142/b/19), `dashboard/
//!   toolbar.rs` (`select_mode_button`, reproducing `reasoned`'s own
//!   composition by its own doc comment). The last two were not named in
//!   this module's prior text at all — found only by rereading every real
//!   site rather than trusting the existing prose, the exact thing H3
//!   exists to make automatic.
//! - `"exempt-unreachable"` — never actually reachable with `None` today,
//!   read at the call site, not assumed from the function's own generic
//!   `_maybe` signature: `settings.rs` (`rename_btn`, `add_workspace`),
//!   `shell.rs` (`icon_control_with_tooltip`, `header_icon_control` — both
//!   generic builders; every real caller in the header bar passes a bare
//!   `Message`, never a conditional, so these are named by their own
//!   function, not a caller-supplied `Id` that differs per call and is
//!   not the relevant fact here).
//! - `"exempt-not-visible"` — not a drawn, visibly-disabled control at
//!   all: `command_palette.rs`'s own `on_submit_maybe` on the query field
//!   (submits whatever is highlighted; nothing to explain when nothing
//!   is — Enter is simply a no-op).
//! - `"exempt-self-evident"` — the control's own already-selected or
//!   already-explained look *is* the reason, the same as a pressed radio
//!   button never explaining itself in text: `smart_pull.rs`'s disposition
//!   toggle (`pick_disposition_btn`), `changelog.rs`'s project-toggle rows
//!   (disabled only while `Collecting`, the same read-only-during-submit
//!   convention no field anywhere else narrates either), `freezer.rs`'s
//!   `done_close` (disabled exactly while `push_is_running`, the same
//!   condition that already puts "Sharing…" on screen in the same
//!   breath).
//! - `"exempt-prior-decision"` — a prior, deliberate decision this
//!   amendment does not reopen: `dashboard/row.rs`'s per-row action
//!   (RFC-035 R13/Handoff 030 §6.2) — many rows on screen at once would
//!   each repeat the same "Busy" text, so none of them say it.
//! - `"gap-not-in-scope"` — a real finding, not a justification: `shell.
//!   rs`'s `switcher::delete()` shows no reason at all when it disables
//!   (the switcher's last remaining workspace cannot be deleted, and
//!   nothing on screen says why). Found only by this amendment's own
//!   individual check — the count-based guard this amendment replaces
//!   could not have caught it, since the total was correct either way.
//!   Not fixed here: a new reason is new user-facing copy, outside this
//!   amendment's own scope (H1-H5), and is reported to the architect
//!   rather than decided unilaterally. Listed so this guard reflects the
//!   real, current source rather than silently omitting a site that does
//!   not fit any of the categories above — the opposite of asserting it
//!   is fine.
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

    const NAMES: &[&str] = &[
        "on_press_maybe(",
        "on_submit_maybe(",
        "secondary_control_maybe(",
        "primary_control_maybe(",
        "danger_control_maybe(",
        "ghost_control_maybe(",
        "reasoned_control_maybe(",
    ];

    /// RFC-033 Amendment A3, H3: the same normalization
    /// `danger_control_ids_guard.rs` uses — strip all whitespace, keep
    /// only the suffix from `"ids::"` onward — so a fully-qualified call
    /// site and a shortened one (a local `use` already strips the
    /// `crate::view::` prefix) name the same control. Duplicated rather
    /// than shared across the two guard modules, the same tradeoff
    /// `rust_files_under`/`view_dir` already accept in both.
    fn normalize_id_expression(expr: &str) -> String {
        let no_whitespace: String = expr.chars().filter(|c| !c.is_whitespace()).collect();
        let from_ids = match no_whitespace.find("ids::") {
            Some(i) => &no_whitespace[i..],
            None => &no_whitespace,
        };
        // Keep only the dotted call path, not its own arguments (which
        // differ per call even for the same control, e.g. `(&ws.id)` for
        // a per-row `Id`) or anything chained after the call closes.
        match from_ids.find('(') {
            Some(i) => from_ids[..i].to_owned(),
            None => from_ids.to_owned(),
        }
    }

    /// The nearest enclosing `fn` name above line `at` (0-indexed) in
    /// `lines` — the identity for a site with no `ids::` expression of
    /// its own to name it by at all: a generic builder taking `id` as a
    /// parameter (the real `Id` differs per caller and is not the
    /// relevant fact for this guard), or a genuinely per-row dynamic
    /// control with no static `Id` anywhere in its own construction.
    fn enclosing_fn_name(lines: &[&str], at: usize) -> Option<String> {
        lines[..at].iter().rev().find_map(|line| {
            let trimmed = line.trim_start().trim_start_matches("pub ");
            let after_fn = trimmed.strip_prefix("fn ")?;
            let name_end = after_fn.find(['<', '(', ' '])?;
            Some(after_fn[..name_end].to_owned())
        })
    }

    /// Every real disabled-capable call site in `source`, as `(line
    /// number, call name, identity)` — `mod tests` and everything after
    /// it cut off first (this tree's one real `#[cfg(test)]` module
    /// always sits at the end; an earlier, item-level `#[cfg(test)]`,
    /// like `dashboard/row.rs`'s own gated `use`, is not this boundary),
    /// whole-line comments dropped next (a mention of one of these names
    /// in prose is not a call).
    ///
    /// Identity: a normalized `ids::` expression found within 10 lines
    /// either side of the call (covers both a trailing argument, the
    /// common case, and a leading `.id(...)` set before `.on_press_maybe`
    /// is chained on, or an id bound to a local a few lines above the
    /// call), or else the nearest enclosing `fn`'s own name when no
    /// `ids::` expression exists nearby at all.
    fn disableable_call_sites_in(source: &str) -> Vec<(usize, &'static str, String)> {
        let live = match source.find("\nmod tests") {
            Some(at) => &source[..at],
            None => source,
        };
        let lines: Vec<&str> = live.lines().collect();
        let mut found = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for name in NAMES {
                if !line.contains(name) {
                    continue;
                }
                // Forward first, nearest line first (the call's own
                // trailing argument, the common shape — a multi-line call
                // can have another control's own `ids::` sibling sitting
                // closer *behind* it than its own argument sits ahead of
                // it, e.g. `freezer.rs`'s `ghost_control_maybe(` for
                // Close with `show_details()`'s own call two lines
                // behind it but `done_close()`'s own argument four lines
                // ahead), only falling back to behind the call (a
                // leading `.id(...)` set before `.on_submit_maybe` is
                // chained on, or an id bound to a local a few lines
                // above) when nothing at all follows.
                let nearby_id = (1..=10)
                    .find_map(|distance| {
                        let j = i.checked_add(distance)?;
                        let candidate = *lines.get(j)?;
                        (!candidate.trim_start().starts_with("//") && candidate.contains("ids::"))
                            .then(|| {
                                normalize_id_expression(candidate.trim().trim_end_matches(','))
                            })
                    })
                    .or_else(|| {
                        (1..=10).find_map(|distance| {
                            let j = i.checked_sub(distance)?;
                            let candidate = lines[j];
                            (!candidate.trim_start().starts_with("//")
                                && candidate.contains("ids::"))
                            .then(|| {
                                normalize_id_expression(candidate.trim().trim_end_matches(','))
                            })
                        })
                    });
                let identity = nearby_id.unwrap_or_else(|| {
                    format!("fn:{}", enclosing_fn_name(&lines, i).unwrap_or_default())
                });
                found.push((i + 1, *name, identity));
            }
        }
        found
    }

    /// RFC-033 Amendment A2/A3, H3: every disabled-capable call site that
    /// is not `reasoned_control_maybe` itself, named by file and
    /// identity, with the category this module's own doc comment
    /// explains. 32 entries today — the 38 real sites the scan finds,
    /// minus the six on `reasoned_control_maybe` directly, which need no
    /// entry (checked by name alone in the test below).
    const ALLOW_LIST: &[(&str, &str, &str)] = &[
        (
            "settings.rs",
            "ids::settings::workspace_rename",
            "exempt-unreachable",
        ),
        (
            "settings.rs",
            "ids::settings::workspace_remove",
            "hand-rolled",
        ),
        (
            "settings.rs",
            "ids::settings::add_workspace",
            "exempt-unreachable",
        ),
        (
            "selection_bar.rs",
            "ids::selection_bar::fetch",
            "hand-rolled",
        ),
        (
            "selection_bar.rs",
            "ids::selection_bar::pull",
            "hand-rolled",
        ),
        ("selection_bar.rs", "ids::selection_bar::tag", "hand-rolled"),
        (
            "selection_bar.rs",
            "ids::selection_bar::switch",
            "hand-rolled",
        ),
        (
            "command_palette.rs",
            "ids::palette::query",
            "exempt-not-visible",
        ),
        ("command_palette.rs", "fn:result_item", "hand-rolled"),
        (
            "shell.rs",
            "fn:icon_control_with_tooltip",
            "exempt-unreachable",
        ),
        ("shell.rs", "fn:header_icon_control", "exempt-unreachable"),
        ("shell.rs", "ids::switcher::delete", "gap-not-in-scope"),
        (
            "add_project_modal.rs",
            "ids::add_project::next",
            "reasoned-via-dialog-footer",
        ),
        (
            "add_project_modal.rs",
            "ids::add_project::add",
            "reasoned-via-dialog-footer",
        ),
        (
            "add_project_modal.rs",
            "ids::add_project::search_add",
            "reasoned-via-dialog-footer",
        ),
        (
            "activity_strip.rs",
            "ids::activity_strip::retry",
            "hand-rolled",
        ),
        (
            "workspace_manager.rs",
            "ids::workspace_manager::confirm",
            "reasoned-via-dialog-footer",
        ),
        (
            "workspace_manager.rs",
            "ids::workspace_manager::confirm_delete",
            "reasoned-via-dialog-footer",
        ),
        ("row.rs", "fn:row_action_control", "exempt-prior-decision"),
        ("toolbar.rs", "fn:select_mode_button", "hand-rolled"),
        ("context_switch.rs", "fn:switch_modal", "hand-rolled"),
        (
            "context_switch.rs",
            "ids::context_switch::confirm",
            "reasoned-via-dialog-footer",
        ),
        (
            "changelog.rs",
            "ids::changelog::generate",
            "reasoned-via-dialog-footer",
        ),
        (
            "changelog.rs",
            "ids::changelog::project_toggle",
            "exempt-self-evident",
        ),
        (
            "smart_pull.rs",
            "ids::smart_pull::review_retry",
            "reasoned-via-dialog-footer",
        ),
        (
            "smart_pull.rs",
            "ids::smart_pull::start",
            "reasoned-via-dialog-footer",
        ),
        (
            "smart_pull.rs",
            "fn:pick_disposition_btn",
            "exempt-self-evident",
        ),
        (
            "conflict.rs",
            "ids::resolve::stop_this_fix",
            "reasoned-via-dialog-footer",
        ),
        (
            "conflict.rs",
            "ids::resolve::done_close",
            "reasoned-via-dialog-footer",
        ),
        (
            "freezer.rs",
            "ids::freezer::check_readiness",
            "reasoned-via-dialog-footer",
        ),
        (
            "freezer.rs",
            "ids::freezer::save",
            "reasoned-via-dialog-footer",
        ),
        (
            "freezer.rs",
            "ids::freezer::done_close",
            "exempt-self-evident",
        ),
    ];

    const RECOGNIZED_CATEGORIES: &[&str] = &[
        "reasoned-via-dialog-footer",
        "hand-rolled",
        "exempt-unreachable",
        "exempt-not-visible",
        "exempt-self-evident",
        "exempt-prior-decision",
        "gap-not-in-scope",
    ];

    /// RFC-033 Amendment A2/A3, H3: every real site, checked individually
    /// — `reasoned_control_maybe` itself needs nothing further; every
    /// other site must appear in [`ALLOW_LIST`] under a category this
    /// module recognizes, matched by its own file and identity, not just
    /// counted.
    ///
    /// The three failure mutations H3 asks to show, each confirmed
    /// directly in a temporary, reverted edit (never committed) — the
    /// count-based guard this replaces could not have caught any of
    /// them, since none of the three changes the total count:
    /// - **an unlisted site** — a real (non-comment, so the scan's own
    ///   whole-line-comment skip does not hide it) `primary_control_
    ///   maybe(` call added to `freezer.rs`, with a fake `ids::freezer::
    ///   fake_unlisted_site()` placed as a trailing same-call comment so
    ///   the scan's own nearest-`ids::` search resolves to it, not added
    ///   to `ALLOW_LIST` — failed here, naming exactly `freezer.rs:
    ///   ids::freezer::fake_unlisted_site`.
    /// - **a stale `ALLOW_LIST` entry** — a bogus entry
    ///   (`settings.rs`/`ids::settings::workspace_remove_renamed`) added
    ///   to `ALLOW_LIST` with no real call site behind it (standing in
    ///   for a site whose identity changed in `view/` without
    ///   `ALLOW_LIST` being updated to match) — failed here, naming the
    ///   orphaned entry and explaining that it no longer matches anything
    ///   the scan finds.
    /// - **an unrecognized category** — a bogus entry with a made-up
    ///   category string (`"hand-wavey-trust-me"`) — failed here before
    ///   even reaching the scan, since `ALLOW_LIST` is only as trustworthy
    ///   as the fixed set of categories it is allowed to cite.
    #[test]
    fn every_disableable_call_site_is_reasoned_or_allow_listed() {
        for &(_, _, category) in ALLOW_LIST {
            assert!(
                RECOGNIZED_CATEGORIES.contains(&category),
                "ALLOW_LIST names a category this guard does not recognize: {category:?}"
            );
        }

        let mut found: Vec<(String, String, usize)> = Vec::new();
        for file in rust_files_under(&view_dir()) {
            let Ok(source) = std::fs::read_to_string(&file) else {
                continue;
            };
            let file_name = file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            for (line, call_name, identity) in disableable_call_sites_in(&source) {
                if call_name == "reasoned_control_maybe(" {
                    continue;
                }
                found.push((file_name.clone(), identity, line));
            }
        }

        let allowed: std::collections::HashSet<(&str, &str)> = ALLOW_LIST
            .iter()
            .map(|&(file, identity, _)| (file, identity))
            .collect();

        let mut extra: Vec<String> = Vec::new();
        for (file, identity, line) in &found {
            if !allowed.contains(&(file.as_str(), identity.as_str())) {
                extra.push(format!(
                    "{file}: {identity} (line {line}) is not in ALLOW_LIST"
                ));
            }
        }

        let found_pairs: std::collections::HashSet<(&str, &str)> = found
            .iter()
            .map(|(file, identity, _)| (file.as_str(), identity.as_str()))
            .collect();
        let mut missing: Vec<String> = Vec::new();
        for &(file, identity, category) in ALLOW_LIST {
            if !found_pairs.contains(&(file, identity)) {
                missing.push(format!(
                    "{file}: {identity} ({category}) is in ALLOW_LIST but the scan no longer \
                     finds an unreasoned call site matching it — either it is now reasoned (drop \
                     the entry) or it moved (update the entry)"
                ));
            }
        }

        assert!(
            extra.is_empty() && missing.is_empty(),
            "reason_or_hidden_guard: ALLOW_LIST and the real source have drifted apart:\n{}",
            extra
                .into_iter()
                .chain(missing)
                .collect::<Vec<_>>()
                .join("\n")
        );
    }

    /// Restated here as a bare count — kept alongside the per-site check
    /// above as a cheap, independent cross-check: 38 real sites, 6 on
    /// `reasoned_control_maybe` directly and 32 in [`ALLOW_LIST`].
    #[test]
    fn disableable_call_site_count_matches_reasoned_plus_allow_listed() {
        let mut total = 0;
        for file in rust_files_under(&view_dir()) {
            let Ok(source) = std::fs::read_to_string(&file) else {
                continue;
            };
            total += disableable_call_sites_in(&source).len();
        }
        assert_eq!(
            total,
            6 + ALLOW_LIST.len(),
            "found {total} real disabled-capable call sites under view/, expected 6 (on \
             reasoned_control_maybe directly) + {} (ALLOW_LIST) — a site was added or removed",
            ALLOW_LIST.len()
        );
    }
}
