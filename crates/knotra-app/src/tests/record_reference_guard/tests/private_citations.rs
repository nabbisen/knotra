use super::*;

/// RFC-082 D5's guard, extended by Amendment A4 to every file Git
/// tracks (the module doc comment's scope note), by Amendment A1 §2 to
/// also catch an old, pre-`rfcs/handoffs/` numbered handoff citation,
/// and by Amendment A4 §2 to a citation split across a line end and a
/// private-request number. A clean run proves the record-cleaning
/// stages actually finished; the planted-violation tests below prove
/// this test would have caught it if they had not.
#[test]
fn no_tracked_file_cites_a_private_document() {
    let mut violations = Vec::new();
    for file in tracked_files() {
        violations.extend(violations_in_file(&file));
    }

    assert!(
        violations.is_empty(),
        "{} tracked file(s) cite a private document (RFC-082 D3) — \
         remove the citation if the point stands without it, restate it in plain words, \
         or point at a public RFC/handoff instead:\n{violations:#?}",
        violations.len()
    );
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
    let content = format!("/// {keyword} 241: the owner's own finding.\n");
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

/// **Planted violation, class 1d: a bare document number** (no keyword
/// before it, unlike classes 1-1c above) **immediately followed by a
/// marker** — RFC-082 Amendment A2 §1's three shapes, all three on
/// purpose in the one fixture: `correcting`, the spelled-out finding
/// keyword, and a bare `F<n>`.
#[test]
fn catches_a_planted_bare_document_number_citation() {
    let correcting = correcting_marker();
    let finding = finding_keyword();
    let bare_f_number = format!("{}{}", "30", "3");
    let bare_f_label = format!("{}{}", "F", "2");
    let content = format!(
        "// the null SHA (097 {correcting} 095 {finding} 1). Also seen\n\
         // bare, as in the earlier note {bare_f_number} {bare_f_label} above.\n"
    );
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert!(
        violations.iter().any(|v| v.contains("097")),
        "expected a bare-number violation for 097 (correcting shape): {violations:#?}"
    );
    assert!(
        violations.iter().any(|v| v.contains("095")),
        "expected a bare-number violation for 095 ({finding} shape): {violations:#?}"
    );
    assert!(
        violations.iter().any(|v| v.contains(&bare_f_number)),
        "expected a bare-number violation for the bare-F<n> shape: {violations:#?}"
    );
}

/// **Planted pass: a number directly after `RFC-`** is a real public
/// citation, not RFC-082 Amendment A2 §1's bare-number shape, and must
/// never be flagged even when a marker happens to follow it.
#[test]
fn does_not_flag_a_number_directly_after_rfc_dash() {
    let content = "// RFC-075 §2: an ordinary public section reference.\n".to_string();
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert!(
        violations.is_empty(),
        "a number right after `RFC-` must not be flagged: {violations:#?}"
    );
}

/// **Planted violation, class 1e: the `DEC-`/`N-` private identifiers**
/// RFC-082 Amendment A2 §1's fourth and fifth shapes name — neither
/// reachable in this repository.
#[test]
fn catches_a_planted_dec_and_n_dash_citation() {
    let dec = dec_marker();
    let n_dash = n_dash_marker();
    let content = format!("// settled by {dec}007, corrected later by {n_dash}9.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert!(
        violations.iter().any(|v| v.contains(&format!("{dec}007"))),
        "expected a {dec} violation: {violations:#?}"
    );
    assert!(
        violations.iter().any(|v| v.contains(&format!("{n_dash}9"))),
        "expected a {n_dash} violation: {violations:#?}"
    );
}

/// **Planted violation, class 1f: a backtick-quoted three-digit
/// number** — RFC-082 Amendment A3 §1's shape, always a citation
/// regardless of what follows it. Built from parts so this file never
/// spells the number out as one piece, the same discipline every other
/// planted fixture in this guard already follows.
#[test]
fn catches_a_planted_backtick_quoted_number_citation() {
    let number = format!("{}{}", "12", "9");
    let content = format!("// deferred from Stage 1 (`{number}`) until Stage 5.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&number));
}

/// **Planted pass: `N-` inside an ordinary identifier** is not this
/// shape — only a standalone `N-<n>` is, per
/// [`dangling_identifier_matches`]'s own word-boundary check.
#[test]
fn does_not_flag_n_dash_inside_an_ordinary_word() {
    let content = "// see the MAIN-9 branch for the baseline.\n".to_string();
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert!(
        violations.is_empty(),
        "N- inside a longer identifier must not be flagged: {violations:#?}"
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

/// **Planted violation, class 1g: a citation split across a line end**,
/// in a `///` doc comment — RFC-082 Amendment A4 §2's own shape, the
/// keyword ending one line and its number starting the next.
#[test]
fn catches_a_planted_citation_split_across_a_line_end_in_a_doc_comment() {
    let keyword = review_keyword();
    let number = format!("{}{}", "21", "9");
    let content = format!("/// settled by the owner's own {keyword}\n/// {number}'s own ruling.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&format!("{keyword} {number}")));
    assert!(violations[0].starts_with(&format!("{}:1", path.display())));
}

/// **Planted violation, class 1g, a `#` comment** — the same split shape,
/// the continuation line marked the way a TOML or YAML comment would be.
#[test]
fn catches_a_planted_citation_split_across_a_line_end_in_a_hash_comment() {
    let keyword = report_keyword();
    let number = format!("{}{}", "33", "0");
    let content = format!("# the finding is in the owner's own {keyword}\n# {number} draft.\n");
    let dir = write_temp_file("planted.toml", &content);
    let path = dir.path().join("planted.toml");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&format!("{keyword} {number}")));
}

/// **Planted violation, class 1g, a Markdown paragraph** — no comment
/// marker at all; the continuation line's own text starts right at its
/// first column.
#[test]
fn catches_a_planted_citation_split_across_a_line_end_in_a_markdown_paragraph() {
    let keyword = task_keyword();
    let number = format!("{}{}", "14", "0");
    let content = format!("See the owner's own private {keyword}\n{number} for the background.\n");
    let dir = write_temp_file("planted.md", &content);
    let path = dir.path().join("planted.md");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&format!("{keyword} {number}")));
}

/// **Planted violation, class 1g, a Markdown quote** — the continuation
/// line marked with `>`.
#[test]
fn catches_a_planted_citation_split_across_a_line_end_in_a_markdown_quote() {
    let keyword = handoff_keyword();
    let number = format!("{}{}", "05", "8");
    let content = format!("> noted in the old {keyword}\n> {number} record.\n");
    let dir = write_temp_file("planted.md", &content);
    let path = dir.path().join("planted.md");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&format!("{keyword} {number}")));
}

/// **Planted pass: a keyword at a line's end followed by an ordinary
/// word** on the next line, not a number — must not be flagged just
/// because the keyword happens to end a line.
#[test]
fn does_not_flag_a_keyword_at_a_line_end_followed_by_an_ordinary_word() {
    let keyword = review_keyword();
    let content = format!("// scheduled for next week's {keyword}\n// meeting with the team.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert!(
        violations.is_empty(),
        "an ordinary word after a line-ending keyword must not be flagged: {violations:#?}"
    );
}

/// **Planted pass: a keyword at a line's end followed by a number of
/// one or two digits** — too short to be this shape, the same floor
/// [`keyword_number_matches`] already holds same-line citations to.
#[test]
fn does_not_flag_a_keyword_at_a_line_end_followed_by_a_short_number() {
    let keyword = task_keyword();
    let content = format!("// there were only two items left for {keyword}\n// 42 to cover.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert!(
        violations.is_empty(),
        "a one- or two-digit number after a line-ending keyword must not be flagged: \
         {violations:#?}"
    );
}

/// **Planted violation, class 1h: a private-request citation** — RFC-082
/// Amendment A4's fifth keyword, alongside developer-task, internal-
/// review, internal-report and old-handoff numbers.
#[test]
fn catches_a_planted_request_number_citation() {
    let keyword = request_keyword();
    let content = format!("// filed as {keyword} 219 and still open.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&format!("{keyword} 219")));
}

/// **Planted violation, RFC-082 stage 3 Amendment A1 §2, row 1:** a
/// backtick, then the number, then a space and a section label, all
/// inside one more pair of backticks — `` K `NNN L1` `` on one line.
#[test]
fn catches_a_planted_citation_with_a_backtick_before_the_number() {
    let keyword = review_keyword();
    let number = format!("{}{}", "33", "1");
    let content = format!("// cited in {keyword} `{number} L1` above.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&format!("{keyword} `{number}")));
}

/// **Planted violation, row 2a:** a `#` mark directly before the number,
/// `K #NNN`, on one line.
#[test]
fn catches_a_planted_citation_with_a_hash_mark_before_the_number() {
    let keyword = report_keyword();
    let number = format!("{}{}", "44", "2");
    let content = format!("// see {keyword} #{number} for detail.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&format!("{keyword} #{number}")));
}

/// **Planted violation, row 2b:** bold marks around the number,
/// `K **NNN**`, on one line.
#[test]
fn catches_a_planted_citation_with_bold_marks_around_the_number() {
    let keyword = task_keyword();
    let number = format!("{}{}", "55", "3");
    let content = format!("// flagged in {keyword} **{number}** today.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&format!("{keyword} **{number}")));
}

/// **Planted violation, RFC-082 stage 3 Amendment A1 §2, row 3:** split
/// across a line end, the continuation line itself starting with a
/// comment mark *and* a backtick before its number, a trailing section
/// mark and closing punctuation after that.
#[test]
fn catches_a_planted_citation_split_with_a_backtick_on_the_continuation_line() {
    let keyword = handoff_keyword();
    let number = format!("{}{}", "66", "4");
    let content = format!("/// no record of this one ({keyword}\n/// `{number} L1`).\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&format!("{keyword} {number}")));
}

/// **Planted violation, row 4:** split across a line end, both lines
/// doubly quoted — `` > > … K ``, then `` > > NNN ``.
#[test]
fn catches_a_planted_citation_split_across_a_doubly_quoted_line_end() {
    let keyword = task_keyword();
    let number = format!("{}{}", "77", "5");
    let content = format!("> > noted under {keyword}\n> > {number} itself.\n");
    let dir = write_temp_file("planted.md", &content);
    let path = dir.path().join("planted.md");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&format!("{keyword} {number}")));
}

/// **Planted violation, row 5:** split across a line end, the keyword
/// itself wrapped in bold marks — `` **K** ``, then a bare `NNN`.
#[test]
fn catches_a_planted_citation_split_with_the_keyword_in_bold() {
    let keyword = review_keyword();
    let number = format!("{}{}", "88", "6");
    let content = format!("**{keyword}**\n{number} is the number.\n");
    let dir = write_temp_file("planted.md", &content);
    let path = dir.path().join("planted.md");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].contains(&format!("{keyword} {number}")));
}

/// **Planted pass, RFC-082 stage 3 Amendment A1 §2:** `` K `word` `` —
/// the marks around a word that is not a number must still not be
/// flagged, even once marks between the keyword and a number are
/// ignored.
#[test]
fn does_not_flag_a_keyword_followed_by_a_backtick_quoted_word() {
    let keyword = report_keyword();
    let content = format!("// cited the {keyword} `word` style.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = violations_in_file(&path);
    assert!(
        violations.is_empty(),
        "a backtick-quoted word, not a number, must not be flagged: {violations:#?}"
    );
}

/// RFC-082 Amendment A4 §2: a tracked path the working tree does not
/// have (someone may be deleting it) is skipped, not a violation.
#[test]
fn skips_a_tracked_path_the_working_tree_does_not_have() {
    let dir = tempfile::tempdir().expect("create temp dir");
    let path = dir.path().join("gone.rs");

    let violations = violations_in_file(&path);
    assert!(
        violations.is_empty(),
        "a missing file must be skipped, not a violation: {violations:#?}"
    );
}

/// RFC-082 stage 3 Amendment A1 §1: any read error other than a missing
/// file is itself a violation, named with the error — not only a
/// non-UTF-8 file. A directory needs no special file permissions to
/// prove this: reading one as a file fails on Linux, macOS and Windows
/// alike, with an error that is not "not found".
#[test]
fn flags_a_path_that_is_a_directory() {
    let dir = tempfile::tempdir().expect("create temp dir");
    let sub = dir.path().join("planted_dir");
    std::fs::create_dir(&sub).expect("create dir");

    let violations = violations_in_file(&sub);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
    assert!(violations[0].starts_with(&sub.display().to_string()));
}

/// RFC-082 Amendment A4 §2: a file that is not UTF-8 text, and is not a
/// known image type, is itself a violation — named directly, since this
/// guard cannot read its text either way.
#[test]
fn flags_a_non_utf8_file_that_is_not_a_known_image_type() {
    let dir = tempfile::tempdir().expect("create temp dir");
    let path = dir.path().join("planted.bin");
    std::fs::write(&path, [0xff, 0xfe, 0x00, 0xff]).expect("write temp file");

    let violations = violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "a non-UTF-8, non-image file must be flagged and named: {violations:#?}"
    );
    assert!(violations[0].starts_with(&path.display().to_string()));
}

/// RFC-082 Amendment A4 §2: a non-UTF-8 `.png` file is skipped, not a
/// violation — the one exception [`flags_a_non_utf8_file_that_is_not_a_known_image_type`]
/// carves out.
#[test]
fn skips_a_non_utf8_png_file() {
    let dir = tempfile::tempdir().expect("create temp dir");
    let path = dir.path().join("planted.png");
    std::fs::write(
        &path,
        [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0xff],
    )
    .expect("write temp file");

    let violations = violations_in_file(&path);
    assert!(
        violations.is_empty(),
        "a non-UTF-8 .png file must be skipped: {violations:#?}"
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

/// This guard's own source files, already in scope (they live under
/// `crates/`), produce no violations — the self-matching claim in the
/// module doc comment, checked directly rather than only asserted.
/// Walked recursively: this guard's own tests now span a subdirectory,
/// not just the files directly inside `record_reference_guard/`.
#[test]
fn the_guards_own_source_files_are_clean() {
    let own_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/record_reference_guard");
    let module_file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/record_reference_guard.rs");
    let mut violations = violations_in_file(&module_file);
    violations.extend(unanchored_label_violations_in_file(&module_file));
    let mut own_files = Vec::new();
    collect_recursive(&own_dir, &mut own_files);
    assert!(
        own_files.len() > 1,
        "{} must exist and hold more than one file -- path resolution is broken",
        own_dir.display()
    );
    for file in own_files {
        violations.extend(violations_in_file(&file));
        violations.extend(unanchored_label_violations_in_file(&file));
    }
    assert!(
        violations.is_empty(),
        "this guard's own source must never match its own patterns: {violations:#?}"
    );
}
