//! RFC-080 D1/D2: a command knotra shows the user must never be built as
//! a `cd` step and the real command joined with `&&`, and no
//! `suggested_commands` value may be built with `format!` — that was
//! exactly how every pre-RFC-080 recovery/finishing command was built,
//! each one unquoted and Windows-broken. This guard scans every `.rs` file
//! under `crates/knotra-vcs/src` and fails if any string literal contains
//! the substring `cd {`, `&& git`, or `&& jj`, or if any
//! `suggested_commands` value is constructed via `format!`, so a future
//! change cannot silently reintroduce either shape.
//!
//! Text-scanning, not a real parser — same tradeoff `suppressions_guard.rs`
//! and `i18n.rs`'s own guards accept. This file's own doc comment above
//! names the literal patterns it scans for in prose; scanning it would
//! find those, not real code, so it excludes itself exactly as
//! `suppressions_guard.rs` excludes itself from its own scan.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests {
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

    fn src_dir() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
    }

    fn is_scan_target(path: &std::path::Path) -> bool {
        !path.ends_with("shell_safety_guard.rs")
    }

    /// Every `suggested_commands:` field value that contains `format!`
    /// before its enclosing `[`/`vec![`'s matching close — found by
    /// tracking bracket depth from the first `[` after `suggested_commands:`,
    /// the same technique `suppressions_guard.rs`'s `attribute_bodies_after`
    /// uses for an attribute body.
    fn suggested_commands_values_using_format(source: &str) -> Vec<&str> {
        let mut hits = Vec::new();
        let mut rest = source;
        while let Some(pos) = rest.find("suggested_commands") {
            let after = &rest[pos..];
            let Some(bracket_offset) = after.find('[') else {
                rest = &rest[pos + "suggested_commands".len()..];
                continue;
            };
            let after_open = &after[bracket_offset + 1..];
            let mut depth = 1i32;
            let mut end = None;
            for (i, c) in after_open.char_indices() {
                match c {
                    '[' => depth += 1,
                    ']' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(i);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if let Some(end) = end {
                let body = &after_open[..end];
                if body.contains("format!") {
                    hits.push(&after[..bracket_offset + 1 + end + 1]);
                }
                rest = &after_open[end + 1..];
            } else {
                break;
            }
        }
        hits
    }

    #[test]
    fn no_file_builds_a_cd_and_ampersand_command_or_a_format_built_suggested_command() {
        let dir = src_dir();
        let files = rust_files_under(&dir);
        assert!(
            files.len() > 5,
            "found only {} .rs files under {} -- path resolution is broken",
            files.len(),
            dir.display()
        );

        let mut violations: Vec<String> = Vec::new();
        for file in files.iter().filter(|f| is_scan_target(f)) {
            let Ok(source) = std::fs::read_to_string(file) else {
                continue;
            };
            let rel = file.strip_prefix(&dir).unwrap_or(file).display();

            for (line_no, line) in source.lines().enumerate() {
                for pattern in ["cd {", "&& git", "&& jj"] {
                    if line.contains(pattern) {
                        violations.push(format!(
                            "{rel}:{}: contains {pattern:?}: {}",
                            line_no + 1,
                            line.trim()
                        ));
                    }
                }
            }

            for hit in suggested_commands_values_using_format(&source) {
                violations.push(format!(
                    "{rel}: suggested_commands built with format!: {hit}"
                ));
            }
        }

        assert!(
            violations.is_empty(),
            "found {} shell-safety violation(s) under {}:\n{}",
            violations.len(),
            dir.display(),
            violations.join("\n")
        );
    }
}
