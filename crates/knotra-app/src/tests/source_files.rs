//! Task 153 §2: the one rule every source-reading guard in this crate
//! (and, scanning `crates_dir()`, across all three) uses for "what
//! counts as implementation source" — every `.rs` file under a given
//! root, except a `tests.rs` file or anything under a `tests/`
//! directory. Before Task 153, each guard kept its own ad-hoc
//! exclusion — usually "skip my own file by name", correct only while
//! a guard's own code and its tests shared one file. Once a guard's
//! tests moved into their own sibling `tests.rs`, several of those
//! exclusions no longer covered the new file: a guard started
//! scanning its own moved-out fixture strings (its own doc comments
//! and string literals describing the very pattern it scans for) as
//! if they were real call sites. One shared rule, reused by every
//! guard that wants to scan implementation code only, is what keeps a
//! future move from reopening the same gap.
//!
//! This file and its sibling in the other crate that needs this rule
//! are kept byte-for-byte identical (Task 154 §4, checked by
//! `test_layout_guard.rs`'s own `the_two_source_files_copies_are_byte_identical`
//! test) — one rule, not two drifting copies of it.
//!
//! Not used by every guard: a few (`i18n.rs`'s catalog-usage checks,
//! `skip_reason_never_routes_through_t`) deliberately scan test code
//! too, by design predating this task — those keep their own narrower,
//! purpose-specific exclusion instead, documented at each one.

use std::path::{Path, PathBuf};

/// Every `.rs` file under `root` that is implementation source: not a
/// `tests.rs` file, and not anywhere under a directory named `tests`.
pub(crate) fn implementation_source_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect(root, &mut files);
    files
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "tests") {
                continue;
            }
            collect(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && path.file_name().is_some_and(|n| n != "tests.rs")
        {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_tests_rs_and_anything_under_a_tests_directory() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let files = implementation_source_files(&dir);
        assert!(
            files.len() > 5,
            "found only {} implementation files under {} -- path resolution is broken",
            files.len(),
            dir.display()
        );
        for f in &files {
            assert_ne!(f.file_name().and_then(|n| n.to_str()), Some("tests.rs"));
            assert!(
                !f.components().any(|c| c.as_os_str() == "tests"),
                "{} is under a tests/ directory but was listed as implementation source",
                f.display()
            );
        }
    }
}
