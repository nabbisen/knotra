use super::*;

// ---------------------------------------------------------------------------
// RFC-089 Amendment A3 §1: real names, real failures.
// ---------------------------------------------------------------------------

/// `git` with `--literal-pathspecs` already in front — every name this
/// module's fixtures stage holds a character git's own pathspec magic would
/// otherwise read specially (`*`, `[x]`, a leading `:`).
fn git_literal(args: &[&str], cwd: &Path) {
    let mut full = vec!["--literal-pathspecs"];
    full.extend_from_slice(args);
    git(&full, cwd);
}

/// `(relative path, main-branch content, branch-a content)` for every file
/// this module gives a real, git-detected conflict. `a[x].txt` sits beside
/// `ax.txt` on purpose: `[x]` is a glob-magic pathspec element that matches
/// the literal name `ax.txt` unless the caller insists on a literal path —
/// exactly the distinction `mark_resolved`'s own fix defends.
///
/// `"`, `*` and a leading `:` are not valid in a Windows file name — those
/// three entries are left out of the fixture there.
fn special_conflict_files() -> Vec<(&'static str, &'static str, &'static str)> {
    let mut files = vec![
        ("資料/設計.md", "main content\n", "branch-a content\n"),
        ("a b.txt", "main content\n", "branch-a content\n"),
        ("a[x].txt", "main content\n", "branch-a content\n"),
        ("ax.txt", "main content\n", "branch-a content\n"),
        ("-n.txt", "main content\n", "branch-a content\n"),
    ];
    if !cfg!(windows) {
        files.push(("a\"b.txt", "main content\n", "branch-a content\n"));
        files.push(("*.txt", "main content\n", "branch-a content\n"));
        files.push((":x.txt", "main content\n", "branch-a content\n"));
    } else {
        eprintln!(
            "Windows does not allow these names — left out of this fixture there: \
             a\"b.txt, *.txt, :x.txt"
        );
    }
    files
}

/// Builds a repo where every [`special_conflict_files`] entry conflicts
/// between `main` and `branch-a`, leaving `main` checked out with
/// `branch-a` not yet merged — the caller runs the merge itself, so it can
/// inspect the merge's own exit status first.
fn repo_with_special_conflicted_files(
    dir: &Path,
) -> Vec<(&'static str, &'static str, &'static str)> {
    let files = special_conflict_files();
    init_repo(dir);

    for (path, _, _) in &files {
        if let Some(parent) = Path::new(path).parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(dir.join(parent)).unwrap();
        }
        fs::write(dir.join(path), "base\n").unwrap();
        git_literal(&["add", "--", path], dir);
    }
    git(&["commit", "-m", "base files"], dir);

    git(&["checkout", "-b", "branch-a"], dir);
    for (path, _, branch_content) in &files {
        fs::write(dir.join(path), branch_content).unwrap();
        git_literal(&["add", "--", path], dir);
    }
    git(&["commit", "-m", "branch-a"], dir);

    git(&["checkout", "main"], dir);
    for (path, main_content, _) in &files {
        fs::write(dir.join(path), main_content).unwrap();
        git_literal(&["add", "--", path], dir);
    }
    git(&["commit", "-m", "main-change"], dir);

    files
}

#[tokio::test]
async fn git_list_conflicted_files_names_every_special_file_correctly() {
    let dir = tempfile::tempdir().unwrap();
    let files = repo_with_special_conflicted_files(dir.path());

    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!merge_status.success(), "expected merge conflict");

    let project = make_project(dir.path());
    let detail = VcsAdapter::list_conflicted_files(&project).await;

    assert!(
        detail.read_error.is_none(),
        "unexpected read_error: {:?}",
        detail.read_error
    );
    let names: Vec<&str> = detail
        .conflicted_files
        .iter()
        .map(|f| f.path.as_str())
        .collect();
    for (path, _, _) in &files {
        assert!(
            names.contains(path),
            "{path:?} missing from the conflicted-files list, got: {names:?}"
        );
    }
    assert_eq!(
        names.len(),
        files.len(),
        "exactly the fixture's own files should be listed, got: {names:?}"
    );
}

#[tokio::test]
async fn git_mark_resolved_on_a_glob_like_name_never_touches_the_file_it_would_match() {
    let dir = tempfile::tempdir().unwrap();
    let files = repo_with_special_conflicted_files(dir.path());
    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!merge_status.success(), "expected merge conflict");

    let project = make_project(dir.path());

    fs::write(dir.path().join("a[x].txt"), "resolved\n").unwrap();
    let mark = VcsAdapter::mark_resolved(&project, "a[x].txt").await;
    assert!(
        mark.success,
        "mark_resolved failed: {:?}",
        mark.error_message
    );

    let after = VcsAdapter::list_conflicted_files(&project).await;
    let names: Vec<&str> = after
        .conflicted_files
        .iter()
        .map(|f| f.path.as_str())
        .collect();
    assert!(
        !names.contains(&"a[x].txt"),
        "a[x].txt should have left the list, got: {names:?}"
    );
    assert!(
        names.contains(&"ax.txt"),
        "ax.txt must still need a choice — a[x].txt's own glob-like name must \
         never have matched it, got: {names:?}"
    );
    assert_eq!(
        names.len(),
        files.len() - 1,
        "only the named file should have resolved, got: {names:?}"
    );
}

#[tokio::test]
async fn git_list_conflicted_files_on_a_damaged_index_gives_read_error() {
    let dir = tempfile::tempdir().unwrap();
    init_repo_with_corrupt_index(dir.path());
    let project = make_project(dir.path());

    let detail = VcsAdapter::list_conflicted_files(&project).await;
    assert!(detail.conflicted_files.is_empty());
    assert!(
        detail.read_error.is_some(),
        "a damaged index must give read_error, not a silently-empty list"
    );
}

/// RFC-089 Amendment A3 §1: a name that is not valid UTF-8 cannot be held
/// in knotra's own text at all — shown with a replacement character rather
/// than lost, and a `mark_resolved` naming that lossy text then fails for
/// the ordinary reason (no file by that literal name exists), never acting
/// on another file instead. Arbitrary, non-UTF-8 bytes in a file name are a
/// Linux-filesystem thing — macOS and Windows do not hold them the same way
/// — so this is Linux-only.
// `std::os::unix` does not exist to compile against on a non-Unix
// target, so this is gated at compile time, not with a runtime
// `cfg!()` check that would still need the module to exist.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn git_mark_resolved_on_a_non_utf8_name_fails_without_touching_another_file() {
    use std::os::unix::ffi::OsStrExt;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let bad_name = std::ffi::OsStr::from_bytes(b"bad-\xff-name.txt");

    let stage_both = |dir: &Path| {
        let mut add = git_command(&[], dir);
        add.arg("--literal-pathspecs")
            .arg("add")
            .arg("--")
            .arg(bad_name)
            .arg("ok.txt");
        assert!(add.status().unwrap().success());
    };

    fs::write(dir.path().join(bad_name), "base\n").unwrap();
    fs::write(dir.path().join("ok.txt"), "base\n").unwrap();
    stage_both(dir.path());
    git(&["commit", "-m", "base files"], dir.path());

    git(&["checkout", "-b", "branch-a"], dir.path());
    fs::write(dir.path().join(bad_name), "branch-a\n").unwrap();
    fs::write(dir.path().join("ok.txt"), "branch-a\n").unwrap();
    stage_both(dir.path());
    git(&["commit", "-m", "branch-a"], dir.path());

    git(&["checkout", "main"], dir.path());
    fs::write(dir.path().join(bad_name), "main-change\n").unwrap();
    fs::write(dir.path().join("ok.txt"), "main-change\n").unwrap();
    stage_both(dir.path());
    git(&["commit", "-m", "main-change"], dir.path());

    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!merge_status.success(), "expected merge conflict");

    let project = make_project(dir.path());
    let detail = VcsAdapter::list_conflicted_files(&project).await;
    assert!(detail.read_error.is_none());
    let names: Vec<&str> = detail
        .conflicted_files
        .iter()
        .map(|f| f.path.as_str())
        .collect();
    assert!(names.contains(&"ok.txt"), "got: {names:?}");
    let lossy_bad = names
        .iter()
        .find(|n| n.contains('\u{FFFD}'))
        .copied()
        .unwrap_or_else(|| {
            panic!("the non-UTF-8 name must appear with a replacement character, got: {names:?}")
        })
        .to_owned();

    let mark = VcsAdapter::mark_resolved(&project, &lossy_bad).await;
    assert!(
        !mark.success,
        "marking a name that exists only after lossy substitution must fail, not silently succeed"
    );

    let after = VcsAdapter::list_conflicted_files(&project).await;
    let after_names: Vec<&str> = after
        .conflicted_files
        .iter()
        .map(|f| f.path.as_str())
        .collect();
    assert!(
        after_names.contains(&"ok.txt"),
        "a failed Mark done on the non-UTF-8 name must never act on another file, got: {after_names:?}"
    );
}
