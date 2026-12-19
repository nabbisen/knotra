/// `crates/`, resolved from this crate's own manifest directory — the
/// same resolution `suppressions_guard.rs`'s own `crates_dir()` uses.
fn crates_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// True if `trimmed` (a line with leading whitespace already
/// stripped) is a comment line — `//`, `///`, or `//!`. Mirrors
/// `suppressions_guard.rs`'s own `is_comment_line` exactly.
fn is_comment_line(trimmed: &str) -> bool {
    trimmed.starts_with("//")
}

/// `source` with every comment line replaced by spaces of the same
/// length — preserves byte offsets, so line numbers computed from the
/// result still match the original file. Copied from
/// `suppressions_guard.rs::blank_comment_lines`.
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

/// The one call `clippy.toml`'s `disallowed-methods` already permits
/// (RFC-068 D1): `host_command`'s own construction, path relative to
/// `crates/`.
const SANCTIONED: &str = "knotra-vcs/src/process.rs";

/// The two crate-root integration-test files that used to carry this
/// exemption (`knotra-vcs/tests/git_integration.rs` and its Task 153
/// split-off sibling) sit under a directory literally named `tests`,
/// so the shared `implementation_source_files` rule (Task 154 §4)
/// never scans them at all — this list is empty, not because the old
/// exemption was wrong, but because the files it named were never
/// reachable under the new rule in the first place.
const ALSO_ALLOWED: &[&str] = &[];

#[test]
fn command_new_appears_only_where_sanctioned() {
    let dir = crates_dir();
    let files = crate::tests::source_files::implementation_source_files(&dir);
    assert!(
        files.len() > 90,
        "found only {} .rs files under {} -- path resolution is \
         broken (expected 90+ across all three crates), not that \
         nothing needed checking",
        files.len(),
        dir.display()
    );

    let mut violations: Vec<String> = Vec::new();
    for file in &files {
        let Ok(source) = std::fs::read_to_string(file) else {
            continue;
        };
        let clean = blank_comment_lines(&source);
        if !clean.contains("Command::new") {
            continue;
        }

        let rel = file
            .strip_prefix(&dir)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        if rel == SANCTIONED || ALSO_ALLOWED.contains(&rel.as_str()) {
            continue;
        }

        for (i, line) in clean.lines().enumerate() {
            if line.contains("Command::new") {
                violations.push(format!("{rel}:{}", i + 1));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "`Command::new` found outside `knotra_vcs::process::host_command` (RFC-068 D1) \
         and its already-exempted callers -- a Flatpak build must run the user's own \
         git/jj/tools, which only `host_command` arranges; clippy's own `disallowed-methods` \
         lint cannot see code gated behind a `#[cfg(...)]` for a platform CI does not lint \
         on, which is why this guard exists and clippy alone is not enough:\n{violations:#?}"
    );
}
