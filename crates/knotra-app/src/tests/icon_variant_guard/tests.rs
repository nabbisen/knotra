/// Copied from `process_command_guard.rs`'s own `rust_files_under`,
/// matching this project's established precedent of a small
/// hand-rolled walk per guard rather than a shared helper.
fn rust_files_under(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return files;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(rust_files_under(&path));
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    files
}

/// `crates/`, resolved from this crate's own manifest directory — the
/// same resolution `process_command_guard.rs`'s own `crates_dir()` uses.
fn crates_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// `//`, `///`, `//!` comment lines replaced by spaces of the same
/// length, so a doc comment's own prose (which names these variants in
/// backticks) is never mistaken for a real construction, while byte
/// offsets — and so line numbers — are preserved. Copied from
/// `process_command_guard.rs`'s own `blank_comment_lines`.
fn blank_comment_lines(source: &str) -> String {
    source
        .lines()
        .map(|line| {
            if line.trim_start().starts_with("//") {
                " ".repeat(line.len())
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every `Icon::<Name>` substring found in `text`, with `<Name>`
/// captured as the longest run of identifier characters right after
/// `Icon::`. Matches both `snora::Icon::Lucide` and a bare
/// `Icon::Lucide` reached through a `use` import, which is all this
/// needs: it only ever looks for a variant's own name, never the path
/// in front of it.
fn icon_variant_names(text: &str) -> Vec<String> {
    let prefix = "Icon::";
    text.match_indices(prefix)
        .filter_map(|(i, _)| {
            let rest = &text[i + prefix.len()..];
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            // A variant name starts with an uppercase letter — excludes
            // false positives like a hypothetical `icon::icon_element`
            // path segment, which `Icon::` itself (capital I) already
            // rules out, but kept for an empty capture too (e.g.
            // `Icon::` at end of file).
            name.chars()
                .next()
                .filter(char::is_ascii_uppercase)
                .map(|_| name)
        })
        .collect()
}

/// `colored_icon_element`'s own body in `widget/icon.rs`, as source
/// text — from its signature's opening `{` to the matching closing
/// `}`, tracked by brace depth so nothing outside the function (not
/// even an adjacent doc comment or the next item) is ever included.
fn colored_icon_element_body() -> String {
    let path = crates_dir().join("knotra-ui/src/widget/icon.rs");
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let text = blank_comment_lines(&text);

    let sig = "fn colored_icon_element";
    let sig_at = text.find(sig).unwrap_or_else(|| {
        panic!(
            "found no `{sig}` in {} — it must have moved or been renamed",
            path.display()
        )
    });
    let open_brace = text[sig_at..].find('{').unwrap_or_else(|| {
        panic!(
            "found `{sig}` in {} but no opening `{{` after it",
            path.display()
        )
    }) + sig_at;

    let mut depth = 0usize;
    let mut end = None;
    for (offset, ch) in text[open_brace..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(open_brace + offset + 1);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = end.unwrap_or_else(|| {
        panic!(
            "`{sig}`'s opening `{{` in {} is never closed — brace count never returned to zero",
            path.display()
        )
    });
    text[open_brace..end].to_owned()
}

/// The variant names `colored_icon_element`'s own match gives a
/// dedicated, non-wildcard arm — read from that function's body alone,
/// the single place this guard trusts.
fn handled_variants() -> std::collections::BTreeSet<String> {
    icon_variant_names(&colored_icon_element_body())
        .into_iter()
        .collect()
}

#[test]
fn every_constructed_icon_variant_has_its_own_arm() {
    let handled = handled_variants();
    assert!(
        !handled.is_empty(),
        "found no Icon::<Variant> arms in colored_icon_element's body — \
         it must have moved, been renamed, or lost its named arms"
    );

    let mut unhandled = Vec::new();
    for file in rust_files_under(&crates_dir()) {
        let text = std::fs::read_to_string(&file)
            .unwrap_or_else(|e| panic!("read {}: {e}", file.display()));
        for variant in icon_variant_names(&blank_comment_lines(&text)) {
            if !handled.contains(&variant) {
                unhandled.push(format!("{}: Icon::{variant}", file.display()));
            }
        }
    }

    assert!(
        unhandled.is_empty(),
        "colored_icon_element's match in widget/icon.rs has no dedicated arm for:\n{}\n\
         -- it would silently draw the wildcard arm's fallback glyph instead",
        unhandled.join("\n")
    );
}
