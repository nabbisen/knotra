/// Recursively collect every `.rs` file under `dir` — copied from
/// `dead_code_guard.rs` rather than shared, matching that file's own
/// precedent of a small hand-rolled walk over adding a dependency for a
/// test-only scan of a few dozen files.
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

/// `crates/knotra-app/src/view`, resolved from this crate's own manifest
/// directory — RFC-048's scope is `view/` specifically (`main.rs`,
/// `state.rs`, `app/`, etc. are not UI text).
fn view_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/view")
}

/// `crates/knotra-app/src/app` — Task 102's second scan root. A sibling
/// of `view/`, not a subdirectory of it, so no overlap with the scan
/// above.
fn app_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app")
}

/// This file's own doc comment contains the literal patterns it scans
/// for (`text("` and `text(format!("`), inside backtick-quoted prose
/// describing them — scanning `text_outside_catalog_guard.rs` itself
/// would find those, not real call sites. Same reasoning
/// `dead_code_guard.rs` and `i18n.rs`'s guards use to exclude
/// themselves; this file lives outside `view/` so it is never actually
/// walked by `view_dir()`, but the exclusion is kept for the same
/// defensive reason those files keep theirs even where it is currently
/// redundant.
fn is_scan_target(path: &std::path::Path) -> bool {
    !path.ends_with("text_outside_catalog_guard.rs")
}

/// Counts occurrences of `pattern` (`text("` or `text(format!("`) whose
/// next character is an alphabetic letter — the leading-letter test R8
/// and this guard's own doc comment describe. A glyph (`✕`, `✓`, `✗`,
/// `—`), a digit, or punctuation right after the opening quote is not
/// counted, on purpose (see the module doc comment's "what this cannot
/// see" list).
fn count_letter_led_text_calls(source: &str, pattern: &str) -> usize {
    let mut count = 0;
    let mut rest = source;
    while let Some(pos) = rest.find(pattern) {
        let after = &rest[pos + pattern.len()..];
        if after.chars().next().is_some_and(char::is_alphabetic) {
            count += 1;
        }
        rest = after;
    }
    count
}

fn count_in_file(source: &str) -> usize {
    count_letter_led_text_calls(source, "text(\"")
        + count_letter_led_text_calls(source, "text(format!(\"")
}

/// Task 102: `rfd`'s user-visible setters, under `app/` — a dialog
/// title, description, or filter name the user sees, same leading-letter
/// rule as `count_in_file` above.
fn count_rfd_setter_literals(source: &str) -> usize {
    count_letter_led_text_calls(source, "set_title(\"")
        + count_letter_led_text_calls(source, "set_description(\"")
        + count_letter_led_text_calls(source, "add_filter(\"")
}

/// The exact, justified set of letter-led `text("…")` /
/// `text(format!("…"))` literals under `view/` that do not route
/// through the catalog.
///
/// - `overlays/conflict.rs`, 2 — `command:`/`error:` prefixes on raw
///   tool output, RFC-038 A1's "export text is English by design"
///   category, not first-level UI wording. Predates RFC-048, one of the
///   RFC's own named exceptions.
///
///   `stdout:`/`stderr:` (same justification, unchanged) moved out of
///   this count under RFC-073 handoff Amendment A3 §3: both are now
///   `label` arguments to `labelled_lines(tokens, label, content)`
///   (multi-line output needs every line indented under the first, not
///   only the whole string's start), so the literal is
///   `labelled_lines(tokens, "stdout: ", …)`, not `text("stdout: …")` /
///   `text(format!("stdout: …"))` — outside this guard's syntactic
///   pattern, not outside its justification.
///
/// `settings.rs`'s own former entry (**2** — `text("English")` and
/// `text("日本語")`, the language switcher's two buttons) is gone, not
/// renamed: RFC-070 Amendment A1 replaced both buttons with one
/// `select`, whose options are now `(Locale, String)` pairs built from
/// plain `"English".to_owned()` / `"日本語".to_owned()` string
/// literals — still unconditional endonyms, same justification as
/// before, just no longer literal arguments to a `text(...)` call this
/// guard's own pattern matches (`select::pick_list` builds its own
/// `Text` internally, from the label it is handed). The exemption these
/// two strings needed moved with them, in spirit; this guard simply has
/// nothing left to scan for in `settings.rs`, which is why it is absent
/// below rather than pinned at 0 the way every *other* unlisted file
/// implicitly is.
///
/// Every other file must be zero. Adding a new letter-led literal here
/// means adding it to this list with the same per-item justification
/// its neighbours carry — never silently, and never a blanket
/// exception for a whole file.
const EXPECTED: &[(&str, usize)] = &[("overlays/conflict.rs", 2)];

#[test]
fn user_facing_text_under_view_routes_through_the_catalog() {
    let dir = view_dir();
    let files = rust_files_under(&dir);
    assert!(
        files.len() > 15,
        "found only {} .rs files under {} -- path resolution is \
         broken (expected 20+), not that nothing needed checking",
        files.len(),
        dir.display()
    );

    let mut actual: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for file in files.iter().filter(|f| is_scan_target(f)) {
        let Ok(source) = std::fs::read_to_string(file) else {
            continue;
        };
        let n = count_in_file(&source);
        if n > 0 {
            let rel = file
                .strip_prefix(&dir)
                .unwrap_or(file)
                .to_string_lossy()
                .replace('\\', "/");
            actual.insert(rel, n);
        }
    }

    let expected: std::collections::BTreeMap<String, usize> = EXPECTED
        .iter()
        .map(|(path, n)| ((*path).to_owned(), *n))
        .collect();

    assert_eq!(
        actual, expected,
        "letter-led text(\"...\") / text(format!(\"...\")) literals under \
         crates/knotra-app/src/view/ changed. If you added a new one, \
         route it through state.t() and a catalog key instead (RFC-048) \
         -- or, if it is genuinely not translatable (a raw-output prefix, \
         a language naming itself), add it to this file's EXPECTED list \
         with the same per-item justification its neighbours carry. If \
         you removed one, remove its entry from EXPECTED too.\n\
         actual:   {actual:?}\n\
         expected: {expected:?}"
    );
}

/// Task 102: no letter-led `set_title("…")` / `set_description("…")` /
/// `add_filter("…")` literal under `app/` — every one of `rfd`'s
/// user-visible setters must route through `state.t()` and a catalog
/// key, the same rule `user_facing_text_under_view_routes_through_the_catalog`
/// enforces for `text(...)` under `view/`. Empty: no current call site
/// is allowed to carry one.
const APP_EXPECTED: &[(&str, usize)] = &[];

#[test]
fn rfd_dialog_text_under_app_routes_through_the_catalog() {
    let dir = app_dir();
    let files = rust_files_under(&dir);
    assert!(
        files.len() > 5,
        "found only {} .rs files under {} -- path resolution is \
         broken, not that nothing needed checking",
        files.len(),
        dir.display()
    );

    let mut actual: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for file in &files {
        let Ok(source) = std::fs::read_to_string(file) else {
            continue;
        };
        let n = count_rfd_setter_literals(&source);
        if n > 0 {
            let rel = file
                .strip_prefix(&dir)
                .unwrap_or(file)
                .to_string_lossy()
                .replace('\\', "/");
            actual.insert(rel, n);
        }
    }

    let expected: std::collections::BTreeMap<String, usize> = APP_EXPECTED
        .iter()
        .map(|(path, n)| ((*path).to_owned(), *n))
        .collect();

    assert_eq!(
        actual, expected,
        "letter-led set_title(\"...\") / set_description(\"...\") / \
         add_filter(\"...\") literals under crates/knotra-app/src/app/ \
         changed. Route it through state.t() and a catalog key instead \
         (Task 102).\n\
         actual:   {actual:?}\n\
         expected: {expected:?}"
    );
}
