//! RFC-073 A8 handoff D22: `docs/src/reference/glossary.md`'s status
//! vocabulary table names each term's own catalog key and its Japanese
//! text, so this reads the table back against the live catalog — the
//! instrument the handoff itself asks for, so a renamed term cannot
//! silently drift from what the glossary says again.
//!
//! Amendment A3 §2 (Review 372 R4): the original version of this guard
//! `continue`d past any row it could not parse — including every row whose
//! key column held `—` rather than a backtick-quoted key, which is exactly
//! the shape "the list" (no catalog key of its own) needs, so that one row
//! type was silently untested from the start. A row must now either parse
//! into a real catalog match or fail the test; `—` is accepted only for
//! the one term that has no key.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests {
    use knotra_ui::i18n::{Catalog, Locale};

    struct GlossaryRow {
        line: usize,
        term: String,
        // `None` only for "the list", the one term D22 says has no catalog
        // key of its own. `Catalog::t`/`contains_key` take `Key =
        // &'static str`; leaking this one short, test-only string is
        // simpler than widening that API just for a guard that runs once
        // per test process.
        key: Option<&'static str>,
        japanese: String,
    }

    fn repo_root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// Every bold-term row of the table's first four columns: `| **Term**
    /// | Meaning | `key` | 日本語 |` — the only rows that carry a catalog
    /// key at all, so this is also what tells them apart from the page's
    /// second (Generic/Git/jj) table. Any such row that does not parse —
    /// wrong column count, a term that is not bold, or a key column that
    /// is neither a backtick-quoted key nor `—` — panics rather than being
    /// skipped.
    fn glossary_rows(source: &str) -> Vec<GlossaryRow> {
        let mut rows = Vec::new();
        for (zero_based_line, line) in source.lines().enumerate() {
            let trimmed = line.trim();
            if !trimmed.starts_with("| **") {
                continue;
            }
            let line_no = zero_based_line + 1;
            let cells: Vec<&str> = trimmed
                .trim_start_matches('|')
                .trim_end_matches('|')
                .split('|')
                .map(str::trim)
                .collect();
            let [term_cell, _meaning, key_cell, japanese_cell] = cells[..] else {
                panic!(
                    "glossary.md:{line_no} looks like a term row but does not have exactly \
                     four columns: {trimmed:?}"
                );
            };
            let term = term_cell
                .strip_prefix("**")
                .and_then(|rest| rest.strip_suffix("**"))
                .unwrap_or_else(|| {
                    panic!("glossary.md:{line_no} — term column {term_cell:?} is not bold")
                });
            let key = if key_cell == "—" {
                None
            } else {
                let key = key_cell
                    .strip_prefix('`')
                    .and_then(|rest| rest.strip_suffix('`'))
                    .unwrap_or_else(|| {
                        panic!(
                            "glossary.md:{line_no} — key column {key_cell:?} is neither a \
                             backtick-quoted catalog key nor `—`"
                        )
                    });
                Some(&*Box::leak(key.to_owned().into_boxed_str()))
            };
            rows.push(GlossaryRow {
                line: line_no,
                term: term.to_owned(),
                key,
                japanese: japanese_cell.to_owned(),
            });
        }
        rows
    }

    /// **Seen failing first**: with `tier.loading`'s row's own term
    /// changed from "Loading" to "Loading…" (a deliberate, one-character
    /// mismatch against the live catalog's "Loading"), this test failed
    /// with exactly that row named in its message; reverted immediately
    /// after, confirming the check is real, not a pass by omission.
    ///
    /// **Seen failing again**, for Amendment A3 §2's own rewrite: a row's
    /// key column temporarily holding `??` (neither backtick-quoted nor
    /// `—`) panicked with that row's own line number, rather than being
    /// silently skipped the way the original version would have; reverted
    /// before this commit.
    #[test]
    fn glossary_terms_match_the_live_catalog_in_both_languages() {
        let path = repo_root().join("docs/src/reference/glossary.md");
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("{} must exist", path.display()));
        let rows = glossary_rows(&source);
        assert!(
            rows.len() >= 24,
            "the glossary's first table should have held onto its old twelve rows (ten plus \
             D21's two) plus Amendment A3 §2's own twelve D19/D20 names; parsed only {}",
            rows.len()
        );

        let en = Catalog::for_locale(Locale::En);
        let ja = Catalog::for_locale(Locale::Ja);

        let mut no_key_rows = Vec::new();
        let mut mismatches = Vec::new();
        for row in &rows {
            let Some(key) = row.key else {
                no_key_rows.push(row.line);
                if row.term != "the list" {
                    mismatches.push(format!(
                        "glossary.md:{} — only \"the list\" may use `—` in the key column (no \
                         catalog key of its own); {:?} has none",
                        row.line, row.term
                    ));
                }
                continue;
            };
            if !en.contains_key(key) {
                mismatches.push(format!(
                    "glossary.md:{} — `{key}` is not a real catalog key",
                    row.line
                ));
                continue;
            }
            // D20's own "Shared source:" ends every row label in a colon
            // the glossary's own Term column does not repeat — ignored
            // here, on either side of the comparison, per Amendment A3 §2.
            let catalog_en = en.t(key).trim_end_matches(':');
            if catalog_en != row.term {
                mismatches.push(format!(
                    "glossary.md:{} — English column says {:?}, `{key}` reads {catalog_en:?}",
                    row.line, row.term
                ));
            }
            let catalog_ja = ja.t(key).trim_end_matches(':');
            if catalog_ja != row.japanese {
                mismatches.push(format!(
                    "glossary.md:{} — 日本語 column says {:?}, `{key}` reads {catalog_ja:?}",
                    row.line, row.japanese
                ));
            }
        }

        assert_eq!(
            no_key_rows.len(),
            1,
            "exactly one row (\"the list\") should use `—` in the key column; found it at \
             line(s) {no_key_rows:?}"
        );
        assert!(
            mismatches.is_empty(),
            "the glossary's table has fallen out of step with the live catalog \
             (crates/knotra-ui/src/i18n.rs): {mismatches:#?}"
        );
    }
}
