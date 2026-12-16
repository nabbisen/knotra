//! Task 153 §2: the one rule every source-reading guard in this crate uses
//! for "what counts as implementation source" — every `.rs` file under
//! `src/`, except a `tests.rs` file or anything under a `tests/` directory.
//! Before Task 153, `shell_safety_guard.rs` and `stash_guard.rs` each kept
//! their own ad-hoc exclusion (`!path.ends_with("shell_safety_guard.rs")`/
//! `"stash_guard.rs"`) — correct only while each guard's own code and tests
//! shared one file; once its tests moved into their own `tests.rs`, the old
//! exclusion no longer covered it, and the guard started scanning its own
//! fixture strings as if they were real source (found the hard way: Task
//! 153's first pass on this guard failed on its own moved-out test file).
//! One shared rule, reused by every guard, is what keeps a future move from
//! reopening the same gap.

use std::path::{Path, PathBuf};

/// Every `.rs` file under `src_dir` that is implementation source: not a
/// `tests.rs` file, and not anywhere under a directory named `tests`.
pub(crate) fn implementation_source_files(src_dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect(src_dir, &mut files);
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
