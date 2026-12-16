use crate::tests::source_files::implementation_source_files;

fn src_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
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
    let files = implementation_source_files(&dir);
    assert!(
        files.len() > 5,
        "found only {} .rs files under {} -- path resolution is broken",
        files.len(),
        dir.display()
    );

    let mut violations: Vec<String> = Vec::new();
    for file in &files {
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
