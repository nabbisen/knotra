use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The keyword a developer-task citation starts with, assembled from two
/// halves so this file never spells it out as one piece — see the module
/// doc comment on self-matching.
fn task_keyword() -> String {
    format!("{}{}", "Ta", "sk")
}

/// The keyword an internal-review citation starts with.
fn review_keyword() -> String {
    format!("{}{}", "Revi", "ew")
}

/// The keyword an internal-report citation starts with.
fn report_keyword() -> String {
    format!("{}{}", "Repo", "rt")
}

/// The private folder's own name, as it appears in a path.
fn private_folder_marker() -> String {
    format!(".{}{}", "git", "-exclude")
}

/// The private folder's request subfolder, by name.
fn request_folder_marker() -> String {
    format!("{}-{}", "review", "request")
}

/// A second private-folder subfolder name seen in citations, by name.
fn dev_team_marker() -> String {
    format!("{}-{}", "dev", "team")
}

fn private_path_markers() -> [String; 3] {
    [
        private_folder_marker(),
        request_folder_marker(),
        dev_team_marker(),
    ]
}

/// Every position in `line` where `keyword`, matched without regard to
/// case, is immediately followed by an optional plural `s`, then exactly
/// one separator (space, `-` or `_`), then at least three ASCII digits —
/// the shape RFC-082 D5 names for a developer-task or internal-review/
/// -report citation. Returns the matched text, taken from `line` itself
/// (so the report below shows the citation's real casing).
fn keyword_number_matches(line: &str, keyword: &str) -> Vec<String> {
    let lower_line = line.to_lowercase();
    let lower_keyword = keyword.to_lowercase();
    let mut matches = Vec::new();
    let mut search_from = 0;
    while search_from <= lower_line.len() {
        let Some(found_at) = lower_line[search_from..].find(&lower_keyword) else {
            break;
        };
        let keyword_start = search_from + found_at;
        let after_keyword = keyword_start + lower_keyword.len();
        let rest = &lower_line[after_keyword..];
        let after_plural = rest
            .strip_prefix('s')
            .map_or(after_keyword, |_| after_keyword + 1);
        let rest_after_plural = &lower_line[after_plural..];
        if let Some(rest_after_sep) = rest_after_plural
            .strip_prefix(' ')
            .or_else(|| rest_after_plural.strip_prefix('-'))
            .or_else(|| rest_after_plural.strip_prefix('_'))
        {
            let digit_count = rest_after_sep
                .chars()
                .take_while(char::is_ascii_digit)
                .count();
            if digit_count >= 3 {
                let sep_start = after_plural;
                let match_end = sep_start + 1 + digit_count;
                matches.push(line[keyword_start..match_end.min(line.len())].to_string());
            }
        }
        search_from = keyword_start + lower_keyword.len().max(1);
    }
    matches
}

/// RFC-082 D5's two exemptions: the `rfcs/README.md` commit-reference
/// index block (D2), and `.gitignore`'s own line keeping the private
/// folder out of the repository. Neither is exempted by file name alone
/// — a line (or, for the index, a marked block of lines) must actually
/// match the thing D5 describes.
fn exempt_lines(path: &Path, lines: &[&str]) -> HashSet<usize> {
    let mut exempt = HashSet::new();

    if path.file_name().and_then(|n| n.to_str()) == Some(".gitignore") {
        let marker = private_folder_marker();
        let bracketed = format!("/{marker}/");
        for (zero_based, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            if trimmed == bracketed || trimmed == marker {
                exempt.insert(zero_based + 1);
            }
        }
    }

    if path.file_name().and_then(|n| n.to_str()) == Some("README.md")
        && path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            == Some("rfcs")
    {
        let start_marker = "<!-- commit-reference index -->";
        let end_marker = "<!-- end commit-reference index -->";
        let start = lines.iter().position(|line| line.trim() == start_marker);
        let end = lines.iter().position(|line| line.trim() == end_marker);
        if let (Some(start), Some(end)) = (start, end) {
            for zero_based in start..=end {
                exempt.insert(zero_based + 1);
            }
        }
    }

    exempt
}

/// Every violation `path`'s own text contains: each 1-indexed line number
/// paired with the citation or private path found on it, skipping lines
/// RFC-082 D5 exempts.
fn violations_in_file(path: &Path) -> Vec<String> {
    let Ok(content) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = content.lines().collect();
    let exempt = exempt_lines(path, &lines);

    let mut found = Vec::new();
    for (zero_based, line) in lines.iter().enumerate() {
        let line_no = zero_based + 1;
        if exempt.contains(&line_no) {
            continue;
        }
        for keyword in [task_keyword(), review_keyword(), report_keyword()] {
            for matched in keyword_number_matches(line, &keyword) {
                found.push(format!("{}:{line_no}\t{matched}", path.display()));
            }
        }
        for marker in private_path_markers() {
            if line.contains(&marker) {
                found.push(format!("{}:{line_no}\t{marker}", path.display()));
            }
        }
    }
    found
}

/// Every file RFC-082 D5's current scope covers: `crates/` and
/// `.github/` walked recursively, `.gitignore` by itself, and
/// `.cargo/config.toml`/`about.toml`/`deny.toml` by name.
fn scope_files() -> Vec<PathBuf> {
    let root = repo_root();
    let mut files = Vec::new();
    collect_recursive(&root.join("crates"), &mut files);
    collect_recursive(&root.join(".github"), &mut files);
    for single in [
        ".gitignore",
        ".cargo/config.toml",
        "about.toml",
        "deny.toml",
    ] {
        let candidate = root.join(single);
        if candidate.is_file() {
            files.push(candidate);
        }
    }
    files
}

fn collect_recursive(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            collect_recursive(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// RFC-082 D5's guard, scoped to code, CI and config (the step this RFC
/// is on now — see the module doc comment on scope). A clean run proves
/// stage 1's sweep actually finished; the planted-violation tests below
/// prove this test would have caught it if it had not.
#[test]
fn no_code_ci_or_config_file_cites_a_private_document() {
    let mut violations = Vec::new();
    for file in scope_files() {
        violations.extend(violations_in_file(&file));
    }

    assert!(
        violations.is_empty(),
        "{} tracked code/CI/config file(s) cite a private document (RFC-082 D3) — \
         remove the citation if the point stands without it, restate it in plain words, \
         or point at a public RFC/handoff instead:\n{violations:#?}",
        violations.len()
    );
}

fn write_temp_file(name: &str, content: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("create temp dir");
    std::fs::write(dir.path().join(name), content).expect("write temp file");
    dir
}

/// **Planted violation, class 1: a developer-task citation.** Built from
/// parts at runtime (see the module doc comment) so this test's own
/// fixture text never appears literally in this file.
#[test]
fn catches_a_planted_task_citation() {
    let keyword = task_keyword();
    let content = format!("// {keyword} 108: a comment citing a private document.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&format!("{keyword} 108")));
}

/// **Planted violation, class 1b: the hyphenated, lower-case path form**
/// (`task-NNN`), also named by RFC-082 D5.
#[test]
fn catches_a_planted_hyphenated_task_path_citation() {
    let keyword = task_keyword().to_lowercase();
    let folder = private_folder_marker();
    let content = format!("// see `{folder}/evidence/{keyword}-108/` for the capture.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    // Both the private-folder marker and the hyphenated task-number
    // shape are present on this one line — both pattern classes must
    // fire.
    assert!(
        violations
            .iter()
            .any(|v| v.contains(&format!("{keyword}-108"))),
        "expected a task-number violation: {violations:#?}"
    );
    assert!(
        violations
            .iter()
            .any(|v| v.contains(&private_folder_marker())),
        "expected a private-folder violation: {violations:#?}"
    );
}

/// **Planted violation, class 2: an internal-review citation.**
#[test]
fn catches_a_planted_review_citation() {
    let keyword = review_keyword();
    let content = format!("/// {keyword} 241 F3: the owner's own finding.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&format!("{keyword} 241")));
}

/// **Planted violation, class 2b: an internal-report citation**, any
/// case, per RFC-082 D5.
#[test]
fn catches_a_planted_report_citation_in_any_case() {
    let keyword = report_keyword().to_uppercase();
    let content = format!("// {keyword} 390 covers this in full.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
}

/// **Planted violation, class 3: the private folder's own path**, with
/// no task or review number anywhere on the line.
#[test]
fn catches_a_planted_private_folder_path() {
    let marker = private_folder_marker();
    let request_folder = request_folder_marker();
    let content = format!("// filed under `{marker}/{request_folder}/401-example.md`.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert!(
        violations.iter().any(|v| v.contains(&marker)),
        "expected a private-folder violation: {violations:#?}"
    );
    assert!(
        violations
            .iter()
            .any(|v| v.contains(&request_folder_marker())),
        "expected a request-folder violation: {violations:#?}"
    );
}

/// **Planted violation, class 3b: the private folder's other named
/// subfolder.**
#[test]
fn catches_a_planted_dev_team_path() {
    let marker = dev_team_marker();
    let content = format!("// see `{marker}/release-prep/notes.md`.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert!(
        violations.iter().any(|v| v.contains(&marker)),
        "expected the other private-subfolder violation: {violations:#?}"
    );
}

/// A bare mention of the English word "review" or "report", with no
/// number attached, is ordinary prose, not a citation — this guard must
/// not flag it. Likewise "Task" on its own, or a number on its own.
#[test]
fn does_not_flag_the_bare_keyword_without_a_number() {
    let content = format!(
        "// {} this code review before the {} ships. {} force: 108 projects.\n",
        review_keyword(),
        report_keyword(),
        task_keyword()
    );
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert!(
        violations.is_empty(),
        "a keyword with no attached number must not be flagged: {violations:#?}"
    );
}

/// RFC-082 D5's `.gitignore` exemption: the one line that keeps the
/// private folder out of the repository is not a violation, even though
/// it names the private folder.
#[test]
fn exempts_the_gitignore_line_that_hides_the_private_folder() {
    let marker = private_folder_marker();
    let content = format!("target/\n/{marker}/\n*.tmp\n");
    let dir = write_temp_file(".gitignore", &content);
    let path = dir.path().join(".gitignore");

    let violations = violations_in_file(&path);
    assert!(
        violations.is_empty(),
        ".gitignore's own private-folder line must be exempt: {violations:#?}"
    );
}

/// The `.gitignore` exemption is structural, not by file name alone: a
/// *different* line in the same file that names the private folder is
/// still a violation.
#[test]
fn gitignore_exemption_does_not_cover_other_lines() {
    let marker = private_folder_marker();
    let content = format!("# see {marker} for background\n/{marker}/\n");
    let dir = write_temp_file(".gitignore", &content);
    let path = dir.path().join(".gitignore");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "the comment line must still be flagged, only the ignore line is exempt: {violations:#?}"
    );
}

/// RFC-082 D5/D2's `rfcs/README.md` index-block exemption: lines between
/// the two markers are not violations, even though the whole point of
/// the block is to record these numbers.
#[test]
fn exempts_the_commit_reference_index_block_in_rfcs_readme() {
    let keyword = task_keyword();
    let content = format!(
        "# knotra RFCs\n\
         <!-- commit-reference index -->\n\
         | {keyword} 108 | RFC-082 |\n\
         <!-- end commit-reference index -->\n\
         This {keyword} 108 mention, outside the block, is still a violation.\n"
    );
    let rfcs_dir = tempfile::tempdir().expect("create temp dir");
    std::fs::create_dir(rfcs_dir.path().join("rfcs")).expect("create rfcs dir");
    let path = rfcs_dir.path().join("rfcs").join("README.md");
    std::fs::write(&path, &content).expect("write temp file");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "only the mention outside the index block should be flagged: {violations:#?}"
    );
    assert!(violations[0].starts_with(&format!("{}:5", path.display())));
}

/// This guard's own two files, already in scope (they live under
/// `crates/`), produce no violations — the self-matching claim in the
/// module doc comment, checked directly rather than only asserted.
#[test]
fn the_guards_own_source_files_are_clean() {
    let own_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/record_reference_guard");
    let module_file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/record_reference_guard.rs");
    let mut violations = violations_in_file(&module_file);
    let Ok(entries) = std::fs::read_dir(&own_dir) else {
        panic!("{} must exist", own_dir.display());
    };
    for entry in entries.flatten() {
        violations.extend(violations_in_file(&entry.path()));
    }
    assert!(
        violations.is_empty(),
        "this guard's own source must never match its own patterns: {violations:#?}"
    );
}
