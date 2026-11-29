//! RFC-076 stage 2 §0 (Review 332 §1): a lint that runs on only one
//! platform cannot see code compiled only on the others. `clippy.toml`'s
//! `disallowed-methods` forbids `std::process::Command::new` outside
//! `knotra_vcs::process::host_command` (RFC-068 D1), so a Flatpak build
//! always runs the user's own `git`/`jj`/tools — but CI's clippy job runs
//! on Linux alone, so a `#[cfg(windows)]`-only call (`knotra-vcs/src/
//! scan.rs`'s own junction test, before this guard existed) compiled on
//! no platform clippy ever lints, and went unseen.
//!
//! This guard is a plain text scan instead: it reads every `.rs` file
//! under `crates/` regardless of what `cfg` gates it, so a call hidden
//! behind any platform's own `#[cfg(...)]` is seen exactly the same as
//! one that compiles everywhere.
//!
//! **Text-scanning, not a real parser** — the same tradeoff every guard
//! in this project accepts (`suppressions_guard.rs`, `i18n.rs`'s own
//! guards). Comment and doc-comment lines are blanked before the scan, so
//! this file's own prose (which names the literal pattern) and any other
//! comment mentioning `Command::new` are not mistaken for a real call.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests {
    /// Recursively collect every `.rs` file under `dir` — copied from
    /// `suppressions_guard.rs` rather than shared, matching this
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

    /// `crates/`, resolved from this crate's own manifest directory — the
    /// same resolution `suppressions_guard.rs`'s own `crates_dir()` uses.
    fn crates_dir() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    /// This file's own doc comment and prose name the exact pattern this
    /// guard scans for (`Command::new`) — scanning
    /// `process_command_guard.rs` itself would find those, not a real
    /// call site. Same self-exclusion every guard in this project uses.
    fn is_scan_target(path: &std::path::Path) -> bool {
        !path.ends_with("process_command_guard.rs")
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

    /// Files carrying a file-level, inner allow attribute for the
    /// `disallowed_methods` lint — `suppressions_guard.rs`'s own
    /// `EXPECTED` list tracks these suppressions; this is a plain literal
    /// rather than importing that list, matching this project's
    /// established precedent of small, independent guards. If a new file
    /// ever adds that suppression without being added here too,
    /// `suppressions_guard.rs`'s own test still catches the new
    /// suppression going untracked there — this list only needs to know
    /// which already-tracked files also happen to exempt `Command::new`,
    /// which today is exactly one.
    ///
    /// Deliberately not spelled out as the literal attribute text here —
    /// `suppressions_guard.rs`'s own scan reads every file's raw source,
    /// comments included (it blanks nothing before counting), so writing
    /// that exact bracketed form in this prose would make this very file
    /// count as an eighth tracked suppression it is not.
    const ALSO_ALLOWED: &[&str] = &["knotra-vcs/tests/git_integration.rs"];

    #[test]
    fn command_new_appears_only_where_sanctioned() {
        let dir = crates_dir();
        let files = rust_files_under(&dir);
        assert!(
            files.len() > 90,
            "found only {} .rs files under {} -- path resolution is \
             broken (expected 90+ across all three crates), not that \
             nothing needed checking",
            files.len(),
            dir.display()
        );

        let mut violations: Vec<String> = Vec::new();
        for file in files.iter().filter(|f| is_scan_target(f)) {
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
}
