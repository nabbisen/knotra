//! Task 144 §4: a guard so the class of defect §3 fixed cannot come back
//! — a `format!` in `knotra-app` (not tests) that joins a `t(` result with
//! anything but a named placeholder and an allow-listed separator.
//!
//! **Text-scanning, not a real parser** — the same tradeoff every guard in
//! this project accepts (`process_command_guard.rs`, `suppressions_guard.rs`,
//! `i18n.rs`'s own guards). Comment lines are blanked before the scan, the
//! same way `process_command_guard.rs` does, so this file's own prose does
//! not count as a hit.
//!
//! **What this guard cannot see:**
//!
//! - **A file whose own test module is not the single trailing `mod tests {`
//!   this project's files universally end with** — the scan truncates each
//!   file at that marker (so a test asserting a whole sentence with
//!   `format!` + `.t(` is never itself a false positive), and a production
//!   `format!` placed *after* that marker would be invisible. No file in
//!   this crate does that today.
//! - **`concat!`/`push_str`** — the task names these for §2's enumeration,
//!   but every real site this crate's own probe found was a `format!`; this
//!   guard, like the task's own §4 wording, scans only `format!`.
//! - **A `.t(` call reached through a variable rather than written inline**
//!   inside the `format!` call itself — the same blind spot
//!   `text_outside_catalog_guard.rs` already documents for its own scan.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests {
    /// Recursively collect every `.rs` file under `dir` — copied from
    /// `process_command_guard.rs` rather than shared, matching this
    /// project's established precedent of a small hand-rolled walk per
    /// guard.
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

    /// `crates/knotra-app/src`, resolved from this crate's own manifest
    /// directory.
    fn src_dir() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
    }

    /// Excluded by filename: `tests.rs` (the shared dispatch-test file, out
    /// of scope by the task's own "not tests" wording), every `*_guard.rs`
    /// (including this one — its own prose names the exact separators and
    /// `.t(`/`format!` patterns this scan looks for, which would otherwise
    /// count as hits the same way `process_command_guard.rs` self-excludes
    /// for `Command::new`).
    fn is_scan_target(path: &std::path::Path) -> bool {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        name != "tests.rs" && !name.ends_with("_guard.rs")
    }

    /// True if `trimmed` (a line with leading whitespace already stripped)
    /// is a comment line — `//`, `///`, or `//!`. Mirrors
    /// `process_command_guard.rs`'s own `is_comment_line` exactly.
    fn is_comment_line(trimmed: &str) -> bool {
        trimmed.starts_with("//")
    }

    /// `source` with every comment line replaced by spaces of the same
    /// length — preserves byte offsets, so line numbers computed from the
    /// result still match the original file. Copied from
    /// `process_command_guard.rs::blank_comment_lines`.
    fn blank_comment_lines(source: &str) -> String {
        source
            .lines()
            .map(|line| {
                if is_comment_line(line.trim_start()) {
                    " ".repeat(line.len())
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Every file in this crate ends its own test module, if it has one,
    /// with a single trailing `mod tests {` at column 0 (confirmed by
    /// grepping every file under `crates/knotra-app/src` before writing
    /// this guard — none vary the name or interleave production code after
    /// it). Truncating there keeps every test's own `format!`/`.t(` calls
    /// (written to assert a whole sentence, not to join one) out of scope,
    /// without needing to parse `#[cfg(test)]` generally — `main.rs`,
    /// `app.rs` and `overlays/mod.rs` all use that attribute for unrelated,
    /// single-line re-exports and would be wrongly truncated by a scan for
    /// the bare attribute alone.
    fn truncate_before_test_module(source: &str) -> &str {
        match source.find("\nmod tests {") {
            Some(at) => &source[..at],
            None => source,
        }
    }

    /// Byte offset of `needle`'s first occurrence at or after `from`,
    /// honouring escaped quotes — used to find a string literal's closing
    /// `"` without stopping at an escaped one inside it.
    fn find_unescaped_quote(s: &str, from: usize) -> Option<usize> {
        let bytes = s.as_bytes();
        let mut i = from;
        while i < bytes.len() {
            match bytes[i] {
                b'\\' => i += 2, // skip the escaped character too
                b'"' => return Some(i),
                _ => i += 1,
            }
        }
        None
    }

    /// The byte offset one past `open_paren`'s matching close paren,
    /// tracking nesting depth and skipping over string-literal contents
    /// (so a `)` or `(` inside a quoted argument never miscounts).
    fn matching_close_paren(s: &str, open_paren: usize) -> Option<usize> {
        let bytes = s.as_bytes();
        let mut depth = 0i32;
        let mut i = open_paren;
        while i < bytes.len() {
            match bytes[i] {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i + 1);
                    }
                }
                b'"' => {
                    i = find_unescaped_quote(s, i + 1)?;
                }
                _ => {}
            }
            i += 1;
        }
        None
    }

    /// The first string literal's own contents (unescaped) starting at or
    /// after `from` — `format!`'s own template argument, always its first.
    fn first_string_literal(s: &str, from: usize) -> Option<&str> {
        let open = s[from..].find('"')? + from;
        let close = find_unescaped_quote(s, open + 1)?;
        Some(&s[open + 1..close])
    }

    /// `template` with every `{...}` placeholder removed, returned as the
    /// literal text runs around and between them — `"{}: {}"` becomes
    /// `["", ": ", ""]`, `"{n} done. {m} skipped."` becomes
    /// `["", " done. ", " skipped."]`. Each run is what a reader actually
    /// sees stitched between two filled-in values (or before the first /
    /// after the last), which is exactly what the allow-list judges.
    fn literal_gaps(template: &str) -> Vec<&str> {
        let mut gaps = Vec::new();
        let mut rest = template;
        loop {
            match rest.find('{') {
                Some(open) => {
                    gaps.push(&rest[..open]);
                    match rest[open..].find('}') {
                        Some(close) => rest = &rest[open + close + 1..],
                        None => break, // malformed; let the compiler catch it
                    }
                }
                None => {
                    gaps.push(rest);
                    break;
                }
            }
        }
        gaps
    }

    /// Separators a sentence template may use between two filled-in
    /// values, each with the one reason it is allowed — kept short on
    /// purpose (the task's own words: "a shorter list is better").
    ///
    /// - `": "` — a `label: value` line (`history.unreadable_count`,
    ///   `workspace.delete.body`'s own confirm/cancel reasons).
    /// - `" — "` — a title bar's `"{screen} — {detail}"` join
    ///   (`overlays/conflict.rs`'s `plain.resolve.title` dialog header).
    /// - `" · "` — a multi-segment status line, one independently-complete
    ///   `{n} <word>` template per segment (`changelog_summary_text`,
    ///   `plan_summary_segments`).
    const ALLOWED_SEPARATORS: &[&str] = &[": ", " — ", " · "];

    /// Templates §2 opened and judged to stay, each a `(file, template)`
    /// pair — every one joins a catalog label with a *dynamic* value
    /// (an OS error, a user-configured tool name, a VCS's own raw text,
    /// a free-form project-name list) that cannot be folded into a static
    /// catalog template, or is a `label value` line whose label already
    /// supplies its own `:`/`：` and is simply followed by a count or a
    /// value with a bare space rather than `": "`. Kept as a short,
    /// reasoned list rather than widening `ALLOWED_SEPARATORS` itself,
    /// which would also accept a bare space between two *catalog*
    /// strings — the actual defect class this guard exists to catch.
    const ALLOWED_TEMPLATES: &[(&str, &str, &str)] = &[
        (
            "view/overlays/conflict.rs",
            "{} `jj resolve {file_path}`",
            "a literal `jj resolve <path>` command the user must be able to copy-paste \
             verbatim — Task 144 §2 names this exact site to keep as-is",
        ),
        (
            "view/overlays/freezer.rs",
            "{} {n}",
            "`plain.release.note_untracked` already ends in ':'; joined with its own \
             count, not another catalog string",
        ),
        (
            "view/overlays/changelog.rs",
            "{} {}",
            "`plain.changelog.no_change_projects` already ends in ':'; joined with a \
             raw, comma-joined project-name list, not another catalog string",
        ),
        (
            "view/detail_panel.rs",
            "{} {}",
            "`detail.commits_error` already ends in ':'; joined with the VCS's own raw \
             error text, which the catalog cannot pre-translate",
        ),
        (
            "view/selection_bar.rs",
            "{}: {n} {}",
            "`hidden_count_line`: `plain.selection.hidden_label` ends in ':'; the second \
             gap joins the count with `hidden_suffix` by a bare space -- pre-existing, \
             reads as one sentence in both languages, and already has its own whole-\
             string test (`selection_bar::tests::hidden_count_line_is_exact_in_both_\
             languages`); not named by Review 347 W4 or this task's own enumeration",
        ),
        (
            "view/selection_bar.rs",
            "✓ {n} {}",
            "`selected_count_line`: a checkmark-prefixed count label, one space each \
             side of the number (RFC-073 A8 handoff §1 W9, Amendment A3 §1) — the \
             same shape `hidden_count_line` above already has; already covered by \
             its own render test",
        ),
        (
            "view/history.rs",
            "{} {}",
            "`history.project_count_label` already ends in ':'; joined with a raw count",
        ),
        (
            "app/misc.rs",
            "{} {} {:?}",
            "`plain.activity.launched` already ends in ':'; joined with the user's own \
             configured tool name and file path, both dynamic",
        ),
        (
            "app/misc.rs",
            "{} {}: {e}",
            "`tool.launch_failed` names an arbitrary user-configured tool, unknown at \
             catalog-authoring time, followed by the OS's own raw error text",
        ),
        (
            "app/shared.rs",
            "{} {error}",
            "`settings.save_error` already ends in ':'; joined with the OS's own raw \
             error text -- RFC-079 D2 unified the two `persist_config` functions \
             `app/misc.rs` and `app/workspace.rs` each kept into this one, moving \
             this template with it",
        ),
        (
            "app/workspace.rs",
            "{} {e}",
            "`workspace.error.save_failed`/`delete_failed`, each followed by the OS's \
             own raw error text -- technical detail the catalog cannot pre-translate, \
             the same class `conflict.rs`'s `command:`/`error:` lines are",
        ),
    ];

    /// `line_number` of `at` (a byte offset) in `source` — 1-indexed, the
    /// same convention every guard in this project reports violations in.
    fn line_number(source: &str, at: usize) -> usize {
        source[..at].matches('\n').count() + 1
    }

    #[test]
    fn no_format_joins_a_catalog_string_with_anything_but_a_placeholder_and_an_allowed_separator() {
        let dir = src_dir();
        let files = rust_files_under(&dir);
        assert!(
            files.len() > 80,
            "found only {} .rs files under {} -- path resolution is broken \
             (expected 80+ under knotra-app/src alone), not that nothing \
             needed checking",
            files.len(),
            dir.display()
        );

        let mut violations: Vec<String> = Vec::new();
        let mut allowed_template_used = vec![false; ALLOWED_TEMPLATES.len()];
        for file in files.iter().filter(|f| is_scan_target(f)) {
            let Ok(source) = std::fs::read_to_string(file) else {
                continue;
            };
            let clean = blank_comment_lines(&source);
            let clean = truncate_before_test_module(&clean);

            let rel = file
                .strip_prefix(&dir)
                .unwrap_or(file)
                .to_string_lossy()
                .replace('\\', "/");

            let mut from = 0;
            while let Some(found) = clean[from..].find("format!(") {
                let open_paren = from + found + "format!".len();
                let Some(close) = matching_close_paren(clean, open_paren) else {
                    break;
                };
                let call = &clean[open_paren..close];
                from = close;

                if !call.contains(".t(") {
                    continue;
                }
                let Some(template) = first_string_literal(call, 0) else {
                    continue;
                };
                if let Some(idx) = ALLOWED_TEMPLATES
                    .iter()
                    .position(|&(f, t, _)| f == rel && t == template)
                {
                    allowed_template_used[idx] = true;
                    continue;
                }
                for gap in literal_gaps(template) {
                    if gap.is_empty() || ALLOWED_SEPARATORS.contains(&gap) {
                        continue;
                    }
                    violations.push(format!(
                        "{rel}:{} -- template {template:?} joins `.t(...)` with {gap:?}, \
                         not a placeholder or an allowed separator ({ALLOWED_SEPARATORS:?})",
                        line_number(&source, open_paren),
                    ));
                    break;
                }
            }
        }

        assert!(
            violations.is_empty(),
            "a `format!` joins a catalog string with literal text outside the allow-list \
             (Task 144 §4) -- each sentence belongs in the catalog as one whole template per \
             language, not assembled here:\n{violations:#?}"
        );

        let stale: Vec<_> = ALLOWED_TEMPLATES
            .iter()
            .zip(&allowed_template_used)
            .filter(|&(_, &used)| !used)
            .map(|(&(f, t, _), _)| format!("{f}: {t:?}"))
            .collect();
        assert!(
            stale.is_empty(),
            "these ALLOWED_TEMPLATES entries matched nothing -- the code they excused has \
             changed or moved, so the exception should be re-judged or removed (\"a shorter \
             list is better\"):\n{stale:#?}"
        );
    }

    /// Task 145 §4: currently empty -- no non-test `.join(...)` site needs
    /// an exception (`changelog.rs`'s own `" · "` multi-segment join,
    /// `changelog_summary_text`, never reaches this list at all: its
    /// literal contains none of `,`, `、` or `;`, so the scan below never
    /// flags it in the first place). Kept, empty, for the next site that
    /// does need one -- matching `ALLOWED_TEMPLATES`'s own shape above.
    const ALLOWED_JOIN_LITERALS: &[(&str, &str, &str)] = &[];

    /// Task 145 §4: a `.join("…")` in `knotra-app` (not tests) whose
    /// literal contains `,`, `、` or `;` joins a *displayed list* with a
    /// separator pinned to one language -- the exact defect `activity_
    /// strip.rs:132`, `freezer.rs`'s impact line, and `changelog.rs:360`
    /// had before this task (`segments.join(", ")`, reading as an English
    /// comma even in the Japanese strip). `join_list` (`placeholders.rs`)
    /// is the one route around this: its own `.join(separator)` takes
    /// `separator` as a variable, never a literal, so it is invisible to
    /// this same scan -- a future call site must route through it (or earn
    /// its own allow-list entry with a reason) rather than writing a new
    /// literal separator.
    ///
    /// RFC-079 Amendment A1 (F3) extends the same scan to a bare `.join("
    /// ")`: `view::startup_banner`'s own `sentences.join(" ")` joined two
    /// whole catalog *sentences* (not list items) with a literal space,
    /// wrong in Japanese ("…変更していません。 いま変更した…"), and this
    /// scan missed it since a plain space is none of `,`, `、` or `;`.
    /// Removed in that amendment's commit; this extension is the guard
    /// that keeps it from coming back.
    #[test]
    fn no_join_separates_a_displayed_list_with_a_literal_outside_the_catalog() {
        let dir = src_dir();
        let files = rust_files_under(&dir);
        assert!(
            files.len() > 80,
            "found only {} .rs files under {} -- path resolution is broken",
            files.len(),
            dir.display()
        );

        let mut violations: Vec<String> = Vec::new();
        let mut allowed_used = vec![false; ALLOWED_JOIN_LITERALS.len()];
        for file in files.iter().filter(|f| is_scan_target(f)) {
            let Ok(source) = std::fs::read_to_string(file) else {
                continue;
            };
            let clean = blank_comment_lines(&source);
            let clean = truncate_before_test_module(&clean);

            let rel = file
                .strip_prefix(&dir)
                .unwrap_or(file)
                .to_string_lossy()
                .replace('\\', "/");

            let mut from = 0;
            while let Some(found) = clean[from..].find(".join(") {
                let open_paren = from + found + ".join".len();
                let Some(close) = matching_close_paren(clean, open_paren) else {
                    break;
                };
                let call = &clean[open_paren..close];
                from = close;

                // A `.join(separator)` call with no string literal at all
                // (e.g. `join_list`'s own body) is not this defect -- it
                // cannot have pinned a literal separator in the first place.
                let Some(literal) = first_string_literal(call, 0) else {
                    continue;
                };
                // RFC-079 Amendment A1 (F3): a bare `" "` is banned too --
                // the startup banner's own `sentences.join(" ")` joined
                // two whole catalog *sentences*, not list items, and the
                // guard above missed it since a plain space is none of
                // ',', '、' or ';'. Checked as its own case (`==`, not
                // `.contains`) so an ordinary space-separated phrase built
                // from one template and named placeholders -- most of
                // this crate's own `format!` calls -- is not implicated.
                let is_list_separator_literal =
                    literal.contains(',') || literal.contains('、') || literal.contains(';');
                let is_bare_space_literal = literal == " ";
                if !is_list_separator_literal && !is_bare_space_literal {
                    continue;
                }

                if let Some(idx) = ALLOWED_JOIN_LITERALS
                    .iter()
                    .position(|&(f, l, _)| f == rel && l == literal)
                {
                    allowed_used[idx] = true;
                    continue;
                }

                let reason = if is_bare_space_literal {
                    "a bare \" \" between catalog sentences (Task 144's own rule: one whole \
                     template per sentence)"
                } else {
                    "a literal containing ',', '、' or ';', not the catalog's own \
                     `plain.list_separator` (via `placeholders::join_list`)"
                };
                violations.push(format!(
                    "{rel}:{} -- .join({literal:?}) separates catalog text with {reason}",
                    line_number(&source, open_paren),
                ));
            }
        }

        assert!(
            violations.is_empty(),
            "a `.join(...)` separates a displayed list with a literal pinned to one \
             language (Task 145 §4) -- route it through `placeholders::join_list` \
             instead:\n{violations:#?}"
        );

        let stale: Vec<_> = ALLOWED_JOIN_LITERALS
            .iter()
            .zip(&allowed_used)
            .filter(|&(_, &used)| !used)
            .map(|(&(f, l, _), _)| format!("{f}: {l:?}"))
            .collect();
        assert!(
            stale.is_empty(),
            "these ALLOWED_JOIN_LITERALS entries matched nothing -- the code they excused \
             has changed or moved, so the exception should be re-judged or removed:\n{stale:#?}"
        );
    }
}
