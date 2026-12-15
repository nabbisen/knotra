//! RFC-081 D5: every [`knotra_vcs::RecoveryHint`] this codebase builds
//! names which situation it is, through `situation_kind`. The field is
//! `Option` only so a History file written before this field existed
//! (RFC-081 S6) still loads with `None` — a freshly *constructed* hint
//! must never be the same gap by omission. `#[serde(default)]` makes a
//! missing field silently become `None` at compile time, so nothing else
//! would catch a new construction site that forgets it.
//!
//! Text-scanning, not a real parser — the same tradeoff every guard in
//! this project accepts (`stash_guard.rs`, `process_command_guard.rs`).
//! Scans every `.rs` file under `crates/` (cross-crate: construction
//! sites live in both `knotra-vcs` and `knotra-app`), finds each
//! `RecoveryHint {` that is a construction (not the struct's own
//! definition, excluded by the `struct` keyword immediately before it),
//! and checks that its balanced `{...}` body contains `situation_kind:`.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests {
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

    /// `crates/`, resolved from this crate's own manifest directory —
    /// the same resolution `process_command_guard.rs`'s own
    /// `crates_dir()` uses, so both `knotra-vcs` and `knotra-app`
    /// construction sites are seen.
    fn crates_dir() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    fn is_scan_target(path: &std::path::Path) -> bool {
        !path.ends_with("recovery_hint_guard.rs")
    }

    /// Byte range `[open, close]` of the `{`/matching `}` for each
    /// `RecoveryHint {` in `source` that is a construction, not the
    /// struct's own `pub struct RecoveryHint {` definition (excluded by
    /// checking for `struct` immediately before the name on the same
    /// line — the only place that word appears next to it).
    fn construction_braces(source: &str) -> Vec<(usize, usize)> {
        const NEEDLE: &str = "RecoveryHint {";
        let mut sites = Vec::new();
        let mut from = 0;
        while let Some(rel) = source[from..].find(NEEDLE) {
            let name_idx = from + rel;
            let open_idx = name_idx + NEEDLE.len() - 1;
            let line_start = source[..name_idx].rfind('\n').map_or(0, |p| p + 1);
            let prefix = source[line_start..name_idx].trim_end();
            let is_definition = prefix.ends_with("struct");
            from = open_idx + 1;
            if is_definition {
                continue;
            }

            let mut depth = 1i32;
            let mut close_idx = None;
            for (offset, ch) in source[open_idx + 1..].char_indices() {
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            close_idx = Some(open_idx + 1 + offset);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if let Some(close_idx) = close_idx {
                sites.push((open_idx, close_idx));
                from = close_idx + 1;
            }
        }
        sites
    }

    #[test]
    fn every_recovery_hint_construction_names_its_situation() {
        let dir = crates_dir();
        let files = rust_files_under(&dir);
        assert!(
            files.len() > 90,
            "found only {} .rs files under {} -- path resolution is broken \
             (expected 90+ across all three crates), not that nothing needed checking",
            files.len(),
            dir.display()
        );

        let mut checked_sites = 0usize;
        let mut violations: Vec<String> = Vec::new();
        for file in files.iter().filter(|f| is_scan_target(f)) {
            let Ok(source) = std::fs::read_to_string(file) else {
                continue;
            };
            if !source.contains("RecoveryHint {") {
                continue;
            }
            let rel = file
                .strip_prefix(&dir)
                .unwrap_or(file)
                .to_string_lossy()
                .replace('\\', "/");

            for (open_idx, close_idx) in construction_braces(&source) {
                checked_sites += 1;
                let body = &source[open_idx..=close_idx];
                // `situation_kind: Some(...)`, not merely present — a
                // freshly constructed hint passing `None` is exactly the
                // gap this guard exists to catch (S6 reserves `None` for
                // a hint loaded from a History file written before this
                // field existed, never for a new one).
                if !body.contains("situation_kind: Some(") {
                    let line = source[..open_idx].matches('\n').count() + 1;
                    violations.push(format!("{rel}:{line}"));
                }
            }
        }

        assert!(
            checked_sites > 0,
            "found zero RecoveryHint construction sites -- the scan itself is broken, \
             not that nothing needed checking"
        );
        assert!(
            violations.is_empty(),
            "RecoveryHint constructed without naming a situation_kind (RFC-081 D5) -- \
             the UI cannot render this hint in the user's own language without one:\n\
             {violations:#?}"
        );
    }
}
