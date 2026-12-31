use super::*;

// ---------------------------------------------------------------------------
// RFC-090 Amendment A3: `knotra_vcs::release_point_removal_command` is the
// one place `execute_freeze_with_message`'s own rollback builds the command
// it shows the user when a tag/bookmark delete fails. Typing the command
// itself, from the real function, and running it through a real shell
// proves the shown command actually removes the right release point — a
// test that only checked the built `String` would still pass if the
// function returned the wrong VCS's command.
// ---------------------------------------------------------------------------

fn jj_bookmark_names(dir: &Path) -> Vec<String> {
    let out = jj_command(&["bookmark", "list", "-T", "name ++ \"\\n\""], dir)
        .output()
        .expect("jj bookmark list failed to spawn");
    assert!(out.status.success(), "jj bookmark list failed");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(ToOwned::to_owned)
        .collect()
}

fn git_tag_names(dir: &Path) -> Vec<String> {
    let out = git_command(&["tag", "--list"], dir)
        .output()
        .expect("git tag --list failed to spawn");
    assert!(out.status.success(), "git tag --list failed");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(ToOwned::to_owned)
        .collect()
}

/// A folder name with a space and a `'` — the same shell-quoting hazard
/// every other real-run proof in this suite exercises (RFC-080 D2/
/// Amendment A1), now for a release-point folder too.
fn awkwardly_named_dir(parent: &tempfile::TempDir) -> PathBuf {
    let dir = parent.path().join("with space and 'quote");
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn release_point_removal_command_actually_removes_the_jj_bookmark_through_a_real_shell() {
    if !require_jj_or_skip() {
        return;
    }

    let parent = tempfile::tempdir().expect("create temp dir");
    let dir = awkwardly_named_dir(&parent);
    init_jj_repo(&dir);
    jj(&["bookmark", "create", "v1.0.0", "-r", "@"], &dir);
    jj(&["bookmark", "create", "v2.0.0", "-r", "@"], &dir);
    let before = jj_bookmark_names(&dir);
    assert!(before.contains(&"v1.0.0".to_owned()));
    assert!(before.contains(&"v2.0.0".to_owned()));

    let command = knotra_vcs::release_point_removal_command(
        Some(VcsKind::Jujutsu),
        dir.to_str().unwrap(),
        "v1.0.0",
    );
    let elsewhere = tempfile::tempdir().expect("create temp dir");
    let output = process_from_elsewhere(&command, elsewhere.path());
    assert!(
        output.status.success(),
        "{command:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let after = jj_bookmark_names(&dir);
    assert!(
        !after.contains(&"v1.0.0".to_owned()),
        "v1.0.0 should be gone after running {command:?}, got {after:?}"
    );
    assert!(
        after.contains(&"v2.0.0".to_owned()),
        "v2.0.0 should still be there after running {command:?}, got {after:?}"
    );
}

#[test]
fn release_point_removal_command_actually_removes_the_git_tag_through_a_real_shell() {
    let parent = tempfile::tempdir().expect("create temp dir");
    let dir = awkwardly_named_dir(&parent);
    init_repo(&dir);
    git(&["tag", "v1.0.0"], &dir);
    git(&["tag", "v2.0.0"], &dir);
    let before = git_tag_names(&dir);
    assert!(before.contains(&"v1.0.0".to_owned()));
    assert!(before.contains(&"v2.0.0".to_owned()));

    let command = knotra_vcs::release_point_removal_command(
        Some(VcsKind::Git),
        dir.to_str().unwrap(),
        "v1.0.0",
    );
    let elsewhere = tempfile::tempdir().expect("create temp dir");
    let output = process_from_elsewhere(&command, elsewhere.path());
    assert!(
        output.status.success(),
        "{command:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let after = git_tag_names(&dir);
    assert!(
        !after.contains(&"v1.0.0".to_owned()),
        "v1.0.0 should be gone after running {command:?}, got {after:?}"
    );
    assert!(
        after.contains(&"v2.0.0".to_owned()),
        "v2.0.0 should still be there after running {command:?}, got {after:?}"
    );
}

/// RFC-090 handoff A3: "the Git test fails when it returns the Jujutsu
/// command" — proven here, not only asserted in a report. A real Git
/// repository has no `jj` to run against it, so the Jujutsu-shaped command
/// this builds either fails to spawn `jj` at all, or (if some `jj` happens
/// to be on `PATH`) fails because there is no `.jj` here — either way, the
/// tag survives. Needs no CI run: the point does not depend on `jj` being
/// usable, only on this not being a jj repository.
#[test]
fn release_point_removal_command_for_the_wrong_kind_does_not_remove_the_git_tag() {
    let parent = tempfile::tempdir().expect("create temp dir");
    let dir = awkwardly_named_dir(&parent);
    init_repo(&dir);
    git(&["tag", "v1.0.0"], &dir);

    let wrong_command = knotra_vcs::release_point_removal_command(
        Some(VcsKind::Jujutsu),
        dir.to_str().unwrap(),
        "v1.0.0",
    );
    let elsewhere = tempfile::tempdir().expect("create temp dir");
    let output = process_from_elsewhere(&wrong_command, elsewhere.path());
    assert!(
        !output.status.success(),
        "the Jujutsu-shaped command {wrong_command:?} should not succeed against a plain Git repository"
    );

    let after = git_tag_names(&dir);
    assert!(
        after.contains(&"v1.0.0".to_owned()),
        "v1.0.0 must still be there after the wrong command, got {after:?}"
    );
}
