use super::*;

/// RFC-082 Amendment A1 §3's guard: a label names its document. Scoped
/// to every file Git tracks by Amendment A4, same as the citation check
/// — but this check still only ever looks at comment lines in `.rs`,
/// `.toml` and `.yaml`/`.yml` files ([`is_comment_line`]), never a
/// Markdown document's own label. A clean run proves every label this
/// amendment anchored really has an RFC reachable from it; the planted
/// tests below prove this test would have caught it if one did not.
#[test]
fn no_tracked_file_has_an_unanchored_label() {
    let mut violations = Vec::new();
    for file in tracked_files() {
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

/// **Planted violation: an unanchored finding label**, the word spelled
/// out — RFC-082 Amendment A2 §2's sixth shape, no RFC named anywhere.
#[test]
fn catches_a_planted_unanchored_finding_label() {
    let finding = finding_keyword();
    let content = format!("// {finding} 2: a private finding with no RFC named.\n");
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = unanchored_label_violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
}

/// **Planted pass: an anchored bare finding label** — the shape with no
/// spelled-out "Finding" in front of it, in a block that also names the
/// RFC.
#[test]
fn does_not_flag_an_anchored_bare_finding_label() {
    let content = "// RFC-999 Amendment A2 F2: anchored right here.\n".to_string();
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = unanchored_label_violations_in_file(&path);
    assert!(
        violations.is_empty(),
        "an anchored F2 must not be flagged: {violations:#?}"
    );
}

/// **Planted pass: a keyboard key named `F6`**, not a finding label —
/// RFC-082 Amendment A3 §3's key-name exception: `F1`–`F12` on a line
/// that also mentions "key"/"bind" is never recognized as a label at
/// all, demonstrated in a file with no RFC named anywhere, so this only
/// passes because of the exception, not because of anchoring.
#[test]
fn does_not_flag_a_keyboard_key_named_f6() {
    let content =
        "// the dashboard does not bind F6 to anything today, unlike snora's F6 zone cycling.\n"
            .to_string();
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = unanchored_label_violations_in_file(&path);
    assert!(
        violations.is_empty(),
        "a keyboard key named F6, on a line that mentions binding, must not be flagged even \
         though this file names no RFC anywhere: {violations:#?}"
    );
}

/// **Planted violation: an unanchored bare `S<n>` label** — RFC-082
/// Amendment A3 §3's general rule, no RFC named anywhere.
#[test]
fn catches_a_planted_unanchored_bare_s_label() {
    let content = "// S3: a private safe-operation label with no RFC named.\n".to_string();
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = unanchored_label_violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
}

/// **Planted violation: an unanchored bare `R<n>` label** — the same
/// general rule, a two-digit number this time, no RFC named anywhere.
#[test]
fn catches_a_planted_unanchored_bare_r_label() {
    let content = "// R22: a private requirement label with no RFC named.\n".to_string();
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = unanchored_label_violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "expected exactly one violation: {violations:#?}"
    );
}

/// **Planted pass: an anchored bare `S<n>` label** — the same shape as
/// above, in a block that also names the RFC.
#[test]
fn does_not_flag_an_anchored_bare_s_label() {
    let content = "// RFC-999 S3: anchored right here.\n".to_string();
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = unanchored_label_violations_in_file(&path);
    assert!(
        violations.is_empty(),
        "an anchored S3 must not be flagged: {violations:#?}"
    );
}

/// **Planted pass: a function-key mention far from its own label, in
/// the same block but a different sentence, must not excuse a real
/// label from being checked** — RFC-082 Amendment A3 §3's own
/// motivation (`keyed.rs`'s module doc mentions "key" several lines
/// away from its own `F1`/`F2`/`F3` labels). The key mention's line
/// must not suppress detection on a different line in the same block.
#[test]
fn a_key_mention_on_one_line_does_not_excuse_an_unanchored_label_on_another() {
    let content =
        "// mentions a key binding here.\n// S3: a private label with no RFC named.\n".to_string();
    let dir = write_temp_file("planted.rs", &content);
    let path = dir.path().join("planted.rs");

    let violations = unanchored_label_violations_in_file(&path);
    assert_eq!(
        violations.len(),
        1,
        "the key mention on the first line must not suppress the S3 violation on the \
         second: {violations:#?}"
    );
}
