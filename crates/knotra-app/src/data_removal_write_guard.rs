//! RFC-072 stage 1 §2/§4: two plain text scans over `crates/knotra-app/src`
//! (not the whole workspace — this is about knotra-app's own folders, not
//! `knotra-vcs`'s or `knotra-ui`'s), the same shape `process_command_guard.rs`
//! uses for its own regression.
//!
//! **Why this exists.** `data_removal.rs`'s own list of knotra's files (D3)
//! is only ever as safe as the claim "nothing else writes into knotra's
//! folders" — a claim no test of `data_removal.rs` alone can check, since it
//! is a fact about every *other* module. These two scans make that fact
//! checked, not assumed:
//!
//! - **§2**: every call that could create or write a new file —
//!   `atomic_write::write`, `std::fs::write`, `File::create`, `OpenOptions`,
//!   `create_dir_all`, `create_dir` — is pinned by file and count in
//!   [`EXPECTED_WRITE_SITES`]. A new one anywhere else fails the gate's own
//!   test, `write_sites_match_the_measured_map`.
//! - **§4**: `remove_dir_all` is forbidden outright (empty map) — the
//!   removal only ever removes a named file, or an empty directory by
//!   `remove_dir`, never a folder's whole contents.
//!
//! **Non-test code only** — unlike `process_command_guard.rs`, which
//! deliberately scans *everything* (a lint invisible on this platform must
//! still be checked). Here, test fixtures legitimately write dozens of
//! throwaway files under their own `tempfile::tempdir()`, which has nothing
//! to do with knotra's own folders; counting those would make the map an
//! unreadable, ever-drifting pile of incidental test setup. A file wholly
//! gated `#[cfg(test)]` as a module in `main.rs` (`keyboard_acceptance.rs`,
//! every other `*_guard.rs`, `tests.rs`, …) is found dynamically by reading
//! `main.rs` itself — never hand-listed here, so it cannot drift out of
//! step with `main.rs`'s own declarations. A file that is *not* wholly
//! test-gated but carries its own inline `#[cfg(test)] mod tests { … }` (the
//! common shape: `config.rs`, `persistence.rs`, `atomic_write.rs`,
//! `data_removal.rs` itself) has that one block's lines blanked before the
//! scan, by brace-depth, the same way comment lines are blanked.
//!
//! **Text-scanning, not a real parser** — the same tradeoff every guard in
//! this project accepts.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    /// Recursively collect every `.rs` file under `dir` — the same small
    /// hand-rolled walk `process_command_guard.rs`/`suppressions_guard.rs`
    /// each already carry independently (this project's own established
    /// precedent: a tiny guard duplicates this rather than sharing it).
    fn rust_files_under(dir: &Path) -> Vec<PathBuf> {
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
    fn src_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
    }

    /// This file's own doc comment and prose name every pattern these scans
    /// look for — scanning `data_removal_write_guard.rs` itself would find
    /// those, not a real call site. Same self-exclusion every guard in this
    /// project uses.
    fn is_scan_target(path: &Path) -> bool {
        !path.ends_with("data_removal_write_guard.rs")
    }

    /// True if `trimmed` (leading whitespace already stripped) opens a
    /// comment — `//`, `///`, or `//!`. Mirrors `suppressions_guard.rs`'s
    /// own `is_comment_line` exactly.
    fn is_comment_line(trimmed: &str) -> bool {
        trimmed.starts_with("//")
    }

    /// `source` with every comment line, and every line inside its own
    /// top-level `#[cfg(test)] mod tests { … }` block (brace-depth
    /// tracked from that block's own opening line to the line its own
    /// matching `}` closes it), replaced by spaces of the same length —
    /// preserves byte offsets and line numbers, the same reasoning
    /// `process_command_guard.rs::blank_comment_lines` already documents
    /// for comments alone.
    fn blank_comments_and_test_module(source: &str) -> String {
        let lines: Vec<&str> = source.lines().collect();
        let mut out: Vec<String> = Vec::with_capacity(lines.len());
        let mut in_test_mod = false;
        let mut depth: i32 = 0;
        let mut i = 0;
        while i < lines.len() {
            let line = lines[i];
            let trimmed = line.trim_start();
            if !in_test_mod
                && trimmed == "#[cfg(test)]"
                && lines
                    .get(i + 1)
                    .is_some_and(|next| next.trim_start().starts_with("mod tests"))
            {
                // Blank the attribute line itself, then enter the block at
                // its own "mod tests {" line.
                out.push(" ".repeat(line.len()));
                i += 1;
                in_test_mod = true;
                depth = 0;
                continue;
            }
            if in_test_mod {
                depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
                out.push(" ".repeat(line.len()));
                if depth <= 0 {
                    in_test_mod = false;
                }
                i += 1;
                continue;
            }
            if is_comment_line(trimmed) {
                out.push(" ".repeat(line.len()));
            } else {
                out.push(line.to_owned());
            }
            i += 1;
        }
        out.join("\n")
    }

    /// Every module `main.rs` declares `#[cfg(test)]` — read dynamically,
    /// never hand-listed, so this cannot drift out of step with `main.rs`'s
    /// own declarations as new guards are added. Each is a file wholly
    /// absent from the shipped binary, so nothing in it is a real write
    /// site regardless of what it contains.
    fn test_only_module_files(src_dir: &Path) -> Vec<PathBuf> {
        let main_rs = src_dir.join("main.rs");
        let source = std::fs::read_to_string(&main_rs)
            .unwrap_or_else(|e| panic!("must be able to read {}: {e}", main_rs.display()));
        let lines: Vec<&str> = source.lines().collect();
        let mut files = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            if line.trim() != "#[cfg(test)]" {
                continue;
            }
            let Some(next) = lines.get(i + 1) else {
                continue;
            };
            let Some(name) = next
                .trim()
                .strip_prefix("mod ")
                .and_then(|s| s.strip_suffix(';'))
            else {
                continue;
            };
            files.push(src_dir.join(format!("{name}.rs")));
        }
        files
    }

    /// RFC-072 stage 1 §2's own enumeration, re-measured per Review 340
    /// F8: `atomic_write::write`, `std::fs::write`, `File::create`,
    /// `OpenOptions`, `create_dir_all`/`create_dir(`, `fs::copy`,
    /// `fs::rename`, `fs::hard_link`, and both platforms' `symlink`
    /// functions — every one found outside test code, by file (relative
    /// to `src/`) and count.
    ///
    /// - `atomic_write.rs`, 2 — `write_and_sync`'s own `File::create`, the
    ///   one place a new file is actually opened; and `write`'s own final
    ///   `fs::rename`, the atomic swap onto the real path. Neither writes
    ///   into one of knotra's own folders on its own: `File::create`
    ///   only ever opens the `.tmp` sibling `knotra_entries` already
    ///   names, and `fs::rename`'s destination is the resolved real path
    ///   `write`'s own caller chose, already in D3's own list — the
    ///   rename does not introduce a fourth name.
    /// - `config.rs`, 2 — `save_config`: one `create_dir_all`, one
    ///   `atomic_write::write`.
    /// - `persistence.rs`, 4 — `save_workspace` and `save_operation_log`,
    ///   each the same pair `save_config` has.
    ///
    /// `fs::copy`, `fs::hard_link` and every `symlink` function: zero
    /// matches anywhere outside test code — this crate never calls any of
    /// them for real.
    ///
    /// Every one of these three sites already sits behind the write gate
    /// (RFC-072 stage 1 §5) and is named in D3's own file list — this map
    /// is what proves there is no fourth.
    const EXPECTED_WRITE_SITES: &[(&str, usize)] = &[
        ("atomic_write.rs", 2),
        ("config.rs", 2),
        ("persistence.rs", 4),
    ];

    fn count_write_sites(clean: &str) -> usize {
        // Review 340 F8: every way a name can appear in a folder, not
        // only a brand-new file's contents -- `fs::copy`/`fs::rename`/
        // `fs::hard_link` and both platforms' own `symlink` functions put
        // a name there exactly as surely as `File::create` does.
        let patterns = [
            "atomic_write::write",
            "fs::write",
            "File::create",
            "OpenOptions",
            "create_dir_all",
            "create_dir(",
            "fs::copy",
            "fs::rename",
            "fs::hard_link",
            "::symlink(",
            "::symlink_dir(",
            "::symlink_file(",
        ];
        clean
            .lines()
            .filter(|line| patterns.iter().any(|p| line.contains(p)))
            .count()
    }

    #[test]
    fn write_sites_match_the_measured_map() {
        let dir = src_dir();
        let files = rust_files_under(&dir);
        assert!(
            files.len() > 60,
            "found only {} .rs files under {} -- path resolution is broken \
             (expected 60+), not that nothing needed checking",
            files.len(),
            dir.display()
        );
        let test_only = test_only_module_files(&dir);

        let mut actual: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        for file in files.iter().filter(|f| is_scan_target(f)) {
            if test_only.contains(file) {
                continue;
            }
            let Ok(source) = std::fs::read_to_string(file) else {
                continue;
            };
            let clean = blank_comments_and_test_module(&source);
            let count = count_write_sites(&clean);
            if count == 0 {
                continue;
            }
            let rel = file
                .strip_prefix(&dir)
                .unwrap_or(file)
                .to_string_lossy()
                .replace('\\', "/");
            actual.insert(rel, count);
        }

        let expected: std::collections::BTreeMap<String, usize> = EXPECTED_WRITE_SITES
            .iter()
            .map(|(f, n)| ((*f).to_owned(), *n))
            .collect();
        assert_eq!(
            actual, expected,
            "non-test write/create sites under crates/knotra-app/src changed -- RFC-072 stage 1 \
             §2 requires every one to be a deliberate addition to EXPECTED_WRITE_SITES (with its \
             own one-line reason, same discipline every other guard's map requires): a new kind \
             of file can then never arrive in knotra's folders without data_removal.rs's own list \
             knowing about it.\nactual:   {actual:#?}\nexpected: {expected:#?}"
        );
    }

    #[test]
    fn remove_dir_all_never_appears_outside_tests() {
        let dir = src_dir();
        let test_only = test_only_module_files(&dir);
        let mut violations: Vec<String> = Vec::new();
        for file in rust_files_under(&dir).iter().filter(|f| is_scan_target(f)) {
            if test_only.contains(file) {
                continue;
            }
            let Ok(source) = std::fs::read_to_string(file) else {
                continue;
            };
            let clean = blank_comments_and_test_module(&source);
            if !clean.contains("remove_dir_all") {
                continue;
            }
            let rel = file
                .strip_prefix(&dir)
                .unwrap_or(file)
                .to_string_lossy()
                .replace('\\', "/");
            for (i, line) in clean.lines().enumerate() {
                if line.contains("remove_dir_all") {
                    violations.push(format!("{rel}:{}", i + 1));
                }
            }
        }
        assert!(
            violations.is_empty(),
            "`remove_dir_all` found outside tests (RFC-072 stage 1 §4) -- the removal only ever \
             takes a named file by `remove_file`, or an empty directory by `remove_dir`, never a \
             folder's whole contents:\n{violations:#?}"
        );
    }
}
