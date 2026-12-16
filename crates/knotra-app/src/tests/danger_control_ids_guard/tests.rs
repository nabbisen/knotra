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
