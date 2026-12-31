use super::*;

// ---------------------------------------------------------------------------
// RFC-090 §4/D4's own real-run proof, moved here by Amendment A1 §1 (was a
// self-skipping unit test in `command_line/tests.rs`, checking for `jj`
// itself and `return`ing — counted as "passed" in a CI run with no `jj`;
// `jj_resolve_file_command` is public, so the proof belongs with every
// other real-`jj` test, behind the one shared `require_jj_or_skip`).
// Extended by Amendment A1 §2's own "only that file" requirement: each
// fixture holds *two* conflicted files, so the root-file: form's
// selectivity (only the named one resolves) and the fallback's lack of it
// (both resolve) are both proven against a real jj, not merely asserted
// about the built string.
// ---------------------------------------------------------------------------

/// Two children of the same base, each changing both `named` and
/// `other.txt` differently, merged into one commit — the same mechanism
/// [`jj_repo_with_a_real_conflict`] uses, extended to two independently
/// conflicting files so a resolve command's own selectivity (one file
/// only, or every file) can be told apart by which one is still
/// conflicted afterward.
fn jj_repo_with_two_real_conflicts(dir: &std::path::Path, named: &str) {
    init_jj_repo(dir);
    if let Some(parent) = std::path::Path::new(named).parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(dir.join(parent)).unwrap();
    }
    fs::write(dir.join(named), "base\n").unwrap();
    fs::write(dir.join("other.txt"), "base\n").unwrap();
    jj(&["commit", "-m", "base"], dir);
    let base_id = change_id_of(dir, "@-");
    jj(&["new", &base_id], dir);
    fs::write(dir.join(named), "side-a\n").unwrap();
    fs::write(dir.join("other.txt"), "side-a\n").unwrap();
    jj(&["commit", "-m", "side-a"], dir);
    let a_id = change_id_of(dir, "@-");
    jj(&["new", &base_id], dir);
    fs::write(dir.join(named), "side-b\n").unwrap();
    fs::write(dir.join("other.txt"), "side-b\n").unwrap();
    jj(&["commit", "-m", "side-b"], dir);
    let b_id = change_id_of(dir, "@-");
    jj(&["new", &a_id, &b_id], dir);
}

fn jj_has_a_conflict_in(dir: &std::path::Path, path: &str) -> bool {
    let out = jj_command(
        &[
            "log",
            "-r",
            "@",
            "--no-graph",
            "-T",
            r#"self.conflicted_files().map(|f| f.path().display() ++ "\n").join("")"#,
        ],
        dir,
    )
    .output()
    .expect("jj log failed to spawn");
    assert!(out.status.success(), "jj log -r @ failed");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .any(|line| line == path)
}

#[test]
fn resolve_file_command_actually_resolves_only_the_named_file_through_a_real_shell() {
    if !require_jj_or_skip() {
        return;
    }

    let config_dir = tempfile::tempdir().expect("create temp dir");
    let config_path = config_dir.path().join("jj.toml");
    fs::write(&config_path, "[ui]\nmerge-editor = \":ours\"\n").unwrap();
    let config_path = config_path.to_str().unwrap().to_owned();

    for name in [
        "plain.txt",
        "with space.txt",
        "with(parens).txt",
        "with[x].txt",
        "with'quote.txt",
        "sub/plain.txt",
    ] {
        let dir = tempfile::tempdir().expect("create temp dir");
        jj_repo_with_two_real_conflicts(dir.path(), name);
        assert!(
            jj_has_a_conflict_in(dir.path(), name),
            "{name:?} should start conflicted"
        );
        assert!(
            jj_has_a_conflict_in(dir.path(), "other.txt"),
            "other.txt should start conflicted"
        );

        let command = knotra_vcs::jj_resolve_file_command(dir.path().to_str().unwrap(), name);
        let elsewhere = tempfile::tempdir().expect("create temp dir");
        let output = Command::new("sh")
            .arg("-c")
            .arg(&command)
            .current_dir(elsewhere.path())
            .env("JJ_CONFIG", &config_path)
            .output()
            .unwrap_or_else(|e| panic!("{command:?} failed to run: {e}"));
        assert!(
            output.status.success(),
            "{name:?}: {command:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        assert!(
            !jj_has_a_conflict_in(dir.path(), name),
            "{name:?} should be resolved after running {command:?}"
        );
        assert!(
            jj_has_a_conflict_in(dir.path(), "other.txt"),
            "{name:?}: only the named file should resolve, but other.txt resolved too \
             after running {command:?}"
        );
    }
}

// A literal `"` is not a valid Windows file-name byte — this proof only
// ever runs where `jj` is actually installed in CI (Linux, by design),
// but gated the same way the other real-shell proofs in this crate are,
// for a developer who happens to have `jj` on Windows too.
#[cfg(not(windows))]
#[test]
fn resolve_file_command_fallback_resolves_every_file_through_a_real_shell() {
    if !require_jj_or_skip() {
        return;
    }

    let config_dir = tempfile::tempdir().expect("create temp dir");
    let config_path = config_dir.path().join("jj.toml");
    fs::write(&config_path, "[ui]\nmerge-editor = \":ours\"\n").unwrap();
    let config_path = config_path.to_str().unwrap().to_owned();

    // A literal `"` forces the plain fallback on every shell (RFC-090
    // Amendment A1 §2) — on this test's own real Posix shell, `jj_resolve_file_command`
    // must build `jj -R <folder> resolve`, with no path, so `jj` resolves
    // every file still needing a choice, not only one.
    let name = "with\"quote.txt";
    let dir = tempfile::tempdir().expect("create temp dir");
    jj_repo_with_two_real_conflicts(dir.path(), name);

    let command = knotra_vcs::jj_resolve_file_command(dir.path().to_str().unwrap(), name);
    assert!(
        !command.contains("root-file:"),
        "a literal quote should always fall back, got {command:?}"
    );
    let elsewhere = tempfile::tempdir().expect("create temp dir");
    let output = Command::new("sh")
        .arg("-c")
        .arg(&command)
        .current_dir(elsewhere.path())
        .env("JJ_CONFIG", &config_path)
        .output()
        .unwrap_or_else(|e| panic!("{command:?} failed to run: {e}"));
    assert!(
        output.status.success(),
        "{command:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    assert!(!jj_has_a_conflict_in(dir.path(), name));
    assert!(
        !jj_has_a_conflict_in(dir.path(), "other.txt"),
        "the fallback form should resolve every file, not only the named one"
    );
}
