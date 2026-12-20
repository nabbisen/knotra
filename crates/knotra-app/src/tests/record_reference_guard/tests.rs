// RFC-083 stage 2 proof 2: second commit, seconds later (cancellation test).
// RFC-083 stage 2 proof 2: trivial comment only.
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

/// The keyword an old, pre-`rfcs/handoffs/` numbered handoff citation
/// starts with — RFC-082 Amendment A1 §2's fourth private-citation
/// shape, alongside developer-task, internal-review and internal-report
/// numbers. Also used, unnumbered, by [`has_handoff_section_mark`] below
/// for the distinct `Handoff §<n>` label shape §3 governs.
fn handoff_keyword() -> String {
    format!("{}{}", "Hand", "off")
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
        for keyword in [
            task_keyword(),
            review_keyword(),
            report_keyword(),
            handoff_keyword(),
        ] {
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

/// The keyword a design-amendment label starts with — RFC-082 Amendment
/// A1 §3's first anchoring-rule label shape.
fn amendment_keyword() -> String {
    format!("{}{}", "Amend", "ment")
}

/// The keyword a development-stage label starts with — RFC-082
/// Amendment A1 §3's fourth shape.
fn stage_keyword() -> String {
    format!("{}{}", "Sta", "ge")
}

/// Whether `line` is itself a comment line for `path`'s language — `//`
/// for Rust, `#` for TOML/YAML. A label inside one of these names a
/// decision; the identical text inside a Rust identifier (a sibling
/// test module's own name, say) is not a citation and must never be
/// flagged, so every RFC-082 Amendment A1 §3 check below only ever looks
/// at comment lines.
fn is_comment_line(path: &Path, line: &str) -> bool {
    match path.extension().and_then(|e| e.to_str()) {
        Some("rs") => line.trim_start().starts_with("//"),
        Some("toml" | "yaml" | "yml") => line.trim_start().starts_with('#'),
        _ => false,
    }
}

/// Every maximal run of contiguous comment lines in `lines`, as
/// `[start, end)` zero-based ranges — RFC-082 Amendment A1 §3's
/// "comment block": a label and its anchor must share one of these, or
/// the label's anchor must be the file's own module doc comment
/// instead.
fn comment_blocks(path: &Path, lines: &[&str]) -> Vec<(usize, usize)> {
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if is_comment_line(path, lines[i]) {
            let start = i;
            while i < lines.len() && is_comment_line(path, lines[i]) {
                i += 1;
            }
            blocks.push((start, i));
        } else {
            i += 1;
        }
    }
    blocks
}

/// The file's own module doc comment: for Rust, the leading `//!` run
/// at the very top (blank lines before, or between its paragraphs, are
/// allowed); for TOML/YAML, the leading `#` run. Empty if the file has
/// none — a label there then has only its own comment block to be
/// anchored by.
fn module_doc_text(path: &Path, lines: &[&str]) -> String {
    let is_rust = path.extension().and_then(|e| e.to_str()) == Some("rs");
    let mut doc = String::new();
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if doc.is_empty() && i > 5 {
                break;
            }
            continue;
        }
        let rest = if is_rust {
            trimmed.strip_prefix("//!")
        } else {
            trimmed.strip_prefix('#')
        };
        match rest {
            Some(rest) => {
                doc.push_str(rest);
                doc.push('\n');
            }
            None => break,
        }
    }
    doc
}

/// True if `text` contains `keyword` (case-sensitive — a Rust module or
/// test name using the same word is always `snake_case`, never this)
/// immediately followed by optional spaces, then `'A'`, then at least
/// one ASCII digit — the `Amendment A<n>` shape.
fn has_amendment_label(text: &str) -> bool {
    let keyword = amendment_keyword();
    let mut search_from = 0;
    while let Some(found_at) = text[search_from..].find(&keyword) {
        let after = search_from + found_at + keyword.len();
        let mut rest = text[after..].trim_start_matches(' ').chars();
        if rest.next() == Some('A') && rest.next().is_some_and(|c| c.is_ascii_digit()) {
            return true;
        }
        search_from = after;
    }
    false
}

/// True if `text` contains `keyword` immediately followed by optional
/// spaces then at least one ASCII digit — the `Stage <n>` shape.
fn has_stage_label(text: &str) -> bool {
    let keyword = stage_keyword();
    let mut search_from = 0;
    while let Some(found_at) = text[search_from..].find(&keyword) {
        let after = search_from + found_at + keyword.len();
        let rest = text[after..].trim_start_matches(' ');
        if rest.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            return true;
        }
        search_from = after;
    }
    false
}

/// True if `text` contains `§` immediately followed by optional spaces
/// then at least one ASCII digit — the bare `§<n>` shape. `§` is never
/// a Rust identifier character, so this never matches code.
fn has_section_mark(text: &str) -> bool {
    text.char_indices().any(|(i, c)| {
        c == '§' && {
            let rest = text[i + c.len_utf8()..].trim_start_matches(' ');
            rest.chars().next().is_some_and(|d| d.is_ascii_digit())
        }
    })
}

/// True if `text` contains `handoff_keyword()` followed by optional
/// spaces, `§`, optional spaces, then at least one ASCII digit — the
/// `Handoff §<n>` shape, distinct from the numbered-handoff citation
/// [`handoff_keyword`] is also used for above.
fn has_handoff_section_mark(text: &str) -> bool {
    let keyword = handoff_keyword();
    let mut search_from = 0;
    while let Some(found_at) = text[search_from..].find(&keyword) {
        let after = search_from + found_at + keyword.len();
        let rest = text[after..].trim_start_matches(' ');
        if let Some(rest) = rest.strip_prefix('§') {
            let rest = rest.trim_start_matches(' ');
            if rest.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                return true;
            }
        }
        search_from = after;
    }
    false
}

/// True if `text` contains a bare `D<n>` — not preceded or followed by
/// another identifier character (letter, digit or `_`), so this never
/// matches the tail or middle of a longer word or a Rust identifier.
fn has_bare_decision_number(text: &str) -> bool {
    let bytes = text.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b != b'D' {
            continue;
        }
        if i > 0 {
            let prev = bytes[i - 1];
            if prev.is_ascii_alphanumeric() || prev == b'_' {
                continue;
            }
        }
        let rest = &text[i + 1..];
        let digit_count = rest.chars().take_while(char::is_ascii_digit).count();
        if digit_count == 0 {
            continue;
        }
        let after = &rest[digit_count..];
        if after
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            continue;
        }
        return true;
    }
    false
}

/// True if `text` contains any of RFC-082 Amendment A1 §3's five label
/// shapes.
fn has_label(text: &str) -> bool {
    has_amendment_label(text)
        || has_section_mark(text)
        || has_bare_decision_number(text)
        || has_stage_label(text)
        || has_handoff_section_mark(text)
}

/// True if `text` names a public RFC the way §3 requires for an
/// anchor: the literal `RFC-` followed by at least one digit, or a
/// `rfcs/` path.
fn has_rfc_anchor(text: &str) -> bool {
    if text.contains("rfcs/") {
        return true;
    }
    let marker = "RFC-";
    let mut search_from = 0;
    while let Some(found_at) = text[search_from..].find(marker) {
        let after = search_from + found_at + marker.len();
        if text[after..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit())
        {
            return true;
        }
        search_from = after;
    }
    false
}

/// Every label in `path`'s own text that RFC-082 Amendment A1 §3
/// requires an anchor for, and does not have one — neither its own
/// comment block nor the file's module doc comment names a public RFC.
/// This can only check that *some* RFC is named reachably; it cannot
/// check that the label actually belongs to that RFC — see the module
/// doc comment.
fn unanchored_label_violations_in_file(path: &Path) -> Vec<String> {
    let Ok(content) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = content.lines().collect();
    let module_doc_anchored = has_rfc_anchor(&module_doc_text(path, &lines));

    let mut found = Vec::new();
    for (start, end) in comment_blocks(path, &lines) {
        let block_text = lines[start..end].join("\n");
        if has_label(&block_text) && !has_rfc_anchor(&block_text) && !module_doc_anchored {
            found.push(format!("{}:{}-{}", path.display(), start + 1, end));
        }
    }
    found
}

/// RFC-082 Amendment A1 §3's guard: a label names its document. A clean
/// run proves every label this amendment anchored really has an RFC
/// reachable from it; the planted tests below prove this test would
/// have caught it if one did not.
#[test]
fn no_code_ci_or_config_file_has_an_unanchored_label() {
    let mut violations = Vec::new();
    for file in scope_files() {
        violations.extend(unanchored_label_violations_in_file(&file));
    }

    assert!(
        violations.is_empty(),
        "{} comment block(s) use a label (an amendment, a section mark, a bare \
         design-decision number, a development stage, or a handoff section mark) \
         naming no RFC reachable from it, in the block itself or the file's own \
         module doc comment (RFC-082 Amendment A1 §3) — name the RFC the label \
         actually belongs to, confirmed by reading it, or restate the point in \
         plain words:\n{violations:#?}",
        violations.len()
    );
}

/// **Planted violation: an unanchored amendment label** — no RFC named
/// in the block or the file's module doc.
#[test]
fn catches_a_planted_unanchored_amendment_label() {
    let keyword = amendment_keyword();
    let content = format!("// {keyword} A2: a decision with no RFC named anywhere.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = unanchored_label_violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
}

/// **Planted violation: an unanchored handoff section mark** — the
/// `Handoff §<n>` shape, distinct from the numbered-handoff citation
/// class 1c above.
#[test]
fn catches_a_planted_unanchored_handoff_section_mark() {
    let keyword = handoff_keyword();
    let content = format!("// {keyword} §2: a rule with no RFC named anywhere.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = unanchored_label_violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
}

/// **Planted pass: a label anchored in its own comment block** is not
/// flagged.
#[test]
fn does_not_flag_a_label_anchored_in_its_own_block() {
    let keyword = amendment_keyword();
    let content = format!("// RFC-999 {keyword} A2: anchored right here.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = unanchored_label_violations_in_file(&path);
    assert!(
        violations.is_empty(),
        "a label anchored in its own block must not be flagged: {violations:#?}"
    );
}

/// **Planted pass: a label anchored by the file's own module doc
/// comment**, with no RFC in the block itself.
#[test]
fn does_not_flag_a_label_anchored_by_the_module_doc() {
    let keyword = stage_keyword();
    let content = format!(
        "//! RFC-999: this file's own module doc names the RFC.\n\n\
         // {keyword} 3: anchored by the module doc above, not here.\n"
    );
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = unanchored_label_violations_in_file(&path);
    assert!(
        violations.is_empty(),
        "a label anchored by the module doc must not be flagged: {violations:#?}"
    );
}

/// RFC-082 D5's guard, scoped to code, CI and config (the step this RFC
/// is on now — see the module doc comment on scope), extended by
/// Amendment A1 §2 to also catch an old, pre-`rfcs/handoffs/` numbered
/// handoff citation. A clean run proves stage 1's sweep actually
/// finished; the planted-violation tests below prove this test would
/// have caught it if it had not.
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

/// **Planted violation, class 1c: an old, pre-`rfcs/handoffs/` numbered
/// handoff citation** (RFC-082 Amendment A1 §2) — exactly as private as
/// a developer-task, internal-review or internal-report number.
#[test]
fn catches_a_planted_handoff_number_citation() {
    let keyword = handoff_keyword();
    let content = format!("// {keyword} 035: an old, pre-RFC private decision.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&format!("{keyword} 035")));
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
    violations.extend(unanchored_label_violations_in_file(&module_file));
    let Ok(entries) = std::fs::read_dir(&own_dir) else {
        panic!("{} must exist", own_dir.display());
    };
    for entry in entries.flatten() {
        violations.extend(violations_in_file(&entry.path()));
        violations.extend(unanchored_label_violations_in_file(&entry.path()));
    }
    assert!(
        violations.is_empty(),
        "this guard's own source must never match its own patterns: {violations:#?}"
    );
}
