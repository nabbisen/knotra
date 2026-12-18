fn view_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/view")
}

/// Every real `dialog_footer(` call site in `source` — the line
/// itself, not counting this file's own doc comment above (under
/// `src/`, not `src/view/`, so `view_dir()` never walks into it) or
/// `knotra-ui`'s own definition (a different crate, never under
/// `knotra-app/src/view/`).
fn dialog_footer_call_count(source: &str) -> usize {
    source
        .lines()
        .filter(|line| line.contains("dialog_footer("))
        .count()
}

/// Hand-maintained half, restated here as a bare count — this
/// guard's real job (per the module doc above) is confirming the
/// style of what each call passes as `cancel`, verified by eye once;
/// what a scan *can* cheaply keep honest going forward is that no
/// call site was added or removed since that review without this
/// count changing too.
const EXPECTED_DIALOG_FOOTER_CALL_COUNT: usize = 23;

#[test]
fn every_dialog_footer_call_site_was_counted_in_the_module_doc() {
    let mut total = 0;
    for file in crate::tests::source_files::implementation_source_files(&view_dir()) {
        let Ok(source) = std::fs::read_to_string(&file) else {
            continue;
        };
        total += dialog_footer_call_count(&source);
    }
    assert_eq!(
        total, EXPECTED_DIALOG_FOOTER_CALL_COUNT,
        "found {total} real `dialog_footer(` call sites under view/, \
         expected {EXPECTED_DIALOG_FOOTER_CALL_COUNT} (this module's own \
         doc comment enumerates them by name) — a call site was added \
         or removed without updating that enumeration and its own \
         by-eye ghost-style review"
    );
}
