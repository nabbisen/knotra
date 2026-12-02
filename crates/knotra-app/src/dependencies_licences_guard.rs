//! Task 139 §4: about.toml's `accepted` and deny.toml's `[licenses].allow`
//! must name the same licences, in the same order -- one list, not two
//! that drift. A licence cargo-deny allows but `cargo about generate`
//! never generates text for (or the reverse) is exactly the gap this
//! closes, and a plain equality check on the two lists, read fresh from
//! disk every run, catches either direction.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    /// The workspace root, resolved from this crate's own manifest
    /// directory -- the same resolution `process_command_guard.rs`'s own
    /// `crates_dir()` uses, one level further up (`crates/` itself, then
    /// its own parent).
    fn workspace_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
    }

    /// `table`'s own `key`, as a list of strings -- panicking with the
    /// file and key named, rather than returning a `Result`, since a
    /// malformed config here is this test's own failure to report, not a
    /// case to recover from.
    fn string_list(table: &toml::value::Table, key: &str, file: &str) -> Vec<String> {
        table
            .get(key)
            .unwrap_or_else(|| panic!("{file} has no top-level `{key}`"))
            .as_array()
            .unwrap_or_else(|| panic!("{file}'s `{key}` is not an array"))
            .iter()
            .map(|v| {
                v.as_str()
                    .unwrap_or_else(|| panic!("{file}'s `{key}` has a non-string entry"))
                    .to_owned()
            })
            .collect()
    }

    fn licenses_allow(deny_toml: &str) -> Vec<String> {
        let table: toml::value::Table = deny_toml.parse().expect("deny.toml must parse as TOML");
        let licenses = table
            .get("licenses")
            .expect("deny.toml has no [licenses] table")
            .as_table()
            .expect("deny.toml's [licenses] is not a table");
        string_list(licenses, "allow", "deny.toml")
    }

    fn about_accepted(about_toml: &str) -> Vec<String> {
        let table: toml::value::Table = about_toml.parse().expect("about.toml must parse as TOML");
        string_list(&table, "accepted", "about.toml")
    }

    #[test]
    fn about_toml_accepted_matches_deny_toml_licenses_allow() {
        let root = workspace_root();
        let deny_text = std::fs::read_to_string(root.join("deny.toml")).expect("read deny.toml");
        let about_text = std::fs::read_to_string(root.join("about.toml")).expect("read about.toml");

        let allow = licenses_allow(&deny_text);
        let accepted = about_accepted(&about_text);

        assert_eq!(
            allow, accepted,
            "deny.toml's [licenses] allow and about.toml's accepted must list the same \
             licences, in the same order -- one has drifted from the other"
        );
    }
}
