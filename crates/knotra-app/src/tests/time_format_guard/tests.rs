fn scan_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/view")
}

/// `view/time.rs` is the one file genuinely allowed to call
/// `.strftime(` directly — `format`'s own two call sites there
/// (`ts.to_zoned(tz.clone()).strftime(pattern)` and
/// `ts.strftime(pattern)`) are real, non-test implementation code, not
/// a doc comment or a test fixture — the single helper every other
/// view must go through instead (Task 120 §1).
///
/// Task 154 §4: confirmed by reading `view/time.rs` itself — this is
/// not the self-describing-doc-comment false positive the shared
/// `implementation_source_files` rule already handles for a guard's
/// own moved-out `tests.rs` (`process_command_guard.rs`'s
/// `SANCTIONED`/`text_weight_guard.rs`'s `EXPECTED` are that shape);
/// `view/time.rs` is ordinary implementation source containing a real,
/// sanctioned call site, so it stays in scope unless named explicitly
/// here, the same way `process_command_guard.rs`'s own `SANCTIONED`
/// constant names `knotra-vcs/src/process.rs` as its one permitted
/// direct `Command::new`.
fn is_sanctioned(path: &std::path::Path) -> bool {
    path.ends_with("view/time.rs")
}

fn is_comment_line(trimmed: &str) -> bool {
    trimmed.starts_with("//")
}

/// `source` with every comment line replaced by spaces of the same
/// length — preserves byte offsets. Copied from the other guards.
fn blank_comment_lines(source: &str) -> String {
    source
        .lines()
        .map(|line| {
            if is_comment_line(line.trim_start()) {
                " ".repeat(line.len())
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every `.strftime(` call outside `view/time.rs`, as `file:line`.
fn find_violations(path: &std::path::Path, clean_source: &str, out: &mut Vec<String>) {
    let mut search_from = 0;
    while let Some(rel) = clean_source[search_from..].find(".strftime(") {
        let idx = search_from + rel;
        search_from = idx + 1;
        let line = clean_source[..idx].matches('\n').count() + 1;
        out.push(format!("{}:{line}", path.display()));
    }
}

/// No view in `crates/knotra-app/src/view/` calls `.strftime(` on a
/// timestamp directly — every on-screen time goes through
/// `view/time.rs::format` instead (Task 120 §1). **Seen failing
/// first**, against `e5c1ce2` (the baseline this task started from,
/// `git show e5c1ce2:crates/knotra-app/src/view/<file>` into a scratch
/// copy, reverted after): six hits, not three — `history.rs:228`
/// (`view_log_entry`'s own on-screen timestamp) and `:650`
/// (`export_text`'s copied-log one, also since routed through the
/// helper with a `None` zone, so this scan needs no exception for it);
/// `detail_panel.rs:226`/`:319` (the two production sites) *and*
/// `:432`/`:439` (that file's own pre-existing tests, which called
/// `.strftime` directly too — rewritten to call `view::time::format`
/// instead, same as the production sites).
#[test]
fn no_view_formats_a_time_itself() {
    let dir = scan_dir();
    let files = crate::tests::source_files::implementation_source_files(&dir);
    assert!(
        files.len() > 5,
        "found only {} .rs files under {} -- path resolution is broken, \
         not that nothing needed checking",
        files.len(),
        dir.display()
    );

    let mut actual: Vec<String> = Vec::new();
    for file in files.iter().filter(|f| !is_sanctioned(f)) {
        let Ok(source) = std::fs::read_to_string(file) else {
            continue;
        };
        let clean = blank_comment_lines(&source);
        find_violations(file, &clean, &mut actual);
    }

    assert!(
        actual.is_empty(),
        ".strftime(...) call(s) found outside view/time.rs -- Task 120 §1 requires \
         every on-screen time to go through view::time::format instead: {actual:?}"
    );
}
