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

/// The keyword a private-request citation starts with — RFC-082
/// Amendment A4's addition, alongside developer-task, internal-review,
/// internal-report and old-handoff numbers.
fn request_keyword() -> String {
    format!("{}{}", "Reque", "st")
}

/// The five keyword shapes RFC-082 D5 and its amendments name for a
/// private-document citation with a number attached.
fn citation_keywords() -> [String; 5] {
    [
        task_keyword(),
        review_keyword(),
        report_keyword(),
        handoff_keyword(),
        request_keyword(),
    ]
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

/// The word a bare document number is sometimes followed by, naming an
/// earlier citation it corrects — RFC-082 Amendment A2 §1's third bare-
/// number shape, alongside `F<n>`/`Finding <n>` and `§<n>`.
fn correcting_marker() -> String {
    format!("{}{}", "correct", "ing")
}

/// The private-identifier prefix of RFC-082 Amendment A2 §1's fourth
/// shape — a short dashed prefix, followed by a number, naming a
/// document this repository does not hold.
fn dec_marker() -> String {
    format!("{}{}", "DE", "C-")
}

/// The private-identifier prefix of RFC-082 Amendment A2 §1's fifth
/// shape — shorter still than [`dec_marker`], so it needs its own
/// word-boundary check to avoid matching the tail of an ordinary
/// hyphenated identifier.
fn n_dash_marker() -> String {
    format!("{}{}", "N", "-")
}

/// Every position in `line` where a maximal run of exactly three ASCII
/// digits — not part of a longer run, not preceded by another
/// identifier character, and not directly after the literal `RFC-` (a
/// real public citation, not this shape) — is immediately followed,
/// across an optional closing backtick and exactly one space, by
/// [`correcting_marker`], [`finding_keyword`] plus a digit, a bare `F`
/// plus a digit, or `§` plus a digit. RFC-082 Amendment A2 §1's three
/// bare-document-number shapes, none of which ever carry a keyword
/// before the number the way [`keyword_number_matches`]'s shapes do.
fn bare_number_marker_matches(line: &str) -> Vec<String> {
    let finding = finding_keyword();
    let correcting = correcting_marker();
    let bytes = line.as_bytes();
    let mut matches = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        let mut end = i;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        i = end;
        if end - start != 3 {
            continue;
        }
        if start > 0 {
            let prev = bytes[start - 1];
            if prev.is_ascii_alphanumeric() || prev == b'_' {
                continue;
            }
        }
        if line.get(start.saturating_sub(4)..start) == Some("RFC-") {
            continue;
        }
        let mut after = end;
        if line.as_bytes().get(after) == Some(&b'`') {
            after += 1;
        }
        let Some(rest) = line.get(after..).and_then(|r| r.strip_prefix(' ')) else {
            continue;
        };
        let finding_number = rest.strip_prefix(&finding).is_some_and(|r| {
            r.trim_start_matches(' ')
                .starts_with(|c: char| c.is_ascii_digit())
        });
        let section_number = rest
            .strip_prefix('§')
            .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
        let bare_f_number = rest.as_bytes().first() == Some(&b'F')
            && rest.as_bytes().get(1).is_some_and(u8::is_ascii_digit);
        if rest.starts_with(&correcting) || finding_number || section_number || bare_f_number {
            matches.push(line[start..end].to_string());
        }
    }
    matches
}

/// Every backtick-quoted three-digit number in `line` — RFC-082
/// Amendment A3 §1's shape, always a private citation regardless of what
/// follows it, unlike [`bare_number_marker_matches`]'s shapes (which
/// need a trailing marker before they count as a citation at all).
fn backtick_quoted_number_matches(line: &str) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut matches = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'`' {
            i += 1;
            continue;
        }
        let digit_start = i + 1;
        let mut end = digit_start;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        if end - digit_start == 3 && bytes.get(end) == Some(&b'`') {
            matches.push(line[digit_start..end].to_string());
            i = end + 1;
        } else {
            i += 1;
        }
    }
    matches
}

/// Every `DEC-<n>`/`N-<n>` identifier in `line`, neither preceded by
/// another identifier character — RFC-082 Amendment A2 §1's fourth and
/// fifth shapes, each naming a document this repository does not hold.
fn dangling_identifier_matches(line: &str) -> Vec<String> {
    let mut matches = Vec::new();
    for marker in [dec_marker(), n_dash_marker()] {
        let mut search_from = 0;
        while search_from <= line.len() {
            let Some(found_at) = line[search_from..].find(&marker) else {
                break;
            };
            let start = search_from + found_at;
            let after = start + marker.len();
            search_from = after;
            let preceded_by_identifier = start > 0 && {
                let prev = line.as_bytes()[start - 1];
                prev.is_ascii_alphanumeric() || prev == b'_'
            };
            if preceded_by_identifier {
                continue;
            }
            let digit_count = line[after..]
                .chars()
                .take_while(char::is_ascii_digit)
                .count();
            if digit_count > 0 {
                matches.push(line[start..after + digit_count].to_string());
            }
        }
    }
    matches
}

/// The marks RFC-082 stage 3 Amendment A1 §2 says to ignore, as a run,
/// between a keyword and the number that follows it: a plain separator
/// (space, `-` or `_`), or any of the marks a reader's own markup uses
/// to set the number apart (a backtick, `*`, `#`).
const KEYWORD_NUMBER_SEPARATOR_CHARS: [char; 6] = [' ', '-', '_', '`', '*', '#'];

/// Every position in `line` where `keyword`, matched without regard to
/// case, is immediately followed by an optional plural `s`, then a run
/// of [`KEYWORD_NUMBER_SEPARATOR_CHARS`] at least one character long,
/// then at least three ASCII digits — the shape RFC-082 D5 and stage 3
/// Amendment A1 §2 name for a developer-task or internal-review/-report
/// citation. Returns the matched text, taken from `line` itself (so the
/// report below shows the citation's real casing).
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
        let sep_len = rest_after_plural
            .chars()
            .take_while(|c| KEYWORD_NUMBER_SEPARATOR_CHARS.contains(c))
            .count();
        if sep_len > 0 {
            let rest_after_sep = &rest_after_plural[sep_len..];
            let digit_count = rest_after_sep
                .chars()
                .take_while(char::is_ascii_digit)
                .count();
            if digit_count >= 3 {
                let match_end = after_plural + sep_len + digit_count;
                matches.push(line[keyword_start..match_end.min(line.len())].to_string());
            }
        }
        search_from = keyword_start + lower_keyword.len().max(1);
    }
    matches
}

/// `next_line`'s own text once every leading comment or quote mark a
/// line-wrapped comment or Markdown block can start with is stripped,
/// repeated until none remain: whitespace, `///`, `//!`, `//`, `#`, `>`,
/// `*`, a backtick. RFC-082 stage 3 Amendment A1 §2: a doubled quote
/// (`> > `) or a comment marker followed by its own backtick (`` /// ` ``)
/// needs more than one pass to clear; Amendment A4 §2's single pass
/// only ever stripped the first.
fn strip_continuation_prefix(next_line: &str) -> &str {
    let mut rest = next_line;
    loop {
        let trimmed = rest.trim_start_matches([' ', '\t']);
        let mut changed = trimmed.len() != rest.len();
        rest = trimmed;
        for marker in ["///", "//!", "//", "#", ">", "*", "`"] {
            if let Some(stripped) = rest.strip_prefix(marker) {
                rest = stripped;
                changed = true;
                break;
            }
        }
        if !changed {
            return rest;
        }
    }
}

/// Whether `keyword`, matched without regard to case and with an
/// optional plural `s`, is the last word on `line` — after trimming
/// trailing whitespace, and then (RFC-082 stage 3 Amendment A1 §2) a
/// trailing run of backticks and `*`, since those alone do not stop a
/// keyword from ending its line. If so, `keyword` as `line` itself
/// spells it, so the report below shows its real casing.
fn keyword_ends_line<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let trimmed = line.trim_end().trim_end_matches(['`', '*']);
    let lower_keyword = keyword.to_lowercase();
    for keyword_len in [lower_keyword.len() + 1, lower_keyword.len()] {
        if trimmed.len() < keyword_len || !trimmed.is_char_boundary(trimmed.len() - keyword_len) {
            continue;
        }
        let boundary = trimmed.len() - keyword_len;
        let tail = &trimmed[boundary..];
        let tail_lower = tail.to_lowercase();
        let is_plural = keyword_len == lower_keyword.len() + 1;
        let matches = if is_plural {
            tail_lower == format!("{lower_keyword}s")
        } else {
            tail_lower == lower_keyword
        };
        if !matches {
            continue;
        }
        let before = &trimmed[..boundary];
        if before
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            continue;
        }
        return Some(tail);
    }
    None
}

/// A citation split across a line end: `keyword` ends `line` (optionally
/// pluralized), and its number starts `next_line`, once `next_line`'s own
/// leading markup is stripped — RFC-082 Amendment A4 §2's own shape,
/// found on three comments the guard reads one line at a time and so
/// missed. The numbered shapes only; the private folder's own path is
/// never split this way.
fn split_keyword_number_match(line: &str, next_line: &str, keyword: &str) -> Option<String> {
    let keyword_text = keyword_ends_line(line, keyword)?;
    let rest = strip_continuation_prefix(next_line);
    let digit_count = rest.chars().take_while(char::is_ascii_digit).count();
    (digit_count >= 3).then(|| format!("{keyword_text} {}", &rest[..digit_count]))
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

/// Whether `path`'s extension names a known image type this guard
/// cannot read as text and does not try to — today, only `.png`.
fn is_known_image_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
}

/// Every violation `path`'s own text contains: each 1-indexed line number
/// paired with the citation or private path found on it, skipping lines
/// RFC-082 D5 exempts. A tracked file the working tree does not have is
/// skipped -- someone may be deleting it -- but RFC-082 stage 3
/// Amendment A1 §1: every *other* read error (no permission, a
/// directory where a file was tracked, ...) is itself a violation,
/// named with the error, same as a file that is not UTF-8 text and not
/// a known image type ([`is_known_image_extension`]).
fn violations_in_file(path: &Path) -> Vec<String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(e) => {
            return vec![format!(
                "{}: cannot be read ({e}) -- cannot be scanned for a private citation",
                path.display()
            )];
        }
    };
    let content = match String::from_utf8(bytes) {
        Ok(content) => content,
        Err(_) if is_known_image_extension(path) => return Vec::new(),
        Err(_) => {
            return vec![format!(
                "{}: not UTF-8 text, and not a known image type (.png) -- cannot be read",
                path.display()
            )];
        }
    };
    let lines: Vec<&str> = content.lines().collect();
    let exempt = exempt_lines(path, &lines);

    let mut found = Vec::new();
    for (zero_based, line) in lines.iter().enumerate() {
        let line_no = zero_based + 1;
        if exempt.contains(&line_no) {
            continue;
        }
        for keyword in citation_keywords() {
            for matched in keyword_number_matches(line, &keyword) {
                found.push(format!("{}:{line_no}\t{matched}", path.display()));
            }
        }
        if let Some(next_line) = lines.get(zero_based + 1)
            && !exempt.contains(&(line_no + 1))
        {
            for keyword in citation_keywords() {
                if let Some(matched) = split_keyword_number_match(line, next_line, &keyword) {
                    found.push(format!("{}:{line_no}\t{matched}", path.display()));
                }
            }
        }
        for marker in private_path_markers() {
            if line.contains(&marker) {
                found.push(format!("{}:{line_no}\t{marker}", path.display()));
            }
        }
        for matched in bare_number_marker_matches(line) {
            found.push(format!("{}:{line_no}\t{matched}", path.display()));
        }
        for matched in dangling_identifier_matches(line) {
            found.push(format!("{}:{line_no}\t{matched}", path.display()));
        }
        for matched in backtick_quoted_number_matches(line) {
            found.push(format!("{}:{line_no}\t`{matched}`", path.display()));
        }
    }
    found
}

/// Every file Git tracks, repository-wide — RFC-082 Amendment A4's
/// scope. Obtained through the project's own process helper
/// (`knotra_vcs::process::host_command`), never a bare
/// `std::process::Command` (`clippy.toml` forbids it). Panics -- so a
/// test calling this fails outright -- if Git fails to start, exits
/// unsuccessfully, prints non-UTF-8 output, returns an empty list, or
/// returns a list missing a file under a folder, or by a name, this
/// repository is known to always have one in: this guard must never
/// pass because the list it checked was empty or wrong.
fn tracked_files() -> Vec<PathBuf> {
    let root = repo_root();
    let output = knotra_vcs::process::host_command("git", Some(&root))
        .args(["ls-files", "-z"])
        .output()
        .unwrap_or_else(|e| panic!("git ls-files failed to start: {e}"));
    assert!(
        output.status.success(),
        "git ls-files exited with {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout)
        .unwrap_or_else(|e| panic!("git ls-files printed non-UTF-8 output: {e}"));
    let files: Vec<PathBuf> = stdout
        .split('\0')
        .filter(|entry| !entry.is_empty())
        .map(|relative| root.join(relative))
        .collect();
    assert!(!files.is_empty(), "git ls-files returned an empty list");
    for required_dir in ["crates", ".github", "rfcs", "docs"] {
        assert!(
            files.iter().any(|f| f.starts_with(root.join(required_dir))),
            "git ls-files returned no file under {required_dir}/ -- the file list looks wrong"
        );
    }
    for required_file in ["ROADMAP.md", "CHANGELOG.md", "README.md"] {
        assert!(
            files.contains(&root.join(required_file)),
            "git ls-files did not include {required_file} -- the file list looks wrong"
        );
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

/// The keyword a design-finding label starts with, spelled out — RFC-082
/// Amendment A2 §2's sixth label shape, alongside the bare `F<n>` form
/// [`has_finding_label`] also recognizes.
fn finding_keyword() -> String {
    format!("{}{}", "Findin", "g")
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

/// True if `text` contains [`finding_keyword`] immediately followed by
/// optional spaces then at least one ASCII digit — `Finding <n>`,
/// unconditionally a label (the spelled-out word is never ambiguous with
/// anything else). RFC-082 Amendment A2 §2's finding-label shape; the
/// bare `F<n>` form it also used to recognize moved to
/// [`has_bare_capital_letter_label`] in Amendment A3, which generalizes
/// it alongside every other bare single-letter shape.
fn has_finding_label(text: &str) -> bool {
    let finding = finding_keyword();
    let mut search_from = 0;
    while let Some(found_at) = text[search_from..].find(&finding) {
        let after = search_from + found_at + finding.len();
        let rest = text[after..].trim_start_matches(' ');
        if rest.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            return true;
        }
        search_from = after;
    }
    false
}

/// Whether `line` mentions a keyboard key or binding — RFC-082 Amendment
/// A3 §3's exception test for [`has_bare_capital_letter_label`]. Checked
/// per line, not over the whole comment block: a function-key mention
/// and its own "key"/"bind" word are always written in the same
/// sentence, and scoping this to the whole block risks the opposite
/// mistake — silently excusing a real, unrelated label (an `F<n>`
/// finding, say) from ever being checked, just because some other
/// sentence in the same block happens to mention a key. `keyed.rs`'s own
/// module doc is exactly this case: it mentions "key" several lines away
/// from its own `A2 F1`/`F2`/`F3` labels, which must still be checked.
fn line_mentions_a_key(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower.contains("key") || lower.contains("bind")
}

/// True if `line` contains a capital letter immediately followed by one
/// or two ASCII digits, standing alone as its own word — neither
/// preceded nor followed by another identifier character (letter, digit
/// or `_`). RFC-082 Amendment A3 §3's general label shape, replacing
/// Amendment A1 §3's bare `D<n>` and Amendment A2 §2's bare `F<n>`
/// (after `A<m>`) special cases with one rule for every letter.
///
/// **Exception:** a function key, `F1`–`F12`, on a line that also
/// mentions "key", "keys" or "bind" ([`line_mentions_a_key`]) — this is
/// what tells a real label apart from a keyboard key of the same shape
/// (`F6`, say), now that the old "only right after `A<m>`" adjacency
/// rule is gone.
fn has_bare_capital_letter_label_in_line(line: &str) -> bool {
    let near_a_key = line_mentions_a_key(line);
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if !b.is_ascii_uppercase() {
            i += 1;
            continue;
        }
        if i > 0 {
            let prev = bytes[i - 1];
            if prev.is_ascii_alphanumeric() || prev == b'_' {
                i += 1;
                continue;
            }
        }
        let rest = &line[i + 1..];
        let digit_count = rest.chars().take_while(char::is_ascii_digit).count();
        if digit_count == 0 || digit_count > 2 {
            i += 1;
            continue;
        }
        let after = &rest[digit_count..];
        if after
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            i += 1;
            continue;
        }
        if b == b'F'
            && near_a_key
            && let Ok(value) = rest[..digit_count].parse::<u32>()
            && (1..=12).contains(&value)
        {
            i += 1 + digit_count;
            continue;
        }
        return true;
    }
    false
}

/// True if any line of `text` has a bare capital-letter label per
/// [`has_bare_capital_letter_label_in_line`].
fn has_bare_capital_letter_label(text: &str) -> bool {
    text.split('\n').any(has_bare_capital_letter_label_in_line)
}

/// True if `text` contains any of RFC-082 Amendment A3 §3's label
/// shapes (RFC-082 Amendment A1 §3's original five, minus the bare
/// `D<n>` special case, plus the spelled-out finding keyword and the
/// one general bare-capital-letter rule that now covers `D<n>`, `F<n>`,
/// `R<n>`, `S<n>`, `C<n>` and any other letter uniformly).
fn has_label(text: &str) -> bool {
    has_amendment_label(text)
        || has_section_mark(text)
        || has_stage_label(text)
        || has_handoff_section_mark(text)
        || has_finding_label(text)
        || has_bare_capital_letter_label(text)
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

fn write_temp_file(name: &str, content: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("create temp dir");
    std::fs::write(dir.path().join(name), content).expect("write temp file");
    dir
}

/// Tests on [`unanchored_label_violations_in_file`] — RFC-082 Amendment
/// A1/A2 §3's label-anchoring checks.
mod labels;

/// Tests on [`violations_in_file`] — RFC-082 D5/Amendment A1/A2 §1's
/// private-document-citation checks, and the self-matching proof that
/// exercises both.
mod private_citations;
