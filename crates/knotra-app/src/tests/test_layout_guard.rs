//! Task 153 §2: the guard that keeps the layout Task 153 established from
//! drifting back. Scans all three crates (`src/` and `tests/` alike) for the
//! three shapes that task undid:
//! - an implementation file still holding an inline `#[cfg(test)] mod <name>
//!   { … }` instead of declaring it as a sibling file;
//! - a `mod.rs` (pre-2018-edition module style);
//! - a test file over 1000 lines.
//!
//! Unlike `source_files.rs`'s `implementation_source_files` (which only
//! walks one crate's `src/`), this guard needs every file in every crate,
//! `tests/` directories included, so it keeps its own full walk rather than
//! calling that helper — the two serve different scans, not the same one
//! under a different name.

use std::path::{Path, PathBuf};

fn workspace_crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Every `.rs` file under `dir`, implementation and test alike.
fn all_rust_files_under(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect(dir, &mut files);
    files
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The same classification `source_files.rs`'s `implementation_source_files`
/// uses, generalised to a whole crate root (`src/` and `tests/` together):
/// not a `tests.rs` file, and not anywhere under a directory named `tests`.
fn is_implementation_file(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n != "tests.rs")
        && !path.components().any(|c| c.as_os_str() == "tests")
}

fn is_mod_rs(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == "mod.rs")
}

/// True if trimmed `line` opens an inline module (`mod name {`), as opposed
/// to declaring one in a sibling file (`mod name;`).
fn opens_inline_mod(line: &str) -> bool {
    let trimmed = line.trim_start();
    let after_pub = if let Some(rest) = trimmed.strip_prefix("pub(") {
        rest.split_once(')')
            .map_or(rest, |(_, rest)| rest.trim_start())
    } else if let Some(rest) = trimmed.strip_prefix("pub ") {
        rest.trim_start()
    } else {
        trimmed
    };
    let Some(rest) = after_pub.strip_prefix("mod ") else {
        return false;
    };
    let Some(brace_at) = rest.find('{') else {
        return false;
    };
    let name = rest[..brace_at].trim();
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// 1-indexed line numbers of every `#[cfg(test)]` in `path` immediately
/// (skipping blank lines, comments and other attributes) followed by a line
/// that opens an inline module.
fn cfg_test_followed_by_inline_mod(path: &Path) -> Vec<usize> {
    let Ok(source) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = source.lines().collect();
    let mut hits = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.trim() != "#[cfg(test)]" {
            continue;
        }
        let mut j = i + 1;
        while j < lines.len() {
            let t = lines[j].trim();
            if t.is_empty() || t.starts_with("//") || t.starts_with("#[") {
                j += 1;
                continue;
            }
            break;
        }
        if j < lines.len() && opens_inline_mod(lines[j]) {
            hits.push(i + 1);
        }
    }
    hits
}

/// True if trimmed `line` declares a sibling-file test module (`mod
/// name;`), and if so, that module's name — as opposed to
/// [`opens_inline_mod`]'s inline `mod name { ... }`, or any other
/// non-test `mod` declaration this file doesn't care about (callers
/// only look at lines immediately after a `#[cfg(test)]`, so a plain
/// `pub mod view;` elsewhere is never passed in here).
fn declares_sibling_test_mod(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let after_pub = if let Some(rest) = trimmed.strip_prefix("pub(") {
        rest.split_once(')')
            .map_or(rest, |(_, rest)| rest.trim_start())
    } else if let Some(rest) = trimmed.strip_prefix("pub ") {
        rest.trim_start()
    } else {
        trimmed
    };
    let rest = after_pub.strip_prefix("mod ")?;
    let rest = rest.strip_suffix(';')?.trim();
    (!rest.is_empty() && rest.chars().all(|c| c.is_alphanumeric() || c == '_')).then_some(rest)
}

/// Every `#[cfg(test)] mod <name>;` in `path`, as `(line, name)` —
/// Task 154 §5 (Review 389 F4): the shared rule "test code lives in
/// `tests.rs` or under a `tests/` directory" only holds if every such
/// declaration actually names its module `tests`. `view/reason_line_
/// tests.rs`'s `mod reason_line_tests;` and `row/row_get_latest_tests.
/// rs`'s `mod row_get_latest_tests;` were both this shape, and both
/// sailed past `implementation_source_files`'s "not named `tests.rs`"
/// check -- they were plain `.rs` files that happened to hold tests,
/// counted as implementation source by every guard that uses the
/// shared rule.
fn cfg_test_mod_declarations(path: &Path) -> Vec<(usize, String)> {
    let Ok(source) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = source.lines().collect();
    let mut hits = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.trim() != "#[cfg(test)]" {
            continue;
        }
        let mut j = i + 1;
        while j < lines.len() {
            let t = lines[j].trim();
            if t.is_empty() || t.starts_with("//") || t.starts_with("#[") {
                j += 1;
                continue;
            }
            break;
        }
        if j < lines.len() {
            if let Some(name) = declares_sibling_test_mod(lines[j]) {
                hits.push((i + 1, name.to_owned()));
            }
        }
    }
    hits
}

#[test]
fn every_sibling_test_module_is_named_tests() {
    let dir = workspace_crates_dir();
    let files = all_rust_files_under(&dir);
    assert!(
        files.len() > 200,
        "found only {} .rs files under {} -- path resolution is broken \
         (expected 200+ across all three crates' src/ and tests/), not that \
         nothing needed checking",
        files.len(),
        dir.display()
    );

    let mut violations: Vec<String> = Vec::new();
    for file in files.iter().filter(|f| is_implementation_file(f)) {
        for (line, name) in cfg_test_mod_declarations(file) {
            if name != "tests" {
                let rel = file.strip_prefix(&dir).unwrap_or(file);
                violations.push(format!("{}:{line} (mod {name};)", rel.display()));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "a `#[cfg(test)] mod <name>;` declaration is not named `tests` \
         (Task 154 §5, Review 389 F4) -- the shared `implementation_source_\
         files` rule only excludes a file literally named `tests.rs`, so a \
         differently-named sibling test file is scanned as if it were real \
         implementation source:\n{violations:#?}"
    );
}

#[test]
fn no_implementation_file_holds_an_inline_test_module() {
    let dir = workspace_crates_dir();
    let files = all_rust_files_under(&dir);
    assert!(
        files.len() > 200,
        "found only {} .rs files under {} -- path resolution is broken \
         (expected 200+ across all three crates' src/ and tests/), not that \
         nothing needed checking",
        files.len(),
        dir.display()
    );

    let mut violations: Vec<String> = Vec::new();
    for file in files.iter().filter(|f| is_implementation_file(f)) {
        for line in cfg_test_followed_by_inline_mod(file) {
            let rel = file.strip_prefix(&dir).unwrap_or(file);
            violations.push(format!("{}:{line}", rel.display()));
        }
    }

    assert!(
        violations.is_empty(),
        "an implementation file holds an inline `#[cfg(test)] mod <name> {{ \
         ... }}` instead of declaring it as a sibling file (Task 153 §1) -- \
         `src/foo.rs`'s test module belongs at `src/foo/tests.rs`, declared \
         as `#[cfg(test)] mod tests;`:\n{violations:#?}"
    );
}

#[test]
fn no_file_is_named_mod_rs() {
    let dir = workspace_crates_dir();
    let files = all_rust_files_under(&dir);
    assert!(
        files.len() > 200,
        "found only {} .rs files under {} -- path resolution is broken \
         (expected 200+ across all three crates' src/ and tests/), not that \
         nothing needed checking",
        files.len(),
        dir.display()
    );

    let violations: Vec<String> = files
        .iter()
        .filter(|f| is_mod_rs(f))
        .map(|f| f.strip_prefix(&dir).unwrap_or(f).display().to_string())
        .collect();

    assert!(
        violations.is_empty(),
        "`mod.rs` is pre-2018-edition module style (Task 153 §1) -- rename \
         it to the module's own name beside its directory, e.g. \
         `widget/mod.rs` -> `widget.rs` beside `widget/`:\n{violations:#?}"
    );
}

#[test]
fn no_test_file_is_over_1000_lines() {
    let dir = workspace_crates_dir();
    let files = all_rust_files_under(&dir);
    assert!(
        files.len() > 200,
        "found only {} .rs files under {} -- path resolution is broken \
         (expected 200+ across all three crates' src/ and tests/), not that \
         nothing needed checking",
        files.len(),
        dir.display()
    );

    const LIMIT: usize = 1000;
    let mut violations: Vec<String> = Vec::new();
    for file in files.iter().filter(|f| !is_implementation_file(f)) {
        let Ok(source) = std::fs::read_to_string(file) else {
            continue;
        };
        let lines = source.lines().count();
        if lines > LIMIT {
            let rel = file.strip_prefix(&dir).unwrap_or(file);
            violations.push(format!("{} ({lines} lines)", rel.display()));
        }
    }

    assert!(
        violations.is_empty(),
        "a test file is over {LIMIT} lines (Task 153 §1) -- split it into \
         submodules by topic, under `<file>/` (for a `src/` file) or \
         `tests/<name>/` (for a `tests/` file):\n{violations:#?}"
    );
}

#[test]
fn the_two_source_files_copies_are_byte_identical() {
    let app_copy = workspace_crates_dir().join("knotra-app/src/tests/source_files.rs");
    let vcs_copy = workspace_crates_dir().join("knotra-vcs/src/tests/source_files.rs");

    let app_source = std::fs::read_to_string(&app_copy)
        .unwrap_or_else(|e| panic!("could not read {}: {e}", app_copy.display()));
    let vcs_source = std::fs::read_to_string(&vcs_copy)
        .unwrap_or_else(|e| panic!("could not read {}: {e}", vcs_copy.display()));

    assert_eq!(
        app_source,
        vcs_source,
        "{} and {} have drifted apart (Task 154 §4) -- there is meant to be \
         one rule for what counts as implementation source, not two copies \
         that can quietly disagree; make the two files byte-identical again",
        app_copy.display(),
        vcs_copy.display()
    );
}
