//! Tests on the parent module's §1 (signs) and §2 (indents) checks —
//! RFC-089 D6/D7.

use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// RFC-089 D6's own table of typed signs in view code — see the module
/// doc comment on why this is a fixed list, not a Unicode-category
/// classifier. RFC-089 Amendment A1 §2: `✗`, `✔`, `↩` and `●` added — a
/// typed `✗` passed unnoticed until this list named it.
const SIGN_GLYPHS: [char; 12] = ['⚡', '⎇', '⊞', '✓', '○', '⚠', '☑', '☐', '✗', '✔', '↩', '●'];

/// RFC-089 D6/D7: text, not signs — never flagged by [`SIGN_GLYPHS`], and
/// asserted below to never overlap it.
const EXEMPT_PUNCTUATION: [char; 4] = ['·', '…', '—', '→'];

/// RFC-089 D7's named exception: the Copy log (`history.rs`'s
/// `export_text`, and `summarise_status`, which the module doc comment on
/// `StatusSummary` ties to it as "the `glyph` field it reads").
const EXEMPT_FUNCTIONS: [&str; 2] = ["export_text", "summarise_status"];

/// Every file Git tracks under `dir` — scoped per call site (the view
/// code of one crate at a time), unlike `record_reference_guard`'s
/// repository-wide [`tracked_files`]. Panics if Git fails, so a test
/// calling this fails outright rather than silently checking nothing.
fn tracked_files_under(dir: &Path) -> Vec<PathBuf> {
    let root = repo_root();
    let output = knotra_vcs::process::host_command("git", Some(&root))
        .args(["ls-files", "-z", "--", dir.to_str().expect("utf-8 path")])
        .output()
        .unwrap_or_else(|e| panic!("git ls-files failed to start: {e}"));
    assert!(
        output.status.success(),
        "git ls-files exited with {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout)
        .unwrap_or_else(|e| panic!("git ls-files printed non-UTF-8 output: {e}"));
    stdout
        .split('\0')
        .filter(|entry| !entry.is_empty())
        .map(|relative| root.join(relative))
        .collect()
}

/// The view code in scope: every tracked `.rs` file under
/// `knotra-app/src/view/` and `knotra-ui/src/widget/`, production files
/// only — the same implementation/test split `test_layout_guard.rs`
/// already draws (not a `tests.rs` file, and not under a `tests/`
/// directory).
fn files_in_scope() -> Vec<PathBuf> {
    let root = repo_root();
    let mut files = tracked_files_under(&root.join("crates/knotra-app/src/view"));
    files.extend(tracked_files_under(
        &root.join("crates/knotra-ui/src/widget"),
    ));
    let files: Vec<PathBuf> = files
        .into_iter()
        .filter(|f| f.extension().is_some_and(|e| e == "rs"))
        .filter(|f| f.file_name().is_some_and(|n| n != "tests.rs"))
        .filter(|f| !f.components().any(|c| c.as_os_str() == "tests"))
        .collect();
    assert!(
        !files.is_empty(),
        "git ls-files returned no in-scope file under view/ or widget/ -- the scope looks wrong"
    );
    files
}

fn is_comment_line(line: &str) -> bool {
    line.trim_start().starts_with("//")
}

/// 1-indexed `[start, end]` line ranges of every [`EXEMPT_FUNCTIONS`] body
/// in `source` — a column-0 `fn <name>` signature line through its own
/// matching column-0 closing brace. Deliberately simple rather than a
/// real brace counter (which a `format!("{}")` string literal would
/// mislead): both exempt functions are top-level, column-0 functions in
/// this codebase today, so their own closing `}` is reliably the next
/// column-0 `}` line after the signature.
fn exempt_ranges(source: &str) -> Vec<(usize, usize)> {
    let lines: Vec<&str> = source.lines().collect();
    let mut ranges = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.starts_with("//") || !line.starts_with("fn ") && !line.starts_with("pub fn ") {
            continue;
        }
        let is_exempt = EXEMPT_FUNCTIONS.iter().any(|name| {
            let after_fn = line.split("fn ").nth(1).unwrap_or("");
            after_fn
                .strip_prefix(name)
                .is_some_and(|rest| rest.starts_with('(') || rest.starts_with(['<', ' ']))
        });
        if !is_exempt {
            continue;
        }
        let end = lines[i + 1..]
            .iter()
            .position(|l| *l == "}")
            .map_or(lines.len() - 1, |offset| i + 1 + offset);
        ranges.push((i + 1, end + 1));
    }
    ranges
}

fn in_any_range(line_no: usize, ranges: &[(usize, usize)]) -> bool {
    ranges
        .iter()
        .any(|(start, end)| line_no >= *start && line_no <= *end)
}

/// Every `"..."` string literal's content on `line`, in source order --
/// the same simple per-line extraction `record_reference_guard` uses,
/// sufficient for this codebase's style (no raw strings, no literal
/// spanning more than one line, in the files this guard scans).
fn string_literals_on(line: &str) -> Vec<String> {
    let mut literals = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'"' {
            i += 1;
            continue;
        }
        let start = i + 1;
        let mut j = start;
        while j < bytes.len() {
            if bytes[j] == b'\\' {
                j += 2;
                continue;
            }
            if bytes[j] == b'"' {
                break;
            }
            j += 1;
        }
        if j <= bytes.len() {
            let end = j.min(bytes.len());
            literals.push(line[start..end].to_string());
        }
        i = j + 1;
    }
    literals
}

/// §1: every [`SIGN_GLYPHS`] character found inside a string literal, on
/// a non-comment line, outside every [`exempt_ranges`] range — as
/// `(1-indexed line, glyph, the literal it was found in)`.
fn sign_violations_in(source: &str) -> Vec<(usize, char, String)> {
    let ranges = exempt_ranges(source);
    let mut hits = Vec::new();
    for (i, line) in source.lines().enumerate() {
        let line_no = i + 1;
        if is_comment_line(line) || in_any_range(line_no, &ranges) {
            continue;
        }
        for literal in string_literals_on(line) {
            for glyph in SIGN_GLYPHS {
                if literal.contains(glyph) {
                    hits.push((line_no, glyph, literal.clone()));
                }
            }
        }
    }
    hits
}

/// §2: every string literal starting with two or more ASCII spaces, on a
/// non-comment line, outside every [`exempt_ranges`] range — as
/// `(1-indexed line, the literal)`.
fn indent_violations_in(source: &str) -> Vec<(usize, String)> {
    let ranges = exempt_ranges(source);
    let mut hits = Vec::new();
    for (i, line) in source.lines().enumerate() {
        let line_no = i + 1;
        if is_comment_line(line) || in_any_range(line_no, &ranges) {
            continue;
        }
        for literal in string_literals_on(line) {
            if literal.starts_with("  ") {
                hits.push((line_no, literal.clone()));
            }
        }
    }
    hits
}

#[test]
fn exempt_punctuation_never_overlaps_sign_glyphs() {
    for p in EXEMPT_PUNCTUATION {
        assert!(
            !SIGN_GLYPHS.contains(&p),
            "{p:?} is both a listed sign and a listed exemption"
        );
    }
}

#[test]
fn no_view_or_widget_file_has_a_typed_sign() {
    let mut all_hits = Vec::new();
    for path in files_in_scope() {
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("could not read {}: {e}", path.display()));
        for (line, glyph, literal) in sign_violations_in(&source) {
            all_hits.push(format!(
                "{}:{line}: {glyph:?} in {literal:?}",
                path.display()
            ));
        }
    }
    assert!(
        all_hits.is_empty(),
        "typed sign(s) found in view/widget code, outside the Copy log exception:\n{}",
        all_hits.join("\n")
    );
}

#[test]
fn no_view_or_widget_file_has_a_two_space_indent_in_a_string_literal() {
    let mut all_hits = Vec::new();
    for path in files_in_scope() {
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("could not read {}: {e}", path.display()));
        for (line, literal) in indent_violations_in(&source) {
            all_hits.push(format!("{}:{line}: {literal:?}", path.display()));
        }
    }
    assert!(
        all_hits.is_empty(),
        "a two-or-more-space-indented string literal found in view/widget code, outside the \
         Copy log exception:\n{}",
        all_hits.join("\n")
    );
}

/// **Seen failing first**, against a planted typed sign, proving §1 is
/// actually enforced and not vacuously empty.
#[test]
fn the_sign_check_fails_on_a_planted_violation() {
    let fixture = "fn view() -> Element {\n    text(\"⚡ fast\")\n}\n";
    let hits = sign_violations_in(fixture);
    assert_eq!(hits, vec![(2, '⚡', "⚡ fast".to_owned())]);
}

/// **Seen failing first**, against a planted two-space indent, proving §2
/// is actually enforced and not vacuously empty.
#[test]
fn the_indent_check_fails_on_a_planted_violation() {
    let fixture = "fn view() -> Element {\n    text(\"  two spaces\")\n}\n";
    let hits = indent_violations_in(fixture);
    assert_eq!(hits, vec![(2, "  two spaces".to_owned())]);
}

/// The Copy log exception actually exempts, rather than the two checks
/// above only ever passing because no fixture reaches it.
#[test]
fn the_copy_log_exception_exempts_both_checks() {
    let fixture = "fn export_text(result: &OperationResult) -> String {\n    \
                   format!(\"  {}\", \"⚡\")\n}\n";
    assert_eq!(sign_violations_in(fixture), Vec::new());
    assert_eq!(indent_violations_in(fixture), Vec::new());
}

/// If either exempted name is ever renamed or removed from view/widget
/// code, this guard's exemption silently stops reaching it — surfacing
/// that immediately (as a failure here) rather than as a confusing
/// failure in the two checks above.
#[test]
fn every_exempt_function_name_is_still_found_in_scope() {
    let files = files_in_scope();
    for name in EXEMPT_FUNCTIONS {
        let found = files.iter().any(|path| {
            std::fs::read_to_string(path).is_ok_and(|source| {
                source.lines().any(|line| {
                    line.starts_with(&format!("fn {name}("))
                        || line.starts_with(&format!("pub fn {name}("))
                })
            })
        });
        assert!(found, "{name} not found as a column-0 fn in scope");
    }
}
