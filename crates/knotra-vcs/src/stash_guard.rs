//! RFC-081 D9 S1: "knotra runs no other `stash` subcommand on any other
//! entry, anywhere." This guard scans every `.rs` file under
//! `crates/knotra-vcs/src` for a `run_git`/`git_stdout` call whose
//! argument array starts with `"stash"`, and fails unless its shape is one
//! of the three `smart_pull` actually uses:
//!   - `["stash", "push", "-m", "knotra-smart-pull"]` — exactly this
//!     message, naming the one entry knotra will later look for by id;
//!   - `["stash", "list", ...]` — read-only;
//!   - `["stash", "pop", <slot>, ...]` with an explicit third argument
//!     (the `stash@{n}` reference) — never a bare `stash pop`, which acts
//!     on whatever is on top of the stack *now*, not necessarily the entry
//!     knotra itself just saved.
//!
//! Text-scanning, not a real parser — same tradeoff `shell_safety_guard.rs`
//! accepts, and for the same reason: a `format!`/AST-level guard would cost
//! far more than the risk of a future contributor finding a new way to
//! spell a call these patterns miss. Only `run_git(`/`git_stdout(` call
//! sites are scanned (not every bare string `"stash"` in the crate), so a
//! test fixture that merely exercises command *quoting* with a `stash`
//! example (`command_line.rs`'s `cases()`) is not a real invocation and is
//! correctly left alone — it never reaches a function that executes a
//! process.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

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

    fn src_dir() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
    }

    fn is_scan_target(path: &std::path::Path) -> bool {
        !path.ends_with("stash_guard.rs")
    }

    /// One call's argument list: the raw text between the array's `[` and
    /// its matching `]`, split on top-level commas (no nested `[`/`(` in
    /// this codebase's own call sites, so a plain split is exact here).
    fn parse_args(array_body: &str) -> Vec<String> {
        array_body
            .split(',')
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// Every `run_git(` / `git_stdout(` call's own `&[...]` argument array,
    /// found by locating each call, then the first `[` after it, then its
    /// matching `]` by bracket depth (`shell_safety_guard.rs`'s own
    /// technique for a bracketed body after a marker).
    fn git_call_arg_lists(source: &str) -> Vec<Vec<String>> {
        let mut out = Vec::new();
        for marker in ["run_git(", "git_stdout("] {
            let mut rest = source;
            while let Some(pos) = rest.find(marker) {
                let after = &rest[pos + marker.len()..];
                let Some(bracket_offset) = after.find('[') else {
                    rest = &rest[pos + marker.len()..];
                    continue;
                };
                // A `[` between the call and here that is not this call's
                // own args array (e.g. a slice index) would be a false
                // match; every real call site in this crate puts `&[` as
                // its first or second argument, immediately, so this is
                // exact in practice and re-checked by the test's own
                // assertion that it found a nonzero number of calls.
                let after_open = &after[bracket_offset + 1..];
                let mut depth = 1i32;
                let mut end = None;
                for (i, c) in after_open.char_indices() {
                    match c {
                        '[' => depth += 1,
                        ']' => {
                            depth -= 1;
                            if depth == 0 {
                                end = Some(i);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(end) = end {
                    out.push(parse_args(&after_open[..end]));
                    rest = &after_open[end + 1..];
                } else {
                    break;
                }
            }
        }
        out
    }

    fn is_allowed(args: &[String]) -> bool {
        let Some(first) = args.first() else {
            return true; // not a stash call at all
        };
        if first != "\"stash\"" {
            return true; // not a stash call at all
        }
        match args.get(1).map(String::as_str) {
            Some("\"push\"") => {
                args.len() == 4 && args[2] == "\"-m\"" && args[3] == "\"knotra-smart-pull\""
            }
            Some("\"list\"") => true,
            Some("\"pop\"") => args.len() >= 3,
            _ => false,
        }
    }

    #[test]
    fn every_stash_call_is_push_knotra_smart_pull_list_or_pop_with_a_slot() {
        let dir = src_dir();
        let files = rust_files_under(&dir);
        assert!(
            files.len() > 5,
            "found only {} .rs files under {} -- path resolution is broken",
            files.len(),
            dir.display()
        );

        let mut stash_calls_found = 0usize;
        let mut violations: Vec<String> = Vec::new();
        for file in files.iter().filter(|f| is_scan_target(f)) {
            let Ok(source) = std::fs::read_to_string(file) else {
                continue;
            };
            let rel = file.strip_prefix(&dir).unwrap_or(file).display();

            for args in git_call_arg_lists(&source) {
                if args.first().map(String::as_str) != Some("\"stash\"") {
                    continue;
                }
                stash_calls_found += 1;
                if !is_allowed(&args) {
                    violations.push(format!("{rel}: disallowed stash call: {args:?}"));
                }
            }
        }

        assert!(
            stash_calls_found >= 3,
            "expected to find smart_pull's own push/list/pop stash calls, found {stash_calls_found} \
             -- the scan itself may be broken"
        );
        assert!(
            violations.is_empty(),
            "found {} disallowed stash call(s):\n{}",
            violations.len(),
            violations.join("\n")
        );
    }
}
