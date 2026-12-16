//! Task 144 §3: fills named placeholders in a catalog template string,
//! generalizing `add_project_modal::compose_count`'s own single `{n}` case
//! (RFC-076 stage 2 §7) to any named set a template needs (`{n}`, `{name}`,
//! `{done}`, `{failed}`, `{skipped}`, …). The catalog holds one whole
//! sentence per locale; a call site never concatenates translated fragments
//! itself.

/// Groups `n`'s digits by thousands with `,` — unchanged from
/// `add_project_modal`'s own helper of the same name, moved here so every
/// placeholder fill (not only `{n}`) can share it.
pub(crate) fn group_thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    grouped.chars().rev().collect()
}

/// Replaces each `{name}` in `template` with its given value, one pair at a
/// time. A name that does not occur in `template` is a no-op for that pair
/// — `shortcuts_overlay.rs` relies on this to fill the same `{or}` pair
/// across rows whose own `keys` template may or may not carry it.
pub(crate) fn fill(template: &str, placeholders: &[(&str, &str)]) -> String {
    let mut out = template.to_owned();
    for (name, value) in placeholders {
        out = out.replacen(&format!("{{{name}}}"), value, 1);
    }
    out
}

/// Joins a list of already-displayed items with `separator` — Task 145 §4:
/// every list a user reads routes through this, so the separator is a
/// catalog value a call site passes in (`state.t("plain.list_separator")`),
/// never a literal `", "` written here or at the call site. `catalog_
/// sentence_guard.rs`'s own extended scan is what keeps a future call site
/// from reintroducing the literal this replaces.
pub(crate) fn join_list<T: AsRef<str>>(items: &[T], separator: &str) -> String {
    items
        .iter()
        .map(AsRef::as_ref)
        .collect::<Vec<_>>()
        .join(separator)
}

#[cfg(test)]
mod tests;
