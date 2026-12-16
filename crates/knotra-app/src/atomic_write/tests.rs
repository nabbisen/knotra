use super::*;

#[test]
fn write_then_read_round_trips() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let path = tmp.path().join("config.toml");

    write(&path, "hello = 1").expect("write");

    assert_eq!(fs::read_to_string(&path).expect("read"), "hello = 1");
}

#[test]
fn overwrite_replaces_contents_and_leaves_no_tmp_file() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let path = tmp.path().join("config.toml");

    write(&path, "first").expect("first write");
    write(&path, "second").expect("second write");

    assert_eq!(fs::read_to_string(&path).expect("read"), "second");
    assert!(
        !tmp.path().join("config.toml.tmp").exists(),
        "no .tmp litter should survive a successful write"
    );
}

/// Forces failure at the temp-write step (not the rename) by
/// pre-occupying the exact temp path `write` will use with a directory,
/// so `File::create` on it fails. `path` itself is never touched by
/// `write` until the final rename, which this scenario never reaches —
/// the old contents surviving is therefore proof the ordering is what
/// this module claims, not an accident of the test.
#[test]
fn existing_contents_survive_a_failed_temp_write() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let path = tmp.path().join("config.toml");
    fs::write(&path, "original").expect("seed original contents");
    fs::create_dir(tmp.path().join("config.toml.tmp")).expect("block the temp path");

    let result = write(&path, "new contents");

    assert!(result.is_err());
    assert_eq!(fs::read_to_string(&path).expect("read"), "original");
}

/// Forces failure at the rename step specifically — the temp file is
/// written and synced successfully, then the rename target is an
/// existing non-empty directory, which `fs::rename` cannot replace with
/// a file. Exercises the cleanup-on-rename-failure path, not the
/// cleanup-on-write-failure path the previous test covers.
#[test]
fn no_tmp_file_survives_a_failed_rename() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let path = tmp.path().join("blocked");
    fs::create_dir(&path).expect("target is a directory");
    fs::write(path.join("occupant"), "keeps the directory non-empty").expect("seed occupant");

    let result = write(&path, "new contents");

    assert!(result.is_err());
    assert!(
        !tmp.path().join("blocked.tmp").exists(),
        "the temp file written before the failed rename must be cleaned up"
    );
}

#[cfg(unix)]
#[test]
fn an_existing_files_mode_survives_a_successful_write() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempfile::tempdir().expect("tempdir");
    let path = tmp.path().join("config.toml");
    fs::write(&path, "original").expect("seed original contents");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("chmod");

    write(&path, "new contents").expect("write");

    let mode = fs::metadata(&path).expect("metadata").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "mode must survive the atomic swap");
}

/// Handoff 034 Item 1's direct regression guard: `std::fs::write` (what
/// this module replaced) follows a symlink and updates its target;
/// `atomic_write::write` must do the same rather than replacing the
/// link itself with a regular file. Asserts both halves, the same shape
/// `117`'s throwaway probe used to find the bug in the first place.
#[cfg(unix)]
#[test]
fn writing_through_a_symlink_preserves_the_link_and_updates_its_target() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let real_target = tmp.path().join("real-config.toml");
    let link_path = tmp.path().join("config.toml");
    fs::write(&real_target, "original").expect("seed original contents");
    std::os::unix::fs::symlink(&real_target, &link_path).expect("create symlink");

    write(&link_path, "updated").expect("write");

    assert!(
        fs::symlink_metadata(&link_path)
            .expect("symlink_metadata")
            .file_type()
            .is_symlink(),
        "the link itself must survive — only its target's contents change"
    );
    assert_eq!(
        fs::read_to_string(&real_target).expect("read real target"),
        "updated",
        "the real file the link points at must hold the new contents"
    );
}

/// Handoff 035 case (b): a dangling link whose target's parent
/// directory already exists — the standard way a managed config gets
/// set up (link first, let the app populate it). Replaces the retired
/// `writing_through_a_dangling_symlink_replaces_it_with_a_regular_file`,
/// which asserted the opposite outcome (`119` superseded that behaviour
/// before this handoff was ever issued — the retired test's fixture,
/// `tmp.path().join("does-not-exist.toml")`, has an existing parent, so
/// it was always this case, not case (a)).
#[cfg(unix)]
#[test]
fn writing_through_a_dangling_symlink_with_an_existing_target_directory_writes_through() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let missing_target = tmp.path().join("does-not-exist.toml");
    let link_path = tmp.path().join("config.toml");
    std::os::unix::fs::symlink(&missing_target, &link_path).expect("create dangling symlink");

    write(&link_path, "content").expect("write");

    assert!(
        fs::symlink_metadata(&link_path)
            .expect("symlink_metadata")
            .file_type()
            .is_symlink(),
        "the link must survive — nothing about this case destroys it"
    );
    assert_eq!(
        fs::read_to_string(&missing_target).expect("read the now-created target"),
        "content"
    );
}

/// Case (b) with a relative link target — the case that would silently
/// break if the resolved target were joined against the process working
/// directory instead of the link's own parent (Handoff 035 §3.1).
#[cfg(unix)]
#[test]
fn writing_through_a_dangling_symlink_with_a_relative_target_resolves_against_the_links_directory()
{
    let tmp = tempfile::tempdir().expect("tempdir");
    let sub_dir = tmp.path().join("sub");
    fs::create_dir(&sub_dir).expect("create sub dir");
    let link_path = sub_dir.join("config.toml");
    // Relative to `sub_dir`, not the process's actual working directory.
    std::os::unix::fs::symlink("real-config.toml", &link_path)
        .expect("create dangling symlink with a relative target");

    write(&link_path, "content").expect("write");

    assert!(
        fs::symlink_metadata(&link_path)
            .expect("symlink_metadata")
            .file_type()
            .is_symlink()
    );
    assert_eq!(
        fs::read_to_string(sub_dir.join("real-config.toml"))
            .expect("read the target resolved relative to the link's own directory"),
        "content"
    );
}

/// Handoff 035 case (a): a dangling link whose target's parent
/// directory does not exist either. Nothing safe to write through to —
/// `write` must refuse rather than self-heal by replacing the link
/// (owner direction, `119`). Asserts all three: the call fails, the
/// link survives untouched, and the error names the missing directory.
#[cfg(unix)]
#[test]
fn writing_through_a_dangling_symlink_with_a_missing_target_directory_is_refused() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let missing_target = tmp.path().join("no-such-dir").join("config.toml");
    let link_path = tmp.path().join("config.toml");
    std::os::unix::fs::symlink(&missing_target, &link_path).expect("create dangling symlink");

    let result = write(&link_path, "content");

    let err = result.expect_err("must refuse rather than self-heal");
    let message = err.to_string();
    assert!(
        message.contains("no-such-dir"),
        "error must name the missing directory: {message:?}"
    );
    assert!(
        fs::symlink_metadata(&link_path)
            .expect("symlink_metadata")
            .file_type()
            .is_symlink(),
        "the link must be left exactly as it was"
    );
}

/// Handoff 035 §3.2's deliberate one-level bound: a link pointing at
/// *another* dangling link must land in case (a)'s safe branch rather
/// than being chased further or treated as case (b) just because the
/// one-level target's own parent directory happens to exist.
#[cfg(unix)]
#[test]
fn writing_through_a_dangling_symlink_chain_is_refused_and_destroys_nothing() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let link1 = tmp.path().join("link1.toml");
    let link2 = tmp.path().join("link2.toml");
    let never_exists = tmp.path().join("still-does-not-exist.toml");
    std::os::unix::fs::symlink(&never_exists, &link2).expect("create the dangling second link");
    std::os::unix::fs::symlink(&link2, &link1).expect("create the first link, pointing at link2");

    let result = write(&link1, "content");

    assert!(result.is_err(), "a dangling chain must not resolve");
    assert!(
        fs::symlink_metadata(&link1)
            .expect("symlink_metadata link1")
            .file_type()
            .is_symlink(),
        "link1 must survive untouched"
    );
    assert!(
        fs::symlink_metadata(&link2)
            .expect("symlink_metadata link2")
            .file_type()
            .is_symlink(),
        "link2 must survive untouched too — nothing in the chain is destroyed"
    );
    assert!(!never_exists.exists());
}
