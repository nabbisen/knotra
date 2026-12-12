//! RFC-073 A8 handoff D22: `docs/src/reference/glossary.md`'s status
//! vocabulary table names each term's own catalog key and its Japanese
//! text, so this reads the table back against the live catalog — the
//! instrument the handoff itself asks for, so a renamed term cannot
//! silently drift from what the glossary says again.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests {
    use knotra_ui::i18n::{Catalog, Locale};

    struct GlossaryRow {
        line: usize,
        term: String,
        // `Catalog::t`/`contains_key` take `Key = &'static str`; leaking
        // this one short, test-only string is simpler than widening that
        // API just for a guard that runs once per test process.
        key: &'static str,
        japanese: String,
    }

    fn repo_root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// Every bold-term row of the table's first four columns: `| **Term**
    /// | Meaning | `key` | 日本語 |` — the only rows that carry a catalog
    /// key at all, so this is also what tells them apart from the page's
    /// second (Generic/Git/jj) table.
    fn glossary_rows(source: &str) -> Vec<GlossaryRow> {
        let mut rows = Vec::new();
        for (zero_based_line, line) in source.lines().enumerate() {
            let line = line.trim();
            if !line.starts_with("| **") {
                continue;
            }
            let cells: Vec<&str> = line
                .trim_start_matches('|')
                .trim_end_matches('|')
                .split('|')
                .map(str::trim)
                .collect();
            let [term_cell, _meaning, key_cell, japanese_cell] = cells[..] else {
                continue;
            };
            let term = term_cell.trim_start_matches("**").trim_end_matches("**");
            let Some(key) = key_cell
                .strip_prefix('`')
                .and_then(|rest| rest.strip_suffix('`'))
            else {
                continue;
            };
            rows.push(GlossaryRow {
                line: zero_based_line + 1,
                term: term.to_owned(),
                key: Box::leak(key.to_owned().into_boxed_str()),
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
    #[test]
    fn glossary_terms_match_the_live_catalog_in_both_languages() {
        let path = repo_root().join("docs/src/reference/glossary.md");
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("{} must exist", path.display()));
        let rows = glossary_rows(&source);
        assert!(
            rows.len() >= 10,
            "the glossary's first table should have held onto at least its old ten rows plus \
             D21's two new ones; parsed only {}",
            rows.len()
        );

        let en = Catalog::for_locale(Locale::En);
        let ja = Catalog::for_locale(Locale::Ja);

        let mut mismatches = Vec::new();
        for row in &rows {
            if !en.contains_key(row.key) {
                mismatches.push(format!(
                    "glossary.md:{} — `{}` is not a real catalog key",
                    row.line, row.key
                ));
                continue;
            }
            let catalog_en = en.t(row.key);
            if catalog_en != row.term {
                mismatches.push(format!(
                    "glossary.md:{} — English column says {:?}, `{}` reads {catalog_en:?}",
                    row.line, row.term, row.key
                ));
            }
            let catalog_ja = ja.t(row.key);
            if catalog_ja != row.japanese {
                mismatches.push(format!(
                    "glossary.md:{} — 日本語 column says {:?}, `{}` reads {catalog_ja:?}",
                    row.line, row.japanese, row.key
                ));
            }
        }

        assert!(
            mismatches.is_empty(),
            "the glossary's table has fallen out of step with the live catalog \
             (crates/knotra-ui/src/i18n.rs): {mismatches:#?}"
        );
    }
}
