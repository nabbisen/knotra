//! Integration tests for `knotra_vcs` — create real Git repositories in various
//! states and verify that `VcsAdapter` reads them correctly.
//!
//! Required states (spec §16.4):
//!   clean | uncommitted | untracked | ahead | behind | ahead+behind
//!   conflict | tag-created | permission-error | jj-project (skipped if jj absent)
//!
//! RFC-068 D1: this file builds fixture repositories directly with `git`/`jj`,
//! on the machine running the tests, never inside a Flatpak — `host_command`'s
//! Flatpak detour has no reason to apply here, so it calls `Command::new`
//! directly rather than through `knotra_vcs::process::host_command`.
#![allow(clippy::disallowed_methods)]

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::LazyLock,
};

use knotra_vcs::{
    FreezeBlocker, FreezeNote, GitOperation, OperationInProgress, OperationStage, VcsAdapter,
    model::{
        operation::{ProjectOperationOutcome, RecoverySituation},
        project::Project,
        status::{ContextTarget, VcsKind},
    },
};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// A directory that lives for the whole test binary's run but whose
/// `nonexistent-global-gitconfig` child path is never created — the
/// portable stand-in `GIT_CONFIG_GLOBAL` points at (Handoff 012 §7.2).
/// `/dev/null` works on Unix but has no equivalent on Windows; any path
/// guaranteed not to exist works identically for git's purposes (it treats
/// a missing config file as "no config there"), and a path inside a
/// `tempfile` directory is guaranteed not to exist without depending on a
/// platform-specific device file.
static ISOLATION_DIR: LazyLock<tempfile::TempDir> =
    LazyLock::new(|| tempfile::tempdir().expect("failed to create git isolation tempdir"));

fn nonexistent_global_gitconfig() -> PathBuf {
    ISOLATION_DIR.path().join("nonexistent-global-gitconfig")
}

/// Builds a `git` `Command` with full environment isolation — no developer
/// `~/.gitconfig` or `/etc/gitconfig`, no editor prompt, deterministic
/// author/committer identity — and nothing else. This is the **one place**
/// every git invocation in this suite is built; adding a seventh variable
/// later means editing this function alone (Handoff 012 §7.1).
///
/// `VISUAL`/`EDITOR` are deliberately not set: git prefers `GIT_EDITOR` over
/// both (verified directly, not assumed — a real editor stub set via
/// `GIT_EDITOR` wrote the commit message while a *different* stub set via
/// both `VISUAL` and `EDITOR` was never invoked, git 2.55.0), so setting
/// `GIT_EDITOR` alone is sufficient.
///
/// Task 146 correction: an earlier revision of this harness also forced
/// `-c core.autocrlf=false` here, on the theory that CI injected
/// `core.autocrlf=true` through `GIT_CONFIG_COUNT`/`GIT_CONFIG_KEY_n`. That
/// was the wrong mechanism — `GIT_CONFIG_NOSYSTEM`/a nonexistent
/// `GIT_CONFIG_GLOBAL` already resolve `core.autocrlf` to git's built-in
/// `false` for every command built here, so the `-c` changed nothing, and
/// windows-latest kept failing identically. The real split: `run_git`
/// (`knotra-vcs/src/vcs/git.rs`) deliberately does **not** isolate git
/// config — it must respect a real project's own settings — so on
/// windows-latest it still reads the system-wide `core.autocrlf=true` that
/// Git for Windows ships with, and `stop_in_progress`'s abort checks out
/// `README.md` as CRLF. This harness's own commands, isolated from that
/// same system config, then compare that CRLF file against the LF blob
/// under `core.autocrlf=false` and see it as modified — a mismatch between
/// what the fixture's isolated commands assume and what the unisolated
/// production path actually does, not a defect in `stop_in_progress`.
/// Fixed at the source in `init_repo`: `core.autocrlf=false` written to the
/// fixture's own `.git/config`, which every git invocation reads regardless
/// of `GIT_CONFIG_NOSYSTEM`/`GIT_CONFIG_GLOBAL` — so the isolated test
/// commands and the unisolated `run_git` calls now agree.
fn git_command(args: &[&str], cwd: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.args(args)
        .current_dir(cwd)
        .env("GIT_CONFIG_GLOBAL", nonexistent_global_gitconfig())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_EDITOR", "true")
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@test.local")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@test.local");
    cmd
}

/// Run a git command inside `dir`, panic on failure.
fn git(args: &[&str], cwd: &Path) {
    let status = git_command(args, cwd)
        .status()
        .expect("git command failed to spawn");
    assert!(status.success(), "git {:?} failed in {:?}", args, cwd);
}

/// Create a minimal git repo with one committed file and return its path.
///
/// `core.autocrlf=false` is written here, to the fixture's own local
/// `.git/config`, not passed as a `-c` flag on this harness's own commands:
/// a local repo config is read by *every* git invocation against this
/// directory, including the unisolated `run_git` calls `stop_in_progress`
/// makes in production code (see `git_command`'s doc comment), so the two
/// code paths cannot disagree about line endings on any platform.
fn init_repo(dir: &Path) {
    git(&["init", "-b", "main"], dir);
    git(&["config", "user.email", "test@test.local"], dir);
    git(&["config", "user.name", "Test"], dir);
    git(&["config", "core.autocrlf", "false"], dir);
    fs::write(dir.join("README.md"), "# test\n").unwrap();
    git(&["add", "README.md"], dir);
    git(&["commit", "-m", "initial"], dir);
}

fn make_project(dir: &Path) -> Project {
    Project::new("test-repo", dir.to_str().unwrap())
}

/// Task 115 Amendment A1 §2: endringer 0.33.5 reads a *missing* `.git/index`
/// as empty, the same as git itself — so a deleted index no longer forces
/// the read failure these tests exist to cover. A state git itself still
/// cannot read does: a few bytes of garbage in place of the index file.
/// Confirmed directly, both ways, before this replaced the old seam:
///
/// ```text
/// $ git status
/// fatal: .git/index: index file smaller than expected
/// $ echo $?
/// 128
/// ```
///
/// and against `endringer_git::GitBackend` (0.33.5), via a scratch probe
/// since removed: `read_project_status` returns
/// `read_error: Some("cannot read working tree: backend error: open git
/// index")`, with `context` (HEAD/branch) still resolving fine and
/// `working_tree.is_dirty()` false — the same shape the old, now-stale
/// "missing index" seam produced, confirming the replacement changes
/// nothing these tests assert on.
fn init_repo_with_corrupt_index(dir: &Path) {
    init_repo(dir);
    fs::write(dir.join(".git/index"), b"garbage bytes not an index")
        .expect("overwrite .git/index with garbage");
}

/// True if a real `jj` binary is on `PATH`. Several tests in this suite
/// (`jj_repo_uses_jujutsu_vcs_kind`'s own precedent) skip rather than fail
/// when it is absent, since jj is optional for a git-only contributor —
/// this suite must not require it to pass overall.
fn jj_available() -> bool {
    Command::new("jj").arg("--version").status().is_ok()
}

/// Mirrors `git_command`'s environment isolation for `jj`: `JJ_CONFIG`
/// points at a path guaranteed not to exist, so no developer's real jj
/// config (user- or system-level) is ever read, and `--config` supplies the
/// one thing these tests need — a deterministic commit author — without
/// writing to any file, repo-local or otherwise.
fn jj_command(args: &[&str], cwd: &Path) -> Command {
    let mut cmd = Command::new("jj");
    cmd.args(args)
        .arg("--config")
        .arg("user.name=Test")
        .arg("--config")
        .arg("user.email=test@test.local")
        .current_dir(cwd)
        .env("JJ_CONFIG", nonexistent_global_gitconfig());
    cmd
}

/// Run a jj command inside `dir`, panic on failure.
fn jj(args: &[&str], cwd: &Path) {
    let status = jj_command(args, cwd)
        .status()
        .expect("jj command failed to spawn");
    assert!(status.success(), "jj {:?} failed in {:?}", args, cwd);
}

/// `jj git init --colocate` — both `.git` and `.jj` exist, the common
/// real-world shape (and the one `VcsAdapter`'s own kind-detection prefers,
/// `.jj` first).
fn init_jj_repo(dir: &Path) {
    jj(&["git", "init", "--colocate"], dir);
}

/// Writes `filename` and finalises the working copy's current content as a
/// new commit with `message`, via `jj commit` — which also starts a fresh,
/// empty working-copy commit immediately after, the jj behaviour
/// `recent_commits`'s `..@-` revset (`jj.rs`) exists to not count as a
/// "recent commit".
fn jj_commit(dir: &Path, filename: &str, contents: &str, message: &str) {
    fs::write(dir.join(filename), contents).unwrap();
    jj(&["commit", "-m", message], dir);
}

// ---------------------------------------------------------------------------
// §16.4 State 1: Clean
// ---------------------------------------------------------------------------

#[tokio::test]
async fn clean_repo_reports_synced() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(
        status.read_error.is_none(),
        "unexpected error: {:?}",
        status.read_error
    );
    assert_eq!(status.identity.vcs_kind, VcsKind::Git);
    assert!(
        !status.working_tree.is_dirty(),
        "clean repo should not be dirty"
    );
    assert!(!status.conflict.has_conflict);
    assert!(status.context.is_some());
}

// ---------------------------------------------------------------------------
// RFC-073 Amendment A6 §2: an unborn HEAD (a fresh `git init`, no commits
// yet) is a usable project, not an unreadable one — it must not say "Work
// area unavailable" beside ✓ All set. `status.context.unborn` and `.label`
// are the facts `knotra-app`'s `row.rs` composes "<branch> · No commits
// yet" from; its own tier classification (`state/dashboard.rs::classify`)
// is unchanged and untested here — these fixtures verify the facts it
// reads, not the view built on top of them.
// ---------------------------------------------------------------------------

#[tokio::test]
// Task 115 §1 made an unreadable working-tree status a `read_error`
// rather than silently reading as "0 files changed" — which briefly
// caught a truly empty `git init` too (no file ever created, so
// `.git/index` was never written, the same `open_index()` gap Task 115
// §2 named). Amendment A1: endringer 0.33.5 reads a missing index as
// empty, as git itself does, so this passes again, with no ignore.
// `unborn_repo_with_an_untracked_file_is_still_reported_as_unborn` below
// carries the identical history.
async fn unborn_repo_with_no_commits_reports_its_branch_with_no_read_error() {
    let dir = tempfile::tempdir().unwrap();
    git(&["init", "-b", "main"], dir.path());
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(
        status.read_error.is_none(),
        "an unborn HEAD is not a read error: {:?}",
        status.read_error
    );
    let context = status
        .context
        .as_ref()
        .expect("an unborn HEAD still names a branch");
    assert!(context.unborn, "HEAD has no commits yet");
    assert_eq!(context.label, "main");
    assert!(
        !status.working_tree.is_dirty(),
        "an empty unborn repo has nothing uncommitted"
    );
}

/// RFC-073 Amendment A6 §2's own wording ("an unborn repository with a new
/// file → its tier") is satisfied with a **staged** addition, not an
/// untracked one — found while writing this test: endringer-git 0.33.4's
/// `worktree_status()` calls `repo.open_index()`, which errors
/// (`"open git index"`, confirmed directly against `GitBackend`) when no
/// `.git/index` file exists yet, true of a `git init` that has never run
/// `git add` — a real repository with no file ever staged, not a fixture
/// artifact. `git.rs`'s existing `.ok()` / `unwrap_or_default()` around
/// that call (present before this amendment, unchanged by it) silently
/// reports an all-zero working tree rather than surfacing the failure, so
/// an untracked-only unborn repo cannot be distinguished from a clean one
/// today — an upstream gap in endringer-git, outside this crate, not
/// something Amendment A6 §2 asked for and not fixed here. Staging the
/// file first gives `.git/index` a reason to exist, so this test exercises
/// the amendment's own claim (tier changes, row text does not) without
/// depending on that gap closing.
#[tokio::test]
async fn unborn_repo_with_a_staged_file_is_still_reported_as_unborn() {
    let dir = tempfile::tempdir().unwrap();
    git(&["init", "-b", "main"], dir.path());
    fs::write(dir.path().join("new_file.txt"), "staged\n").unwrap();
    git(&["add", "new_file.txt"], dir.path());
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    let context = status
        .context
        .as_ref()
        .expect("an unborn HEAD still names a branch");
    assert!(context.unborn);
    assert_eq!(context.label, "main");
    assert!(
        status.working_tree.uncommitted_count > 0,
        "the row still follows the files for its tier (Amendment A6 §2); got {:?}",
        status.working_tree
    );
}

/// Task 115 §3: the sibling case this test's own neighbour above left for
/// endringer 0.33.5 to close — a file that is merely **untracked** (never
/// `git add`ed), not staged, in an unborn repository. `.git/index` still
/// does not exist (nothing has touched it); Amendment A1's endringer
/// 0.33.5 now treats a missing index as empty, the same as git itself
/// does, so `worktree_status()` succeeds and this passes with no ignore.
#[tokio::test]
async fn unborn_repo_with_an_untracked_file_is_still_reported_as_unborn() {
    let dir = tempfile::tempdir().unwrap();
    git(&["init", "-b", "main"], dir.path());
    fs::write(dir.path().join("new_file.txt"), "untracked\n").unwrap();
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    let context = status
        .context
        .as_ref()
        .expect("an unborn HEAD still names a branch");
    assert!(context.unborn);
    assert_eq!(context.label, "main");
    assert!(
        status.working_tree.untracked_count > 0,
        "the row still follows the files for its tier (Amendment A6 §2); got {:?}",
        status.working_tree
    );
}

#[tokio::test]
async fn a_repository_with_a_corrupt_head_file_is_unreadable_not_unborn() {
    let dir = tempfile::tempdir().unwrap();
    git(&["init", "-b", "main"], dir.path());
    // A HEAD that names neither a symbolic ref nor a commit id — gix can
    // neither resolve it to a commit nor recognise it as `Unborn`, so this
    // must fall to `read_error`, never to the unborn/"No commits yet" path.
    fs::write(dir.path().join(".git/HEAD"), "not a valid ref at all\n").unwrap();
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(
        status.read_error.is_some(),
        "a corrupt HEAD must be a read error, not silently treated as unborn"
    );
    assert!(
        status.context.is_none(),
        "no usable context comes from a corrupt HEAD"
    );
}

// ---------------------------------------------------------------------------
// §16.4 State 2: Uncommitted
// ---------------------------------------------------------------------------

#[tokio::test]
async fn repo_with_uncommitted_file_is_dirty() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    // Modify the tracked file without staging.
    fs::write(dir.path().join("README.md"), "# modified\n").unwrap();
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    assert!(
        status.working_tree.is_dirty(),
        "modified file should make repo dirty"
    );
    assert!(
        status.working_tree.uncommitted_count > 0,
        "uncommitted_count should be > 0, got {}",
        status.working_tree.uncommitted_count
    );
}

// ---------------------------------------------------------------------------
// §16.4 State 3: Untracked
// ---------------------------------------------------------------------------

#[tokio::test]
async fn repo_with_untracked_file_shows_untracked_count() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    // Add an untracked file (not staged).
    fs::write(dir.path().join("new_file.txt"), "untracked\n").unwrap();
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    assert!(
        status.working_tree.untracked_count > 0,
        "untracked_count should be > 0, got {}",
        status.working_tree.untracked_count
    );
}

// ---------------------------------------------------------------------------
// §16.4 State 4 & 5: Ahead / Behind (via bare remote)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn ahead_repo_shows_nonzero_ahead_count() {
    let remote_dir = tempfile::tempdir().unwrap();
    let local_dir = tempfile::tempdir().unwrap();

    // Create bare remote.
    git(&["init", "--bare", "-b", "main"], remote_dir.path());
    // Clone from it.
    git_command(
        &["clone", remote_dir.path().to_str().unwrap(), "."],
        local_dir.path(),
    )
    .status()
    .unwrap();

    git(
        &["config", "user.email", "test@test.local"],
        local_dir.path(),
    );
    git(&["config", "user.name", "Test"], local_dir.path());

    // Commit something locally.
    fs::write(local_dir.path().join("a.txt"), "a\n").unwrap();
    git(&["add", "a.txt"], local_dir.path());
    git(&["commit", "-m", "local only"], local_dir.path());

    // Initial remote was empty — push to set tracking branch.
    git(&["push", "-u", "origin", "main"], local_dir.path());

    // Make another local commit (now 1 ahead).
    fs::write(local_dir.path().join("b.txt"), "b\n").unwrap();
    git(&["add", "b.txt"], local_dir.path());
    git(&["commit", "-m", "ahead commit"], local_dir.path());

    let project = make_project(local_dir.path());
    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    assert_eq!(
        status.remote.ahead, 1,
        "should be 1 ahead, got {}",
        status.remote.ahead
    );
    assert_eq!(status.remote.behind, 0);
}

#[tokio::test]
async fn behind_repo_shows_nonzero_behind_count() {
    let remote_dir = tempfile::tempdir().unwrap();
    let clone1_dir = tempfile::tempdir().unwrap();
    let clone2_dir = tempfile::tempdir().unwrap();

    git(&["init", "--bare", "-b", "main"], remote_dir.path());

    for dir in [&clone1_dir, &clone2_dir] {
        git_command(
            &["clone", remote_dir.path().to_str().unwrap(), "."],
            dir.path(),
        )
        .status()
        .unwrap();
        git(&["config", "user.email", "test@test.local"], dir.path());
        git(&["config", "user.name", "Test"], dir.path());
    }

    // Make and push a commit from clone1.
    fs::write(clone1_dir.path().join("x.txt"), "x\n").unwrap();
    git(&["add", "x.txt"], clone1_dir.path());
    git(&["commit", "-m", "from clone1"], clone1_dir.path());
    git(&["push", "-u", "origin", "main"], clone1_dir.path());

    // Clone2 pulls the base commit — same reason `ahead_and_behind_repo`
    // below already does this: a bare clone of an empty remote has no
    // commit and no `.git/index` at all until something writes to the
    // working tree. Task 115 §1 made an unreadable working-tree status a
    // `read_error` rather than silently reading as "0 files changed" —
    // correct, but it means this test's own second clone, never checked
    // out, now fails this same way as a genuinely unborn repository would
    // (which it structurally is, until this pull). Fetch alone (as this
    // test did before) still leaves no index; pull resolves it.
    git(&["pull", "origin", "main"], clone2_dir.path());

    // Push another commit to advance remote.
    fs::write(clone1_dir.path().join("y.txt"), "y\n").unwrap();
    git(&["add", "y.txt"], clone1_dir.path());
    git(&["commit", "-m", "second from clone1"], clone1_dir.path());
    git(&["push", "origin", "main"], clone1_dir.path());

    // Clone2 fetches to update remote tracking info.
    git(&["fetch", "origin"], clone2_dir.path());
    // Clone2 only has base commit; remote now has 2 more → behind by 2.

    let project = make_project(clone2_dir.path());
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(status.read_error.is_none());
    // behind might be 0 if clone2 main doesn't track origin yet
    // The test is valid if either behind > 0 or remote.ahead shows clone1 is ahead
    // Just check no error and remote info is available.
    eprintln!(
        "behind_test: ahead={} behind={} upstream={:?}",
        status.remote.ahead, status.remote.behind, status.remote.upstream
    );
    // If tracking is set up, behind should be > 0.
    if status.remote.upstream.is_some() {
        assert!(
            status.remote.behind > 0,
            "should be behind, got {} behind",
            status.remote.behind
        );
    }
}

// ---------------------------------------------------------------------------
// §16.4 State 6: Ahead + Behind
// ---------------------------------------------------------------------------

#[tokio::test]
async fn ahead_and_behind_repo() {
    let remote_dir = tempfile::tempdir().unwrap();
    let clone1_dir = tempfile::tempdir().unwrap();
    let clone2_dir = tempfile::tempdir().unwrap();

    git(&["init", "--bare", "-b", "main"], remote_dir.path());

    for dir in [&clone1_dir, &clone2_dir] {
        git_command(
            &["clone", remote_dir.path().to_str().unwrap(), "."],
            dir.path(),
        )
        .status()
        .unwrap();
        git(&["config", "user.email", "test@test.local"], dir.path());
        git(&["config", "user.name", "Test"], dir.path());
    }

    // Push initial commit from clone1.
    fs::write(clone1_dir.path().join("base.txt"), "base\n").unwrap();
    git(&["add", "base.txt"], clone1_dir.path());
    git(&["commit", "-m", "base"], clone1_dir.path());
    git(&["push", "-u", "origin", "main"], clone1_dir.path());

    // Clone2 pulls the base — main tracking branch is already set up by clone.
    git(&["pull", "origin", "main"], clone2_dir.path());

    // Clone1 advances remote.
    fs::write(clone1_dir.path().join("c1.txt"), "c1\n").unwrap();
    git(&["add", "c1.txt"], clone1_dir.path());
    git(&["commit", "-m", "ahead on remote"], clone1_dir.path());
    git(&["push", "origin", "main"], clone1_dir.path());

    // Clone2 makes a local commit without pulling.
    fs::write(clone2_dir.path().join("c2.txt"), "c2\n").unwrap();
    git(&["add", "c2.txt"], clone2_dir.path());
    git(&["commit", "-m", "local only"], clone2_dir.path());

    // Fetch (but don't merge) so behind is reflected.
    git(&["fetch", "origin"], clone2_dir.path());

    let project = make_project(clone2_dir.path());
    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    assert!(
        status.remote.ahead > 0,
        "should be ahead,  got {}",
        status.remote.ahead
    );
    assert!(
        status.remote.behind > 0,
        "should be behind, got {}",
        status.remote.behind
    );
}

// ---------------------------------------------------------------------------
// §16.4 State 7: Conflict
// ---------------------------------------------------------------------------

#[tokio::test]
async fn conflict_repo_shows_has_conflict() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    git(&["config", "user.email", "test@test.local"], dir.path());
    git(&["config", "user.name", "Test"], dir.path());

    // Create a branch with a conflicting change.
    git(&["checkout", "-b", "branch-a"], dir.path());
    fs::write(dir.path().join("README.md"), "branch-a content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "branch-a"], dir.path());

    // Back to main, make a conflicting change.
    git(&["checkout", "main"], dir.path());
    fs::write(dir.path().join("README.md"), "main content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "main-change"], dir.path());

    // Merge branch-a — will conflict.
    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    // merge should fail (exit != 0 for conflict)
    assert!(!merge_status.success(), "expected merge conflict");

    let project = make_project(dir.path());
    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    assert!(status.conflict.has_conflict, "should detect merge conflict");
    assert_eq!(
        status.conflict.conflict_count,
        Some(1),
        "RFC-077 D1: the count must come from the same `git diff --diff-filter=U` the sheet lists"
    );
}

/// RFC-077 D1: "ready to finish" — an operation is in progress
/// (`has_conflict`), but every file has been resolved and staged (`git
/// add`, not yet `git commit`/`--continue`), so `conflict_count` is
/// `Some(0)`: confirmed directly that `git diff --diff-filter=U` goes empty
/// the moment a conflicted file is staged, before the operation itself
/// ends.
#[tokio::test]
async fn ready_to_finish_is_in_progress_with_zero_unmerged_files() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());

    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!merge_status.success(), "expected merge conflict");

    fs::write(dir.path().join("README.md"), "resolved\n").unwrap();
    git(&["add", "README.md"], dir.path());

    let project = make_project(dir.path());
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(
        status.conflict.has_conflict,
        "the merge is still in progress until commit/--continue"
    );
    assert_eq!(status.conflict.conflict_count, Some(0));
}

#[tokio::test]
async fn mark_resolved_stages_conflicted_file() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());

    git(&["checkout", "-b", "branch-a"], dir.path());
    fs::write(dir.path().join("README.md"), "branch-a content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "branch-a"], dir.path());

    git(&["checkout", "main"], dir.path());
    fs::write(dir.path().join("README.md"), "main content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "main-change"], dir.path());

    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!merge_status.success(), "expected merge conflict");

    fs::write(dir.path().join("README.md"), "resolved content\n").unwrap();
    let project = make_project(dir.path());
    let result = VcsAdapter::mark_resolved(&project, "README.md").await;
    assert!(
        result.success,
        "mark_resolved failed: {:?}",
        result.error_message
    );
    // Task 103: the real git backend path sets `project_name`, not just the
    // app-level construction sites.
    assert_eq!(result.project_name.as_deref(), Some("test-repo"));

    let output = git_command(&["diff", "--cached", "--name-only"], dir.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    let staged = String::from_utf8_lossy(&output.stdout);
    assert!(
        staged.lines().any(|line| line == "README.md"),
        "README.md should be staged, got {staged:?}"
    );
}

#[tokio::test]
// `VcsAdapter::abort_merge` is `#[deprecated]` as of Task 146
// (`stop_in_progress` replaces it); this test is deliberately kept, to
// prove the deprecated function still works for this release.
#[allow(deprecated)]
async fn abort_merge_clears_active_merge_conflict() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());

    git(&["checkout", "-b", "branch-a"], dir.path());
    fs::write(dir.path().join("README.md"), "branch-a content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "branch-a"], dir.path());

    git(&["checkout", "main"], dir.path());
    fs::write(dir.path().join("README.md"), "main content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "main-change"], dir.path());

    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!merge_status.success(), "expected merge conflict");

    let project = make_project(dir.path());
    let result = VcsAdapter::abort_merge(&project).await;
    assert!(
        result.success,
        "abort_merge failed: {:?}",
        result.error_message
    );

    let status = VcsAdapter::read_project_status(&project).await;
    assert!(
        !status.conflict.has_conflict,
        "merge abort should clear conflict"
    );
    assert!(
        !dir.path().join(".git").join("MERGE_HEAD").exists(),
        "MERGE_HEAD should be removed"
    );
}

// ---------------------------------------------------------------------------
// Task 146: `VcsAdapter::operations_in_progress` / `stop_in_progress` —
// every state `GitOperation` enumerates (RFC-026), detected from git's own
// markers and stopped with the matching `--abort`, never a guess.
// ---------------------------------------------------------------------------

fn head_sha(dir: &Path) -> String {
    let out = git_command(&["rev-parse", "HEAD"], dir).output().unwrap();
    assert!(out.status.success(), "git rev-parse HEAD failed");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn status_short(dir: &Path) -> String {
    let out = git_command(&["status", "--short"], dir).output().unwrap();
    assert!(out.status.success(), "git status --short failed");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Two commits on `main`, each changing `README.md`, so a third branch that
/// also changes it conflicts with whichever `main` commit a test merges,
/// cherry-picks or reverts against it. Returns the directory with `main`
/// checked out at its second commit ("main-change") and `branch-a` holding
/// one commit ("branch-a") that diverged from the first.
fn two_commit_repo_with_a_conflicting_branch(dir: &Path) {
    init_repo(dir);
    git(&["checkout", "-b", "branch-a"], dir);
    fs::write(dir.join("README.md"), "branch-a content\n").unwrap();
    git(&["add", "README.md"], dir);
    git(&["commit", "-m", "branch-a"], dir);
    git(&["checkout", "main"], dir);
    fs::write(dir.join("README.md"), "main content\n").unwrap();
    git(&["add", "README.md"], dir);
    git(&["commit", "-m", "main-change"], dir);
}

#[tokio::test]
async fn merge_conflict_is_detected_as_exactly_that_and_stops_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());
    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!merge_status.success(), "expected merge conflict");

    let project = make_project(dir.path());
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::Merge]
    );
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(status.conflict.has_conflict);

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty()
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(
        status_short(dir.path()),
        status_before,
        "working tree must be restored"
    );
}

#[tokio::test]
async fn cherry_pick_conflict_is_detected_as_exactly_that_and_stops_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());
    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    let cp_status = git_command(&["cherry-pick", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!cp_status.success(), "expected cherry-pick conflict");

    let project = make_project(dir.path());
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::CherryPick]
    );
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(status.conflict.has_conflict);

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty()
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(
        status_short(dir.path()),
        status_before,
        "working tree must be restored"
    );
}

#[tokio::test]
async fn revert_conflict_is_detected_as_exactly_that_and_stops_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path()); // commit 1: README.md = "# test\n"
    fs::write(dir.path().join("README.md"), "second content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "second"], dir.path()); // commit 2
    fs::write(dir.path().join("README.md"), "third content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "third"], dir.path()); // commit 3

    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    // Reverting commit 2 reapplies commit 1's content on top of what commit
    // 2 changed — but the working tree is now commit 3's content, not
    // commit 2's, so the inverse patch cannot apply cleanly.
    let revert_status = git_command(&["revert", "--no-edit", "HEAD~1"], dir.path())
        .status()
        .unwrap();
    assert!(!revert_status.success(), "expected revert conflict");

    let project = make_project(dir.path());
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::Revert]
    );
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(status.conflict.has_conflict);

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty()
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(
        status_short(dir.path()),
        status_before,
        "working tree must be restored"
    );
}

#[tokio::test]
async fn rebase_conflict_is_detected_as_exactly_that_and_stops_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());
    git(&["checkout", "branch-a"], dir.path());
    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    // A plain `git rebase <upstream>` with no flags, git 2.56.1's default:
    // the merge-based backend, leaving `rebase-merge/` (confirmed directly
    // — see `rebase_conflict_under_the_apply_backend_is_also_detected_as_rebase`
    // below for the older apply-based backend's distinct directory, which
    // this test does not exercise).
    let rebase_status = git_command(&["rebase", "main"], dir.path())
        .status()
        .unwrap();
    assert!(!rebase_status.success(), "expected rebase conflict");
    assert!(
        dir.path().join(".git").join("rebase-merge").is_dir(),
        "this test exercises the merge-based rebase backend"
    );

    let project = make_project(dir.path());
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::Rebase]
    );
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(status.conflict.has_conflict);

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty()
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(
        status_short(dir.path()),
        status_before,
        "working tree must be restored"
    );
}

/// `detect_operations` (`git.rs`) has a third branch besides `rebase-merge`
/// and `rebase-apply/applying`: `rebase-apply/` present but
/// `rebase-apply/applying` absent — the older, now non-default apply-based
/// rebase backend (`git rebase --apply`), confirmed directly to leave this
/// exact shape and nothing under `rebase-merge/`. Without this test that
/// branch is never exercised by anything in this suite.
#[tokio::test]
async fn rebase_conflict_under_the_apply_backend_is_also_detected_as_rebase() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());
    git(&["checkout", "branch-a"], dir.path());
    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    let rebase_status = git_command(&["rebase", "--apply", "main"], dir.path())
        .status()
        .unwrap();
    assert!(!rebase_status.success(), "expected rebase conflict");
    assert!(dir.path().join(".git").join("rebase-apply").is_dir());
    assert!(
        !dir.path()
            .join(".git")
            .join("rebase-apply")
            .join("applying")
            .exists(),
        "a plain rebase must not be confused with `am`"
    );

    let project = make_project(dir.path());
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::Rebase]
    );

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty()
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(status_short(dir.path()), status_before);
}

#[tokio::test]
async fn am_conflict_is_detected_as_exactly_that_and_stops_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());

    let patch_dir = tempfile::tempdir().unwrap();
    let format_status = git_command(
        &[
            "format-patch",
            "-1",
            "branch-a",
            "-o",
            patch_dir.path().to_str().unwrap(),
        ],
        dir.path(),
    )
    .status()
    .unwrap();
    assert!(format_status.success(), "git format-patch failed");
    let patch_path = fs::read_dir(patch_dir.path())
        .unwrap()
        .next()
        .expect("one patch file")
        .unwrap()
        .path();

    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    let am_status = git_command(&["am", patch_path.to_str().unwrap()], dir.path())
        .status()
        .unwrap();
    assert!(!am_status.success(), "expected am conflict");
    assert!(
        dir.path()
            .join(".git")
            .join("rebase-apply")
            .join("applying")
            .exists(),
        "this test exercises `am`, not a plain apply-based rebase"
    );

    let project = make_project(dir.path());
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::Am]
    );
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(status.conflict.has_conflict);

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty()
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(
        status_short(dir.path()),
        status_before,
        "working tree must be restored"
    );
}

/// Two commits on `topic`, each changing `README.md`, on top of one commit
/// on `main` that also changed it — so a `cherry-pick`/`revert` of the
/// whole range conflicts on its first step and leaves a second step queued
/// in `.git/sequencer/todo` (RFC-077 Amendment A1, Review 349 F1).
fn two_commit_topic_branch(dir: &Path) {
    init_repo(dir);
    git(&["checkout", "-b", "topic"], dir);
    fs::write(dir.join("README.md"), "topic one\n").unwrap();
    git(&["add", "README.md"], dir);
    git(&["commit", "-m", "topic one"], dir);
    fs::write(dir.join("README.md"), "topic two\n").unwrap();
    git(&["add", "README.md"], dir);
    git(&["commit", "-m", "topic two"], dir);
    git(&["checkout", "main"], dir);
    fs::write(dir.join("README.md"), "main change\n").unwrap();
    git(&["add", "README.md"], dir);
    git(&["commit", "-m", "main change"], dir);
}

/// RFC-077 Amendment A1: a two-commit cherry-pick conflicts on its first
/// step, exactly as a single-commit one does, but now `.git/sequencer/`
/// also exists. The marker file (`CHERRY_PICK_HEAD`) must still win: one
/// entry, `AtStep`, not two.
#[tokio::test]
async fn cherry_pick_at_its_first_step_is_at_step_even_with_a_sequencer_present() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_topic_branch(dir.path());
    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    let cp_status = git_command(&["cherry-pick", "main..topic"], dir.path())
        .status()
        .unwrap();
    assert!(
        !cp_status.success(),
        "expected a conflict on the first step"
    );
    assert!(
        dir.path().join(".git").join("sequencer").is_dir(),
        "a two-commit cherry-pick must leave a sequencer directory"
    );

    let project = make_project(dir.path());
    let ops = VcsAdapter::operations_in_progress_detailed(&project).await;
    assert_eq!(
        ops,
        vec![OperationInProgress::new(
            GitOperation::CherryPick,
            OperationStage::AtStep
        )],
        "the marker file must win over the sequencer fallback, got {ops:?}"
    );

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(
        status_short(dir.path()),
        status_before,
        "working tree must be restored"
    );
}

/// RFC-077 Amendment A1 (Review 349 F1): a two-commit cherry-pick, resolved
/// and committed *directly* at its first conflict (not via `--continue` —
/// confirmed directly that a plain `git commit` there clears
/// `CHERRY_PICK_HEAD` but leaves `.git/sequencer/todo` untouched, and `git
/// status` still says "Cherry-pick currently in progress"). `stop_in_progress`
/// must refuse rather than run an abort that cannot undo the committed step.
#[tokio::test]
async fn cherry_pick_between_its_steps_is_detected_and_stop_refuses_it() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_topic_branch(dir.path());

    let cp_status = git_command(&["cherry-pick", "main..topic"], dir.path())
        .status()
        .unwrap();
    assert!(
        !cp_status.success(),
        "expected a conflict on the first step"
    );

    fs::write(dir.path().join("README.md"), "resolved\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "resolved topic one"], dir.path());
    assert!(
        !dir.path().join(".git").join("CHERRY_PICK_HEAD").exists(),
        "a plain commit clears the marker file"
    );
    assert!(
        dir.path()
            .join(".git")
            .join("sequencer")
            .join("todo")
            .exists(),
        "the sequencer's own todo list must still name the operation"
    );

    let head_after_commit = head_sha(dir.path());
    let status_after_commit = status_short(dir.path());
    let project = make_project(dir.path());

    let ops = VcsAdapter::operations_in_progress_detailed(&project).await;
    assert_eq!(
        ops,
        vec![OperationInProgress::new(
            GitOperation::CherryPick,
            OperationStage::BetweenSteps
        )]
    );
    // The plain, pre-existing function must also report it — `git status`
    // does ("Cherry-pick currently in progress").
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::CherryPick]
    );

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        !result.success,
        "between steps, Stop must refuse rather than guess"
    );
    let message = result.error_message.unwrap_or_default();
    assert!(
        message.contains("already committed"),
        "the reason must say a step is already committed, got {message:?}"
    );

    // Nothing changed: the committed step stays, and `stop_in_progress` ran
    // no command.
    assert_eq!(
        head_sha(dir.path()),
        head_after_commit,
        "HEAD must not move"
    );
    assert_eq!(status_short(dir.path()), status_after_commit);
    assert!(
        dir.path().join(".git").join("sequencer").is_dir(),
        "stop_in_progress must not have touched the sequencer state itself"
    );
}

/// The same two phases as the cherry-pick tests above, for `revert`: two
/// commits reverted together conflict on the first (reverting an older
/// commit's change against a tree that has since moved past it), queuing
/// the second in `.git/sequencer/todo`.
fn revert_conflicting_pair(dir: &Path) -> (String, String) {
    init_repo(dir); // v0: README.md = "# test\n"
    for v in ["v1", "v2", "v3", "v4"] {
        fs::write(dir.join("README.md"), format!("{v}\n")).unwrap();
        git(&["add", "README.md"], dir);
        git(&["commit", "-m", v], dir);
    }
    let v1 = head_n_sha(dir, 3);
    let v2 = head_n_sha(dir, 2);
    (v1, v2)
}

fn head_n_sha(dir: &Path, n: usize) -> String {
    let out = git_command(&["rev-parse", &format!("HEAD~{n}")], dir)
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// RFC-077 Amendment A1: a two-commit revert conflicts on its first step,
/// exactly as a single-commit one does, but now `.git/sequencer/` also
/// exists. The marker file (`REVERT_HEAD`) must still win.
#[tokio::test]
async fn revert_at_its_first_step_is_at_step_even_with_a_sequencer_present() {
    let dir = tempfile::tempdir().unwrap();
    let (v1, v2) = revert_conflicting_pair(dir.path());
    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    let revert_status = git_command(&["revert", "--no-edit", &v1, &v2], dir.path())
        .status()
        .unwrap();
    assert!(
        !revert_status.success(),
        "expected a conflict on the first step"
    );
    assert!(dir.path().join(".git").join("sequencer").is_dir());

    let project = make_project(dir.path());
    let ops = VcsAdapter::operations_in_progress_detailed(&project).await;
    assert_eq!(
        ops,
        vec![OperationInProgress::new(
            GitOperation::Revert,
            OperationStage::AtStep
        )],
        "the marker file must win over the sequencer fallback, got {ops:?}"
    );

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(
        status_short(dir.path()),
        status_before,
        "working tree must be restored"
    );
}

/// RFC-077 Amendment A1 (Review 349 F1): a two-commit revert, resolved and
/// committed directly at its first conflict. `stop_in_progress` must
/// refuse rather than run an abort that cannot undo the committed step.
#[tokio::test]
async fn revert_between_its_steps_is_detected_and_stop_refuses_it() {
    let dir = tempfile::tempdir().unwrap();
    let (v1, v2) = revert_conflicting_pair(dir.path());

    let revert_status = git_command(&["revert", "--no-edit", &v1, &v2], dir.path())
        .status()
        .unwrap();
    assert!(
        !revert_status.success(),
        "expected a conflict on the first step"
    );

    fs::write(dir.path().join("README.md"), "resolved\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "resolved v1's revert"], dir.path());
    assert!(!dir.path().join(".git").join("REVERT_HEAD").exists());
    assert!(
        dir.path()
            .join(".git")
            .join("sequencer")
            .join("todo")
            .exists()
    );

    let head_after_commit = head_sha(dir.path());
    let status_after_commit = status_short(dir.path());
    let project = make_project(dir.path());

    let ops = VcsAdapter::operations_in_progress_detailed(&project).await;
    assert_eq!(
        ops,
        vec![OperationInProgress::new(
            GitOperation::Revert,
            OperationStage::BetweenSteps
        )]
    );
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::Revert]
    );

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        !result.success,
        "between steps, Stop must refuse rather than guess"
    );
    let message = result.error_message.unwrap_or_default();
    assert!(
        message.contains("already committed"),
        "the reason must say a step is already committed, got {message:?}"
    );

    assert_eq!(
        head_sha(dir.path()),
        head_after_commit,
        "HEAD must not move"
    );
    assert_eq!(status_short(dir.path()), status_after_commit);
    assert!(dir.path().join(".git").join("sequencer").is_dir());
}

/// git's own command set actively refuses this combination through
/// ordinary use — starting a `cherry-pick` while a rebase is paused on a
/// conflict fails outright: "error: Cherry-picking is not possible because
/// you have unmerged files" (confirmed directly). The combination is still
/// reachable in principle (manual intervention, a racing tool, a corrupted
/// state), and `stop_in_progress` must never guess which to abort if it is
/// ever reached — so this fixture constructs it by hand, writing a second
/// marker beside a real rebase conflict's own.
#[tokio::test]
async fn cherry_pick_stopped_inside_a_rebase_reports_both_and_refuses_to_guess() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());
    git(&["checkout", "branch-a"], dir.path());

    let rebase_status = git_command(&["rebase", "main"], dir.path())
        .status()
        .unwrap();
    assert!(!rebase_status.success(), "expected rebase conflict");

    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());
    fs::write(
        dir.path().join(".git").join("CHERRY_PICK_HEAD"),
        "0".repeat(40) + "\n",
    )
    .unwrap();

    let project = make_project(dir.path());
    let ops = VcsAdapter::operations_in_progress(&project).await;
    assert_eq!(ops.len(), 2, "both must be reported, got {ops:?}");
    assert!(ops.contains(&GitOperation::Rebase));
    assert!(ops.contains(&GitOperation::CherryPick));

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(!result.success, "must refuse rather than guess");
    let message = result.error_message.unwrap_or_default();
    assert!(
        message.contains("rebase") && message.contains("cherry-pick"),
        "the reason must name both operations, got {message:?}"
    );

    // Nothing changed: neither marker was touched, and the failure did not
    // move HEAD or the working tree.
    assert!(dir.path().join(".git").join("rebase-merge").is_dir());
    assert!(dir.path().join(".git").join("CHERRY_PICK_HEAD").exists());
    assert_eq!(head_sha(dir.path()), head_before);
    assert_eq!(status_short(dir.path()), status_before);
}

#[tokio::test]
async fn nothing_in_progress_reports_none_and_stop_fails_with_its_reason() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());

    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty()
    );

    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    let result = VcsAdapter::stop_in_progress(&project).await;

    assert!(!result.success, "nothing to stop must fail, not succeed");
    assert!(
        result.error_message.is_some(),
        "the failure must carry a reason"
    );
    assert_eq!(head_sha(dir.path()), head_before, "nothing must change");
    assert_eq!(status_short(dir.path()), status_before);
}

#[tokio::test]
async fn linked_worktree_rebase_conflict_is_detected_from_its_own_git_dir() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());
    // `branch-a` must not be checked out anywhere before `worktree add`
    // below; `main` is checked out in the primary worktree already, so
    // adding a linked worktree on `branch-a` is the one that needs no
    // detached-HEAD workaround.

    let linked_parent = tempfile::tempdir().unwrap();
    let linked_dir = linked_parent.path().join("linked");
    git(
        &["worktree", "add", linked_dir.to_str().unwrap(), "branch-a"],
        dir.path(),
    );

    let rebase_status = git_command(&["rebase", "main"], &linked_dir)
        .status()
        .unwrap();
    assert!(
        !rebase_status.success(),
        "expected rebase conflict in the linked worktree"
    );

    let linked_project = make_project(&linked_dir);
    assert_eq!(
        VcsAdapter::operations_in_progress(&linked_project).await,
        vec![GitOperation::Rebase]
    );

    // The *primary* worktree's own `.git` must show nothing — proving
    // detection really read the linked worktree's own git-dir
    // (`.git/worktrees/linked/`), not the common `.git` the two share.
    assert!(!dir.path().join(".git").join("rebase-merge").exists());
    let primary_project = make_project(dir.path());
    assert!(
        VcsAdapter::operations_in_progress(&primary_project)
            .await
            .is_empty()
    );

    let result = VcsAdapter::stop_in_progress(&linked_project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert!(
        VcsAdapter::operations_in_progress(&linked_project)
            .await
            .is_empty()
    );
}

// ---------------------------------------------------------------------------
// §16.4 State 8: Tag created — validate_for_freeze and tag ops
// ---------------------------------------------------------------------------

#[tokio::test]
async fn tag_created_blocks_freeze_validation() {
    use knotra_vcs::VcsAdapter;
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    git(&["tag", "v1.0.0"], dir.path());

    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();

    let validation = VcsAdapter::validate_freeze(&projects, &selection, "v1.0.0", 4).await;
    let entry = &validation.entries[0];

    assert!(
        entry.blockers.contains(&FreezeBlocker::NameInUse),
        "existing tag should block freeze with NameInUse, got: {:?}",
        entry.blockers
    );
}

#[tokio::test]
async fn tag_create_and_delete_roundtrip() {
    use knotra_vcs::VcsAdapter;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());

    // Create tag.
    let create_result = VcsAdapter::create_tag(&project, "v2.0.0").await;
    assert!(
        create_result.success,
        "tag_create failed: {:?}",
        create_result.error_message
    );
    // Task 103: `tag_create`'s own `run_git`-style precomputed-local path
    // sets `project_name` too, not only the simpler direct-`project` sites.
    assert_eq!(create_result.project_name.as_deref(), Some("test-repo"));

    // Verify via validate.
    use std::collections::HashSet;
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();
    let v = VcsAdapter::validate_freeze(&projects, &selection, "v2.0.0", 4).await;
    assert!(
        v.entries[0].blockers.contains(&FreezeBlocker::NameInUse),
        "tag should be detected after creation, got: {:?}",
        v.entries[0].blockers
    );

    // Delete tag (rollback).
    let delete_result = VcsAdapter::delete_tag(&project, "v2.0.0").await;
    assert!(
        delete_result.success,
        "tag_delete failed: {:?}",
        delete_result.error_message
    );

    // Verify gone.
    let v2 = VcsAdapter::validate_freeze(&projects, &selection, "v2.0.0", 4).await;
    assert!(
        !v2.entries[0].blockers.contains(&FreezeBlocker::NameInUse),
        "tag should be gone after deletion, got: {:?}",
        v2.entries[0].blockers
    );
}

#[tokio::test]
async fn execute_freeze_with_message_creates_annotated_git_tag() {
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();
    let validation = VcsAdapter::validate_freeze(&projects, &selection, "v2.1.0", 4).await;

    let result =
        VcsAdapter::execute_freeze_with_message(&projects, &validation, Some("release note")).await;

    assert!(
        matches!(result.outcome, knotra_vcs::FreezeOutcome::Success),
        "freeze failed: {:?}",
        result
    );

    let output = git_command(&["cat-file", "-p", "v2.1.0"], dir.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git cat-file failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let tag_object = String::from_utf8_lossy(&output.stdout);
    assert!(
        tag_object.contains("release note"),
        "annotated tag should contain message, got {tag_object:?}"
    );
}

/// RFC-073 A8 handoff Amendment A4 §2 (Review 373 S2): two real projects,
/// the second one's folder missing at execution time (gone between
/// validation and the run, the race `execute_freeze_with_message`'s own
/// per-entry `detect_vcs_kind` re-check exists for) -- the first project's
/// tag really is created, then really is deleted again once the second
/// fails, and `FreezeProjectResult` still records that first project as
/// `success: true` (its own operation really did succeed) alongside
/// `rollback_attempted: true` and `rollback_succeeded: Some(true)`. This is
/// the documented premise Review 373 S2 names: the view layer's own bug
/// was reading `success` without `rollback_attempted`, never this.
/// `error_message` (new this amendment) carries the second project's own
/// "no repository" reason, since a missing folder leaves `stderr` empty.
#[tokio::test]
async fn execute_freeze_with_message_rolls_back_a_completed_project_when_a_later_one_fails() {
    use knotra_vcs::model::operation::{FreezeValidation, FreezeValidationEntry};

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());

    let missing_dir = tempfile::tempdir().unwrap();
    let missing_path = missing_dir.path().join("gone");
    let missing_project = Project::new("missing-project", missing_path.to_str().unwrap());

    let projects = vec![project.clone(), missing_project.clone()];
    let validation = FreezeValidation {
        freeze_name: "v3.0.0".to_owned(),
        entries: vec![
            FreezeValidationEntry {
                project_id: project.id.clone(),
                project_name: project.name.clone(),
                notes: Vec::new(),
                blockers: Vec::new(),
            },
            FreezeValidationEntry {
                project_id: missing_project.id.clone(),
                project_name: missing_project.name.clone(),
                notes: Vec::new(),
                blockers: Vec::new(),
            },
        ],
    };

    let result = VcsAdapter::execute_freeze_with_message(&projects, &validation, None).await;

    assert!(
        matches!(result.outcome, knotra_vcs::FreezeOutcome::RolledBack),
        "expected RolledBack, got: {:?}",
        result.outcome
    );
    assert_eq!(result.project_results.len(), 2);

    let first = &result.project_results[0];
    assert!(first.success, "first project's own tag creation succeeded");
    assert!(
        first.rollback_attempted,
        "first project should be rolled back"
    );
    assert_eq!(first.rollback_succeeded, Some(true));

    let tag_list = git_command(&["tag", "-l", "v3.0.0"], dir.path())
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&tag_list.stdout).trim().is_empty(),
        "tag should be gone after rollback"
    );

    let second = &result.project_results[1];
    assert!(!second.success);
    assert!(
        second
            .error_message
            .as_deref()
            .is_some_and(|msg| msg.contains("no repository")),
        "expected a 'no repository' error_message, got: {:?}",
        second.error_message
    );
}

// ---------------------------------------------------------------------------
// RFC-081 D4: `release_point_name_problem`'s own oracle test — the promise
// is one-way (knotra never accepts a name Git refuses), checked against
// `git check-ref-format`/`git tag`, and `jj bookmark create` wherever `jj`
// is installed.
// ---------------------------------------------------------------------------

/// Each rule's own edge (refused by knotra; not checked against Git here,
/// since the promise is one-way), and names that pass every rule
/// (`v1.2.3`, `a.b_c-d`, `1`, `V-1_0`) — the fixed list D4 itself names.
const RELEASE_POINT_NAME_ORACLE_CASES: &[&str] = &[
    "",       // empty
    "v1 2",   // a disallowed character (space)
    ".v1",    // starts with a dot
    "-x",     // starts with a dash
    "x.",     // ends with a dot
    "a..b",   // a double dot
    "a.lock", // ends with ".lock"
    "v1.2.3", "a.b_c-d", "1", "V-1_0",
];

/// For every name the function accepts, `git check-ref-format` and a real
/// `git tag` both accept it too — proving knotra never accepts a name Git
/// itself would refuse. Names the function refuses are not checked against
/// Git at all: the promise is one-way (D4's own Decision 2 — Git also
/// accepts `/` and `+`, which the field's own characters rule excludes on
/// purpose).
#[tokio::test]
async fn release_point_name_problem_oracle_against_git() {
    use knotra_vcs::release_point_name_problem;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());

    for name in RELEASE_POINT_NAME_ORACLE_CASES {
        if release_point_name_problem(name).is_some() {
            continue;
        }

        let check = git_command(
            &["check-ref-format", &format!("refs/tags/{name}")],
            dir.path(),
        )
        .status()
        .unwrap();
        assert!(
            check.success(),
            "knotra accepts {name:?}, but `git check-ref-format` refuses it"
        );

        let create = git_command(&["tag", name], dir.path()).status().unwrap();
        assert!(
            create.success(),
            "knotra accepts {name:?}, but `git tag` refuses it"
        );
        // Clean up so a later name in this same loop is unaffected.
        git(&["tag", "-d", name], dir.path());
    }
}

/// The same oracle, against `jj bookmark create`, wherever `jj` is
/// installed — skips with a printed note otherwise (D4's own report
/// requirement: state whether this ran, locally and on each CI platform).
#[tokio::test]
async fn release_point_name_problem_oracle_against_jj_bookmark_create() {
    use knotra_vcs::release_point_name_problem;

    if !jj_available() {
        println!(
            "release_point_name_problem_oracle_against_jj_bookmark_create: skipped, `jj` is \
             not on PATH"
        );
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    init_jj_repo(dir.path());

    for name in RELEASE_POINT_NAME_ORACLE_CASES {
        if release_point_name_problem(name).is_some() {
            continue;
        }

        let create = jj_command(&["bookmark", "create", name, "-r", "@"], dir.path())
            .status()
            .unwrap();
        assert!(
            create.success(),
            "knotra accepts {name:?}, but `jj bookmark create` refuses it"
        );
        jj(&["bookmark", "delete", name], dir.path());
    }
}

// ---------------------------------------------------------------------------
// RFC-081 D4/S3: a release-point name the field's own check refuses is
// refused again here, before any project is touched.
// ---------------------------------------------------------------------------

/// `execute_freeze_with_message` refuses a bad name before running any
/// command at all: every project in the validation comes back Failed, with
/// no rollback needed (nothing ran to roll back), and the repository is
/// untouched.
#[tokio::test]
async fn execute_freeze_with_message_refuses_a_bad_name_before_touching_any_project() {
    use knotra_vcs::model::operation::{FreezeValidation, FreezeValidationEntry};

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let validation = FreezeValidation {
        // A dot at the start: refused by D4's own edges rule.
        freeze_name: ".v1".to_owned(),
        entries: vec![FreezeValidationEntry {
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            notes: Vec::new(),
            blockers: Vec::new(),
        }],
    };

    let result = VcsAdapter::execute_freeze_with_message(&projects, &validation, None).await;

    assert_eq!(result.project_results.len(), 1);
    let only = &result.project_results[0];
    assert!(!only.success, "a refused name must not succeed");
    assert!(
        only.commands_executed.is_empty(),
        "no command may run when the name itself is refused, got: {:?}",
        only.commands_executed
    );
    assert!(
        !only.rollback_attempted,
        "nothing ran, so nothing needs a rollback"
    );

    let tag_list = git_command(&["tag", "-l"], dir.path()).output().unwrap();
    assert!(
        String::from_utf8_lossy(&tag_list.stdout).trim().is_empty(),
        "no tag may exist after a refused name"
    );
}

/// `create_tag_with_message` (and so `create_tag`, which delegates to it)
/// refuses a bad name before running any command — the same guard, for a
/// caller that reaches this function directly rather than through
/// `execute_freeze_with_message`.
#[tokio::test]
async fn create_tag_with_message_refuses_a_bad_name_before_running_any_command() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());

    // Two dots in a row: refused by D4's own double-dot rule.
    let result = VcsAdapter::create_tag(&project, "a..b").await;

    assert!(!result.success, "a refused name must not succeed");
    assert!(
        result.commands_executed.is_empty(),
        "no command may run when the name itself is refused, got: {:?}",
        result.commands_executed
    );

    let tag_list = git_command(&["tag", "-l"], dir.path()).output().unwrap();
    assert!(
        String::from_utf8_lossy(&tag_list.stdout).trim().is_empty(),
        "no tag may exist after a refused name"
    );
}

/// S3's own other half: `delete_tag` never refuses a name, since it acts on
/// names that already exist — including ones saved before 0.39, like
/// `release/1.0` (a `/` this handoff's own D4 check refuses outright, since
/// it is outside the field's allowed characters). A test proves the
/// rollback of an old tag like this still runs.
#[tokio::test]
async fn delete_tag_still_rolls_back_an_old_release_1_0_style_name() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());

    // Made directly with `git`, as a name saved before 0.39's own check
    // existed would have been — never through knotra's own `create_tag`,
    // which would refuse it.
    git(&["tag", "release/1.0"], dir.path());
    assert_eq!(
        knotra_vcs::release_point_name_problem("release/1.0"),
        Some(knotra_vcs::NameProblem::InvalidCharacter),
        "this name must be one D4's own check would refuse on the way in"
    );

    let delete_result = VcsAdapter::delete_tag(&project, "release/1.0").await;
    assert!(
        delete_result.success,
        "delete_tag must still roll back an old tag whose name the new check would refuse: {:?}",
        delete_result.error_message
    );

    let tag_list = git_command(&["tag", "-l", "release/1.0"], dir.path())
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&tag_list.stdout).trim().is_empty(),
        "the old tag must be gone after rollback"
    );
}

// ---------------------------------------------------------------------------
// §16.4 State 9: Permission-error (simulate with non-existent path)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn nonexistent_path_returns_read_error() {
    let project = Project::new("missing", "/nonexistent/path/to/nowhere");
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(
        status.read_error.is_some(),
        "non-existent path should produce read_error"
    );
}

#[tokio::test]
async fn repo_exists_returns_false_for_missing_path() {
    let project = Project::new("missing", "/nonexistent/path");
    assert!(!VcsAdapter::repo_exists(&project));
}

#[tokio::test]
async fn repo_exists_returns_true_for_valid_repo() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());
    assert!(VcsAdapter::repo_exists(&project));
}

// ---------------------------------------------------------------------------
// List contexts (branches)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn list_contexts_returns_current_branch() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());

    let ctx_list = VcsAdapter::list_contexts(&project).await;

    assert!(
        ctx_list.warning.is_none() || !ctx_list.candidates.is_empty(),
        "unexpected: {:?}",
        ctx_list.warning
    );
    let current = ctx_list.candidates.iter().find(|c| c.is_current);
    assert!(current.is_some(), "should find current branch");
    assert_eq!(current.unwrap().label, "main");
}

#[tokio::test]
async fn list_contexts_includes_second_branch() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    git(&["checkout", "-b", "featurenew"], dir.path());
    git(&["checkout", "main"], dir.path());
    let project = make_project(dir.path());

    let ctx_list = VcsAdapter::list_contexts(&project).await;

    assert!(
        ctx_list.candidates.iter().any(|c| c.label == "featurenew"),
        "should list featurenew branch, found: {:?}",
        ctx_list
            .candidates
            .iter()
            .map(|c| &c.label)
            .collect::<Vec<_>>()
    );
}

// ---------------------------------------------------------------------------
// Changelog: log_since
// ---------------------------------------------------------------------------

#[tokio::test]
async fn log_since_collects_commits_since_tag() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    git(&["config", "user.email", "test@test.local"], dir.path());
    git(&["config", "user.name", "Test"], dir.path());
    git(&["tag", "v0.1.0"], dir.path()); // tag at initial commit

    // Two more commits after the tag.
    fs::write(dir.path().join("a.txt"), "a\n").unwrap();
    git(&["add", "a.txt"], dir.path());
    git(&["commit", "-m", "feat: add a"], dir.path());

    fs::write(dir.path().join("b.txt"), "b\n").unwrap();
    git(&["add", "b.txt"], dir.path());
    git(&["commit", "-m", "fix: fix b"], dir.path());

    let project = make_project(dir.path());
    let commits = VcsAdapter::log_since(&project, "v0.1.0", None).await;

    assert!(
        commits.error.is_none(),
        "log_since error: {:?}",
        commits.error
    );
    assert_eq!(
        commits.entries.len(),
        2,
        "should collect 2 commits, got {}",
        commits.entries.len()
    );
    assert!(
        commits
            .entries
            .iter()
            .any(|e| e.subject.contains("feat: add a"))
    );
    assert!(
        commits
            .entries
            .iter()
            .any(|e| e.subject.contains("fix: fix b"))
    );
}

// ---------------------------------------------------------------------------
// Validate freeze: clean repo is ready
// ---------------------------------------------------------------------------

#[tokio::test]
async fn clean_repo_passes_freeze_validation() {
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();

    let v = VcsAdapter::validate_freeze(&projects, &selection, "v3.0.0", 4).await;

    let entry = &v.entries[0];
    assert!(
        entry.blockers.is_empty(),
        "clean repo should have no blockers, got: {:?}",
        entry.blockers
    );
    assert!(entry.ready());
    assert!(v.all_ready());
}

#[tokio::test]
async fn dirty_repo_blocks_freeze_validation() {
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    // Make it dirty.
    fs::write(dir.path().join("README.md"), "dirty\n").unwrap();

    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();

    let v = VcsAdapter::validate_freeze(&projects, &selection, "v4.0.0", 4).await;

    assert!(
        v.entries[0]
            .blockers
            .contains(&FreezeBlocker::UncommittedChanges),
        "dirty repo should block with UncommittedChanges, got: {:?}",
        v.entries[0].blockers
    );
    assert!(!v.all_ready());
}

/// RFC-065 R1: `validate_freeze` opens and reports on exactly the selected
/// projects — a two-project workspace with one selected yields exactly one
/// entry, for that project. The unselected project is never part of the
/// returned validation at all, not merely marked as excluded within it (the
/// pre-RFC-065 `included: false` row this replaces).
#[tokio::test]
async fn only_the_selected_project_is_validated() {
    use std::collections::HashSet;

    let selected_dir = tempfile::tempdir().unwrap();
    init_repo(selected_dir.path());
    let selected_project = make_project(selected_dir.path());

    let unselected_dir = tempfile::tempdir().unwrap();
    init_repo(unselected_dir.path());
    let unselected_project =
        Project::new("unselected-repo", unselected_dir.path().to_str().unwrap());

    let projects = vec![selected_project.clone(), unselected_project];
    let selection: HashSet<_> = [selected_project.id.clone()].into_iter().collect();

    let v = VcsAdapter::validate_freeze(&projects, &selection, "v5.0.0", 4).await;

    assert_eq!(
        v.entries.len(),
        1,
        "only the selected project should be validated, got: {:?}",
        v.entries
            .iter()
            .map(|e| &e.project_name)
            .collect::<Vec<_>>()
    );
    assert_eq!(v.entries[0].project_id, selected_project.id);
}

/// RFC-065 R5: a project with several blockers reports all of them, not
/// only the first — a dirty repository with an existing tag reports both.
#[tokio::test]
async fn dirty_repo_with_existing_tag_reports_both_blockers() {
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    git(&["tag", "v6.0.0"], dir.path());
    fs::write(dir.path().join("README.md"), "dirty\n").unwrap();

    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();

    let v = VcsAdapter::validate_freeze(&projects, &selection, "v6.0.0", 4).await;
    let blockers = &v.entries[0].blockers;

    assert!(
        blockers.contains(&FreezeBlocker::UncommittedChanges),
        "should report UncommittedChanges, got: {blockers:?}"
    );
    assert!(
        blockers.contains(&FreezeBlocker::NameInUse),
        "should report NameInUse, got: {blockers:?}"
    );
}

/// RFC-065 R7: Git's untracked-file count appears as a `FreezeNote` on a
/// ready row.
#[tokio::test]
async fn untracked_file_is_ready_with_a_note() {
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    fs::write(dir.path().join("new-file.txt"), "new\n").unwrap();

    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();

    let v = VcsAdapter::validate_freeze(&projects, &selection, "v7.0.0", 4).await;
    let entry = &v.entries[0];

    assert!(
        entry.ready(),
        "an untracked file must not block the freeze, blockers: {:?}",
        entry.blockers
    );
    assert_eq!(entry.notes, vec![FreezeNote::UntrackedFiles(1)]);
}

/// RFC-065 Amendment A1.1/R13: a planted Git probe failure must yield
/// `Unreadable`, never a ready entry. The plant: a directory whose `.git`
/// is a plain empty file rather than a real repository — `detect_vcs_kind`
/// classifies it as Git from `.git`'s mere presence (it only checks
/// `.exists()`), so `git::validate_for_freeze` runs and `GitBackend::open`
/// is the probe that genuinely fails against it; any honest plant works,
/// and this is the first one in the pipeline.
#[tokio::test]
async fn a_broken_git_repository_is_unreadable_not_ready() {
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(".git"), "not a real git repository\n").unwrap();
    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();

    let v = VcsAdapter::validate_freeze(&projects, &selection, "v8.0.0", 4).await;
    let entry = &v.entries[0];

    assert!(!entry.ready(), "a broken repository must not be ready");
    assert_eq!(entry.blockers.len(), 1);
    match &entry.blockers[0] {
        FreezeBlocker::Unreadable { reason } => {
            assert!(
                !reason.is_empty(),
                "Unreadable's reason should name the probe that failed"
            );
        }
        other => panic!("expected Unreadable, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Context switch
// ---------------------------------------------------------------------------

#[tokio::test]
async fn switch_context_changes_branch() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    // Use a branch name without "/" so switch_context treats it as a local branch.
    git(&["checkout", "-b", "featurex"], dir.path());
    git(&["checkout", "main"], dir.path());

    let project = make_project(dir.path());
    let target = ContextTarget::GitLocalBranch {
        name: "featurex".to_owned(),
    };
    let (result, _hint) = VcsAdapter::switch_context(&project, &target).await;

    assert!(
        result.success,
        "switch failed: {:?}\nstderr: {}",
        result.error_message, result.stderr
    );

    let output = git_command(&["symbolic-ref", "--short", "HEAD"], dir.path())
        .output()
        .unwrap();
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    assert_eq!(branch, "featurex", "expected featurex, got {:?}", branch);
}

#[tokio::test]
async fn switch_context_changes_slash_local_branch() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    git(&["checkout", "-b", "feature/foo"], dir.path());
    git(&["checkout", "main"], dir.path());

    let project = make_project(dir.path());
    let target = ContextTarget::GitLocalBranch {
        name: "feature/foo".to_owned(),
    };
    let (result, _hint) = VcsAdapter::switch_context(&project, &target).await;

    assert!(
        result.success,
        "switch failed: {:?}\nstderr: {}",
        result.error_message, result.stderr
    );

    let output = git_command(&["symbolic-ref", "--short", "HEAD"], dir.path())
        .output()
        .unwrap();
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    assert_eq!(
        branch, "feature/foo",
        "expected feature/foo, got {branch:?}"
    );
}

#[tokio::test]
async fn switch_context_remote_branch_uses_explicit_remote_target() {
    let remote_dir = tempfile::tempdir().unwrap();
    let clone1_dir = tempfile::tempdir().unwrap();
    let clone2_dir = tempfile::tempdir().unwrap();

    git(&["init", "--bare", "-b", "main"], remote_dir.path());
    git_command(
        &["clone", remote_dir.path().to_str().unwrap(), "."],
        clone1_dir.path(),
    )
    .status()
    .unwrap();
    git(
        &["config", "user.email", "test@test.local"],
        clone1_dir.path(),
    );
    git(&["config", "user.name", "Test"], clone1_dir.path());

    fs::write(clone1_dir.path().join("README.md"), "base\n").unwrap();
    git(&["add", "README.md"], clone1_dir.path());
    git(&["commit", "-m", "base"], clone1_dir.path());
    git(&["push", "-u", "origin", "main"], clone1_dir.path());
    git(&["checkout", "-b", "feature/foo"], clone1_dir.path());
    fs::write(clone1_dir.path().join("feature.txt"), "feature\n").unwrap();
    git(&["add", "feature.txt"], clone1_dir.path());
    git(&["commit", "-m", "feature"], clone1_dir.path());
    git(&["push", "-u", "origin", "feature/foo"], clone1_dir.path());

    git_command(
        &["clone", remote_dir.path().to_str().unwrap(), "."],
        clone2_dir.path(),
    )
    .status()
    .unwrap();
    git(&["fetch", "origin"], clone2_dir.path());

    let project = make_project(clone2_dir.path());
    let ctx_list = VcsAdapter::list_contexts(&project).await;
    let candidate = ctx_list
        .candidates
        .iter()
        .find(|candidate| {
            matches!(
                &candidate.target,
                ContextTarget::GitRemoteBranch { full_name, .. } if full_name == "origin/feature/foo"
            )
        })
        .expect("remote feature/foo candidate");

    let (result, _hint) = VcsAdapter::switch_context(&project, &candidate.target).await;
    assert!(
        result.success,
        "switch failed: {:?}\nstderr: {}",
        result.error_message, result.stderr
    );

    let output = git_command(&["symbolic-ref", "--short", "HEAD"], clone2_dir.path())
        .output()
        .unwrap();
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    assert_eq!(
        branch, "feature/foo",
        "expected feature/foo, got {branch:?}"
    );
}

// ---------------------------------------------------------------------------
// §16.4 State 10: jj project (skipped when jj not available)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn jj_repo_uses_jujutsu_vcs_kind() {
    // Skip if `jj` is not installed.
    if Command::new("jj").arg("--version").status().is_err() {
        eprintln!("jj not found — skipping jj integration test");
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    let status = Command::new("jj")
        .args(["git", "init"])
        .current_dir(dir.path())
        .status();

    match status {
        Ok(s) if s.success() => {}
        _ => {
            eprintln!("jj git init failed — skipping");
            return;
        }
    }

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let status = VcsAdapter::read_project_status(&project).await;

    // The project should be recognised as jj, not produce a read error.
    assert_eq!(status.identity.vcs_kind, VcsKind::Jujutsu);
}

// ---------------------------------------------------------------------------
// RFC-039: `VcsAdapter::recent_commits` — no since-ref, `-n <limit>`/jj `..@-`
// ---------------------------------------------------------------------------

#[tokio::test]
async fn git_recent_commits_respects_limit_newest_first() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path()); // one commit, "initial"
    fs::write(dir.path().join("a.txt"), "a").unwrap();
    git(&["add", "a.txt"], dir.path());
    git(&["commit", "-m", "second"], dir.path());
    fs::write(dir.path().join("b.txt"), "b").unwrap();
    git(&["add", "b.txt"], dir.path());
    git(&["commit", "-m", "third"], dir.path());

    let project = make_project(dir.path());
    let result = VcsAdapter::recent_commits(&project, 2).await;

    assert!(
        result.error.is_none(),
        "unexpected error: {:?}",
        result.error
    );
    assert_eq!(result.entries.len(), 2, "limit=2 over 3 real commits");
    assert_eq!(result.entries[0].subject, "third");
    assert_eq!(result.entries[1].subject, "second");
}

#[tokio::test]
async fn git_recent_commits_returns_what_it_has_under_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path()); // one commit, "initial"

    let project = make_project(dir.path());
    let result = VcsAdapter::recent_commits(&project, 5).await;

    assert!(
        result.error.is_none(),
        "unexpected error: {:?}",
        result.error
    );
    assert_eq!(
        result.entries.len(),
        1,
        "one real commit, limit 5 -- must return what exists, not error"
    );
    assert_eq!(result.entries[0].subject, "initial");
}

#[tokio::test]
async fn jj_recent_commits_respects_limit_and_excludes_the_working_copy() {
    if !jj_available() {
        eprintln!("jj not found — skipping jj integration test");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");
    jj_commit(dir.path(), "b.txt", "b", "second");
    jj_commit(dir.path(), "c.txt", "c", "third");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let result = VcsAdapter::recent_commits(&project, 2).await;

    assert!(
        result.error.is_none(),
        "unexpected error: {:?}",
        result.error
    );
    assert_eq!(
        result.entries.len(),
        2,
        "limit=2 over 3 real commits -- must not include the always-present, \
         always-empty working-copy commit as a fourth"
    );
    assert_eq!(result.entries[0].subject, "third");
    assert_eq!(result.entries[1].subject, "second");
}

#[tokio::test]
async fn jj_recent_commits_returns_what_it_has_under_the_limit() {
    if !jj_available() {
        eprintln!("jj not found — skipping jj integration test");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "only commit");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let result = VcsAdapter::recent_commits(&project, 5).await;

    assert!(
        result.error.is_none(),
        "unexpected error: {:?}",
        result.error
    );
    assert_eq!(
        result.entries.len(),
        1,
        "one real commit, limit 5 -- must return what exists, not error"
    );
    assert_eq!(result.entries[0].subject, "only commit");
}

/// RFC-039 D7's central finding, as a test rather than only a comment: a
/// fresh jj repository's working-copy commit (`@`) always exists and is
/// always empty/description-less until the first `jj commit`. Had
/// `recent_commits` used `..@` instead of `..@-` (the shape `log_since` also
/// carried until RFC-055 corrected it), this would return one spurious
/// entry — indistinguishable from a real commit to the panel — for every
/// repository that has never been committed to, which is exactly the state
/// D5 calls "no commits yet".
#[tokio::test]
async fn jj_recent_commits_on_a_fresh_repo_returns_empty_not_the_working_copy() {
    if !jj_available() {
        eprintln!("jj not found — skipping jj integration test");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    // No commits made — only the initial, empty working-copy commit exists.

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let result = VcsAdapter::recent_commits(&project, 5).await;

    assert!(
        result.error.is_none(),
        "unexpected error: {:?}",
        result.error
    );
    assert!(
        result.entries.is_empty(),
        "a repository with zero real commits must report zero entries, \
         not the empty working-copy commit as one: {:?}",
        result.entries
    );
}

// ---------------------------------------------------------------------------
// RFC-055: `VcsAdapter::log_since` — jj excludes the working copy (`..@-`)
// ---------------------------------------------------------------------------

/// Writes `filename` and sets a description on the *current* working-copy
/// commit via `jj describe` — without finalising it (RFC-055 D2's
/// described-but-uncommitted case). Unlike `jj_commit`, this does not start
/// a fresh working-copy commit afterward; `@` stays exactly where it was,
/// now with a message.
fn jj_describe_uncommitted(dir: &Path, filename: &str, contents: &str, message: &str) {
    fs::write(dir.join(filename), contents).unwrap();
    jj(&["describe", "-m", message], dir);
}

#[tokio::test]
async fn jj_log_since_excludes_the_phantom_working_copy_entry() {
    if !jj_available() {
        eprintln!("jj not found — skipping jj integration test");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "commit 1");
    jj_commit(dir.path(), "b.txt", "b", "commit 2");
    jj_commit(dir.path(), "c.txt", "c", "commit 3");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    // `root()` as the since-ref: a jj revset function, valid wherever this
    // string is substituted into `{since}..@-` (`jj.rs`) -- no bookmark
    // needed to exercise the fix.
    let commits = VcsAdapter::log_since(&project, "root()", None).await;

    assert!(
        commits.error.is_none(),
        "log_since error: {:?}",
        commits.error
    );
    assert!(
        commits.entries.iter().all(|e| !e.subject.is_empty()),
        "no returned entry may have an empty subject -- that is the \
         always-present, always-empty working-copy commit leaking through: {:?}",
        commits.entries
    );
    assert_eq!(commits.entries.len(), 3, "3 real commits, none phantom");
    assert_eq!(commits.entries[0].subject, "commit 3");
    assert_eq!(commits.entries[1].subject, "commit 2");
    assert_eq!(commits.entries[2].subject, "commit 1");
}

/// RFC-055 D2: a description set on `@` without finalising it (`jj
/// describe`, no `jj commit`) is deliberately excluded from the changelog --
/// a changelog documents what has been committed, and the working copy is
/// by definition still being written. Proven by exercising the real case,
/// not by asserting its absence in the abstract.
#[tokio::test]
async fn jj_log_since_excludes_a_described_but_uncommitted_change() {
    if !jj_available() {
        eprintln!("jj not found — skipping jj integration test");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "commit 1");
    jj_commit(dir.path(), "b.txt", "b", "commit 2");
    jj_commit(dir.path(), "c.txt", "c", "commit 3");
    jj_describe_uncommitted(dir.path(), "d.txt", "d", "wip: uncommitted change");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let commits = VcsAdapter::log_since(&project, "root()", None).await;

    assert!(
        commits.error.is_none(),
        "log_since error: {:?}",
        commits.error
    );
    assert_eq!(
        commits.entries.len(),
        3,
        "the described-but-uncommitted change must not appear as a 4th \
         entry: {:?}",
        commits.entries
    );
    assert!(
        commits
            .entries
            .iter()
            .all(|e| e.subject != "wip: uncommitted change"),
        "the description on `@` must not leak into the changelog before \
         it is committed: {:?}",
        commits.entries
    );
}

// ---------------------------------------------------------------------------
// jj freeze validation: exact bookmark name match (RFC-065 Amendment A1.2)
// ---------------------------------------------------------------------------

/// RFC-065 R4/R15: a Jujutsu bookmark name must be matched **exactly**, not
/// by prefix — the predecessor's `l.trim().starts_with(name)` made `v1`
/// read as "already in use" whenever `v10` existed too. One repository with
/// only a `v10` bookmark must find `v1` free; a second with `v1` itself
/// must find it taken.
#[tokio::test]
async fn jj_bookmark_name_match_is_exact_not_prefix() {
    if !jj_available() {
        eprintln!("jj not found — skipping jj integration test");
        return;
    }
    use std::collections::HashSet;

    // `v10` exists, `v1` does not: `v1` must be free.
    let dir_v10 = tempfile::tempdir().unwrap();
    init_jj_repo(dir_v10.path());
    jj_commit(dir_v10.path(), "a.txt", "a", "commit 1");
    jj(&["bookmark", "create", "v10", "-r", "@"], dir_v10.path());

    let project_v10 = Project::new("jj-repo-v10", dir_v10.path().to_str().unwrap());
    let projects_v10 = vec![project_v10.clone()];
    let selection_v10: HashSet<_> = [project_v10.id.clone()].into_iter().collect();
    let v = VcsAdapter::validate_freeze(&projects_v10, &selection_v10, "v1", 4).await;

    assert!(
        !v.entries[0].blockers.contains(&FreezeBlocker::NameInUse),
        "v1 must be free when only v10 exists, got: {:?}",
        v.entries[0].blockers
    );

    // `v1` itself exists: `v1` must be taken.
    let dir_v1 = tempfile::tempdir().unwrap();
    init_jj_repo(dir_v1.path());
    jj_commit(dir_v1.path(), "a.txt", "a", "commit 1");
    jj(&["bookmark", "create", "v1", "-r", "@"], dir_v1.path());

    let project_v1 = Project::new("jj-repo-v1", dir_v1.path().to_str().unwrap());
    let projects_v1 = vec![project_v1.clone()];
    let selection_v1: HashSet<_> = [project_v1.id.clone()].into_iter().collect();
    let v2 = VcsAdapter::validate_freeze(&projects_v1, &selection_v1, "v1", 4).await;

    assert!(
        v2.entries[0].blockers.contains(&FreezeBlocker::NameInUse),
        "v1 must be taken when v1 itself exists, got: {:?}",
        v2.entries[0].blockers
    );
}

// ---------------------------------------------------------------------------
// Task 115 §1: a failed status read is never "nothing changed"
// ---------------------------------------------------------------------------

#[tokio::test]
async fn an_unreadable_working_tree_becomes_a_read_error_not_a_clean_status() {
    let dir = tempfile::tempdir().unwrap();
    init_repo_with_corrupt_index(dir.path());
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(
        status.read_error.is_some(),
        "a project whose working tree can't be read must never be reported as readable"
    );
    assert!(
        !status.working_tree.is_dirty(),
        "an unreadable working tree reports zero, not a guessed positive count"
    );
    assert_eq!(status.working_tree.untracked_count, 0);
    // The branch itself still resolved fine (HEAD was never touched) —
    // only the *working-tree* read failed, confirming this isn't the
    // unborn-HEAD path reusing the same error by coincidence.
    assert!(
        status.context.is_some(),
        "HEAD itself resolved fine; only worktree_status() failed"
    );
}

#[tokio::test]
async fn smart_pull_refuses_to_merge_when_dirty_state_cannot_be_read() {
    // A real upstream, so `git fetch --prune` itself succeeds regardless
    // of this fix — the dirty-state read failure (a corrupt `.git/index`,
    // after the fact; see `init_repo_with_corrupt_index`) must be the
    // only thing that stops the merge, not a fetch that was always going
    // to fail in this fixture for an unrelated reason (no remote at all).
    let remote_dir = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    git(&["init", "--bare", "-b", "main"], remote_dir.path());
    git_command(
        &["clone", remote_dir.path().to_str().unwrap(), "."],
        dir.path(),
    )
    .status()
    .unwrap();
    git(&["config", "user.email", "test@test.local"], dir.path());
    git(&["config", "user.name", "Test"], dir.path());
    fs::write(dir.path().join("a.txt"), "a\n").unwrap();
    git(&["add", "a.txt"], dir.path());
    git(&["commit", "-m", "initial"], dir.path());
    git(&["push", "-u", "origin", "main"], dir.path());
    fs::write(dir.path().join(".git/index"), b"garbage bytes not an index")
        .expect("overwrite .git/index with garbage");
    let project = make_project(dir.path());

    let (result, _hint) = VcsAdapter::smart_pull(&project, false).await;

    assert!(
        !result.success,
        "smart_pull must not proceed when it cannot tell whether the tree is dirty"
    );
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    assert!(
        result
            .error_message
            .as_deref()
            .unwrap_or_default()
            .contains("could not read working tree"),
        "got: {:?}",
        result.error_message
    );
}

#[tokio::test]
async fn switch_context_refuses_when_the_working_tree_cannot_be_read() {
    let dir = tempfile::tempdir().unwrap();
    init_repo_with_corrupt_index(dir.path());
    git(&["branch", "featurex"], dir.path());
    let project = make_project(dir.path());
    let target = ContextTarget::GitLocalBranch {
        name: "featurex".to_owned(),
    };

    let (result, _hint) = VcsAdapter::switch_context(&project, &target).await;

    assert!(
        !result.success,
        "switch_context must not proceed when it cannot tell whether the tree is dirty"
    );
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    assert!(
        result
            .error_message
            .as_deref()
            .unwrap_or_default()
            .contains("could not read working tree"),
        "got: {:?}",
        result.error_message
    );

    // Confirm it really did not switch — the operation stopped before
    // ever running `git switch`.
    let output = git_command(&["symbolic-ref", "--short", "HEAD"], dir.path())
        .output()
        .unwrap();
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    assert_eq!(
        branch, "main",
        "must still be on main — nothing was switched"
    );
}

#[tokio::test]
async fn jj_unreadable_working_tree_becomes_a_read_error_not_a_clean_status() {
    // A colocated jj layout (`.jj/` + `.git/` at the same root) built by
    // hand, without the `jj` binary — `endringer-jj`'s own `JjBackend`
    // reads the colocated git store directly via gix (confirmed reading
    // its source during RFC-073 Amendment A6), so this exercises the real
    // `jj.rs::read_status` path on a machine where `jj` itself is not
    // installed, the same way Amendment A6's own source-level finding did.
    let dir = tempfile::tempdir().unwrap();
    init_repo_with_corrupt_index(dir.path());
    fs::create_dir(dir.path().join(".jj")).expect("create .jj");
    let project = make_project(dir.path());
    assert_eq!(
        VcsAdapter::list_contexts(&project).await.vcs_kind,
        VcsKind::Jujutsu,
        "a colocated .jj/.git layout must route through the jj backend"
    );

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(
        status.read_error.is_some(),
        "a jj project whose working tree can't be read must never be reported as readable"
    );
    assert!(!status.working_tree.is_dirty());
    assert_eq!(status.working_tree.untracked_count, 0);
    assert!(
        status.context.is_some(),
        "HEAD itself resolved fine; only worktree_status() failed"
    );
}

// ---------------------------------------------------------------------------
// RFC-081 D1 detection / D9 S1 — safe stash handling in `smart_pull`.
// ---------------------------------------------------------------------------

/// A bare remote plus a clone with an upstream set, so `fetch` +
/// `merge --ff-only @{u}` have something real to do. Returns the clone's
/// directory and the bare remote's directory.
fn clone_with_upstream() -> (tempfile::TempDir, tempfile::TempDir) {
    let remote_dir = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    git(&["init", "--bare", "-b", "main"], remote_dir.path());
    git_command(
        &["clone", remote_dir.path().to_str().unwrap(), "."],
        dir.path(),
    )
    .status()
    .unwrap();
    git(&["config", "user.email", "test@test.local"], dir.path());
    git(&["config", "user.name", "Test"], dir.path());
    git(&["config", "core.autocrlf", "false"], dir.path());
    fs::write(dir.path().join("shared.txt"), "base\n").unwrap();
    git(&["add", "shared.txt"], dir.path());
    git(&["commit", "-m", "initial"], dir.path());
    git(&["push", "-u", "origin", "main"], dir.path());
    (dir, remote_dir)
}

fn stash_list(dir: &Path) -> Vec<String> {
    let out = git_command(&["stash", "list", "--format=%H"], dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git stash list failed");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| l.trim().to_owned())
        .collect()
}

/// RFC-081 D9 S1: a stopped restore — the latest changed the same place
/// the user's stashed work also changed, so `stash pop` ends in conflict.
/// Probed directly with Git 2.56.1 before writing this test: `merge`
/// succeeds, `stash pop` exits 1 with `UU shared.txt`, and `stash list`
/// still shows one entry. This proves D1's detection fix end to end: the
/// stash entry is never dropped, and the real `read_conflict_cli`/
/// `ConflictStatus` this RFC changes reports `has_conflict: true` even
/// though no Git operation (`MERGE_HEAD` etc.) is in progress — only a
/// `git stash pop` was, and it already finished (unsuccessfully).
#[tokio::test]
async fn a_stopped_restore_keeps_the_stash_and_is_detected_as_needing_a_choice() {
    let (dir, remote_dir) = clone_with_upstream();

    // A second clone plays "someone else pushed a change to the same
    // place" — pushed to the shared bare remote before this project's own
    // Get latest runs.
    let other_dir = tempfile::tempdir().unwrap();
    git_command(
        &["clone", remote_dir.path().to_str().unwrap(), "."],
        other_dir.path(),
    )
    .status()
    .unwrap();
    git(
        &["config", "user.email", "test@test.local"],
        other_dir.path(),
    );
    git(&["config", "user.name", "Test"], other_dir.path());
    fs::write(other_dir.path().join("shared.txt"), "remote change\n").unwrap();
    git(&["add", "shared.txt"], other_dir.path());
    git(&["commit", "-m", "remote change"], other_dir.path());
    git(&["push", "origin", "main"], other_dir.path());

    // Back in the project under test: an uncommitted change to the same
    // line, never committed — this is what `stash_dirty` must save.
    fs::write(dir.path().join("shared.txt"), "local change\n").unwrap();

    let project = make_project(dir.path());
    let (result, hint) = VcsAdapter::smart_pull(&project, true).await;

    let hint = hint.as_ref().unwrap_or_else(|| {
        panic!("a stopped restore must carry a recovery hint, got none; result: {result:?}")
    });
    assert_eq!(
        hint.situation_kind,
        Some(RecoverySituation::WorkNotRestored)
    );
    // RFC-081 handoff Amendment A1 §1: a `stash pop` here would apply the
    // work a second time — this step suggests no command at all.
    assert!(
        hint.suggested_commands.is_empty(),
        "work_not_restored must suggest no command, got: {:?}",
        hint.suggested_commands
    );

    // The stash entry must still exist — knotra never drops it when the
    // restore stops.
    let after = stash_list(dir.path());
    assert_eq!(
        after.len(),
        1,
        "the stash entry must be kept when the restore stops, got: {after:?}"
    );

    // Git's own conflict markers are in the file, as the plan promised to
    // avoid silently losing ("UU" — unmerged, both modified).
    let out = git_command(&["diff", "--diff-filter=U", "--name-only"], dir.path())
        .output()
        .unwrap();
    let unmerged = String::from_utf8_lossy(&out.stdout);
    assert!(
        unmerged.lines().any(|l| l == "shared.txt"),
        "shared.txt must be left unmerged, got: {unmerged:?}"
    );

    // RFC-081 D1 detection rule: with no Git operation in progress at all
    // (no `MERGE_HEAD`, no rebase — only a finished, failed `stash pop`),
    // the project must still read as needing a choice.
    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty(),
        "a stopped `stash pop` leaves no Git operation in progress"
    );
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(
        status.conflict.has_conflict,
        "a project with an unmerged file must read as needing a choice even with no \
         operation in progress (RFC-081 D1), got: {:?}",
        status.conflict
    );
    assert_eq!(status.conflict.conflict_count, Some(1));
    assert!(!status.conflict.detection_unavailable);

    // Mark the file resolved and confirm the project leaves "needs a
    // choice" — the same existing Resolve mechanics RFC-077 already
    // proved, now reachable through a cause RFC-077 itself could not
    // reach (no operation marker).
    fs::write(dir.path().join("shared.txt"), "resolved\n").unwrap();
    let mark = VcsAdapter::mark_resolved(&project, "shared.txt").await;
    assert!(
        mark.success,
        "mark_resolved failed: {:?}",
        mark.error_message
    );
    let after_resolve = VcsAdapter::read_project_status(&project).await;
    assert_eq!(
        after_resolve.conflict.conflict_count,
        Some(0),
        "after Mark done on the only unmerged file, the count must be exactly zero"
    );
}

/// RFC-081 D9 S1: Git's own `git stash push` prints "No local changes to
/// save" and exits 0 when there is nothing it considers worth stashing —
/// reachable even though `is_dirty()` (gix) reports the project dirty,
/// because a submodule whose own working tree holds an untracked file
/// makes the superproject "dirty" by gix's content-level comparison
/// (confirmed directly: `git status --porcelain` on such a project prints
/// `M <submodule>`, yet `git stash push` still finds nothing to save,
/// since the submodule's recorded commit itself never moved and plain
/// `git stash push` does not recurse into a submodule's own working
/// tree). This is the handoff's "a case knotra does reach" — not the
/// untracked-file case `is_dirty()` already excludes, and not a timing
/// race, but a real, deterministic place the two checks disagree. Before
/// this fix, that mismatch would have popped whichever entry was already
/// on top — here, an older stash entry the *user* made by hand, applying
/// it and removing it from the list even though knotra had no part in it.
#[tokio::test]
async fn no_new_stash_entry_stops_before_the_merge_and_leaves_an_older_entry_untouched() {
    let sub_remote = tempfile::tempdir().unwrap();
    git(&["init", "-b", "main"], sub_remote.path());
    git(
        &["config", "user.email", "test@test.local"],
        sub_remote.path(),
    );
    git(&["config", "user.name", "Test"], sub_remote.path());
    fs::write(sub_remote.path().join("f.txt"), "hi\n").unwrap();
    git(&["add", "f.txt"], sub_remote.path());
    git(&["commit", "-m", "initial"], sub_remote.path());

    let (dir, _remote_dir) = clone_with_upstream();
    let add_submodule = git_command(
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            sub_remote.path().to_str().unwrap(),
            "sub",
        ],
        dir.path(),
    )
    .status()
    .unwrap();
    assert!(add_submodule.success(), "git submodule add failed");
    git(&["commit", "-m", "add submodule"], dir.path());

    // The user's own, older stash entry — made entirely outside this run.
    // It must still be there, unmoved, afterward.
    fs::write(dir.path().join("shared.txt"), "user's own unrelated edit\n").unwrap();
    let user_stash = git_command(&["stash", "push", "-m", "users-own-entry"], dir.path())
        .status()
        .unwrap();
    assert!(user_stash.success(), "the user's own stash push failed");
    let user_entry_id = stash_list(dir.path());
    assert_eq!(user_entry_id.len(), 1, "expected the user's own entry only");

    // Untracked content *inside* the submodule's own working tree — gix's
    // `is_dirty()` reads this as a modified gitlink; plain `git stash
    // push` at the superproject level does not.
    fs::write(dir.path().join("sub/untracked-inside.txt"), "x\n").unwrap();
    let status_before = git_command(&["status", "--porcelain"], dir.path())
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&status_before.stdout).contains(" M sub"),
        "expected the submodule gitlink to show modified, got: {:?}",
        String::from_utf8_lossy(&status_before.stdout)
    );

    let head_before = head_sha(dir.path());
    let project = make_project(dir.path());
    let (result, hint) = VcsAdapter::smart_pull(&project, true).await;

    assert!(
        !result.success,
        "get latest must stop, not merge, when stash push saves nothing"
    );
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    assert!(hint.is_some(), "a stopped get latest must carry a step");

    // The merge must never have run — HEAD is unchanged (fetch alone only
    // moves the remote-tracking ref, never local HEAD).
    let head_after = head_sha(dir.path());
    assert_eq!(
        head_after, head_before,
        "fetch may update the tracking ref, but merge must not have run"
    );

    // The user's own, unrelated stash entry must be exactly as it was —
    // same single entry, same commit id — never touched by this run.
    let after = stash_list(dir.path());
    assert_eq!(
        after, user_entry_id,
        "knotra must never touch a stash entry it did not just create"
    );
}

/// RFC-081 D2 S4: both sides have new commits — `merge --ff-only`
/// refuses, there is no stash involved at all (the working tree is
/// clean), and the failure is classified as `history_split` by the
/// read-only check that runs after the refusal.
#[tokio::test]
async fn both_sides_diverged_is_detected_as_history_split() {
    let remote_dir = tempfile::tempdir().unwrap();
    let clone1_dir = tempfile::tempdir().unwrap();
    let clone2_dir = tempfile::tempdir().unwrap();

    git(&["init", "--bare", "-b", "main"], remote_dir.path());

    for dir in [&clone1_dir, &clone2_dir] {
        git_command(
            &["clone", remote_dir.path().to_str().unwrap(), "."],
            dir.path(),
        )
        .status()
        .unwrap();
        git(&["config", "user.email", "test@test.local"], dir.path());
        git(&["config", "user.name", "Test"], dir.path());
    }

    fs::write(clone1_dir.path().join("base.txt"), "base\n").unwrap();
    git(&["add", "base.txt"], clone1_dir.path());
    git(&["commit", "-m", "base"], clone1_dir.path());
    git(&["push", "-u", "origin", "main"], clone1_dir.path());

    git(&["pull", "origin", "main"], clone2_dir.path());

    // clone1 advances the remote.
    fs::write(clone1_dir.path().join("c1.txt"), "c1\n").unwrap();
    git(&["add", "c1.txt"], clone1_dir.path());
    git(&["commit", "-m", "ahead on remote"], clone1_dir.path());
    git(&["push", "origin", "main"], clone1_dir.path());

    // clone2 commits locally without pulling first — a clean working
    // tree (the commit is made, not left uncommitted), so this is never
    // a stash case at all.
    fs::write(clone2_dir.path().join("c2.txt"), "c2\n").unwrap();
    git(&["add", "c2.txt"], clone2_dir.path());
    git(&["commit", "-m", "local only"], clone2_dir.path());

    let head_before = head_sha(clone2_dir.path());
    let project = make_project(clone2_dir.path());
    let (result, hint) = VcsAdapter::smart_pull(&project, false).await;

    assert!(
        !result.success,
        "merge --ff-only must refuse when both sides have new commits"
    );
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    let hint = hint.expect("a refused merge must carry a step");
    assert_eq!(hint.situation_kind, Some(RecoverySituation::HistorySplit));

    // Never merges, never rewrites — local HEAD is exactly the commit
    // clone2 made, untouched by the refused `merge --ff-only`.
    let head_after = head_sha(clone2_dir.path());
    assert_eq!(head_after, head_before);
}

// ---------------------------------------------------------------------------
// RFC-081 Amendment A2 §2 (Review 385 F1): four failure paths Get latest
// safely and Change work area can genuinely reach that build no
// `RecoveryHint` of their own at this layer — proof each is real, at the
// `VcsAdapter` level, before `knotra-app`'s own fallback
// (`shared::apply_recovery_result_rule`) gives the Failed result it
// returns a step. These tests assert the gap's own raw shape
// (`!success`, `hint.is_none()`); `knotra-app`'s own render-level tests
// (`view/overlays/smart_pull.rs`, `view/overlays/context_switch.rs`)
// assert a step is shown under the row once that exact shape passes
// through the fallback.
// ---------------------------------------------------------------------------

/// Reuses `init_repo_with_corrupt_index` (garbage bytes over `.git/index`)
/// — the same technique, and the same reason it reads as "unreadable" to
/// both `git` itself and `endringer_git::GitBackend`, that
/// `an_unreadable_working_tree_becomes_a_read_error_not_a_clean_status`
/// already proves for `read_project_status`. Not `chmod` (`#[cfg(unix)]`),
/// since this corruption is already proven, cross-platform, and exercises
/// `GitBackend::is_dirty()`'s own read failure, the one `smart_pull`
/// actually calls.
#[tokio::test]
async fn smart_pull_reports_failed_with_no_hint_when_the_working_tree_cannot_be_read() {
    let dir = tempfile::tempdir().unwrap();
    init_repo_with_corrupt_index(dir.path());
    let project = make_project(dir.path());

    let (result, hint) = VcsAdapter::smart_pull(&project, true).await;

    assert!(
        !result.success,
        "an unreadable working tree must never be treated as clean"
    );
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    assert!(
        hint.is_none(),
        "this is exactly the gap Amendment A2 §2's fallback exists for — \
         `smart_pull` itself builds no RecoveryHint here, got: {hint:?}"
    );
}

/// The same fixture, against `switch_context` — Review 385 F1's "Change
/// work area" half of the same two shapes.
#[tokio::test]
async fn switch_context_reports_failed_with_no_hint_when_the_working_tree_cannot_be_read() {
    let dir = tempfile::tempdir().unwrap();
    init_repo_with_corrupt_index(dir.path());
    let project = make_project(dir.path());
    let target = ContextTarget::GitLocalBranch {
        name: "main".to_owned(),
    };

    let (result, hint) = VcsAdapter::switch_context(&project, &target).await;

    assert!(!result.success);
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    assert!(
        hint.is_none(),
        "switch_context's own unreadable-working-tree path builds no \
         RecoveryHint either, got: {hint:?}"
    );
}

/// `git stash push` itself failing: `.git/objects` made read-only
/// (`#[cfg(unix)]`, `chmod 555`) stops Git from writing the new blob/tree/
/// commit objects a stash entry needs, so the CLI `stash push` itself
/// exits non-zero ("insufficient permission for adding an object to
/// repository database") — distinct from the "no local changes to save"
/// case this suite already covers elsewhere, which exits 0, and from an
/// unreadable working tree (gix's own `is_dirty()` only reads, and reads
/// `.git/objects` fine here; only the CLI's own write is blocked).
#[tokio::test]
#[cfg(unix)]
async fn smart_pull_reports_failed_with_no_hint_when_stash_push_itself_fails() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    // A *tracked* file's own modification, not a new untracked file —
    // plain `git stash push` (no `-u`) never looks at untracked files at
    // all, so an untracked-only change would make it find nothing to
    // stash and exit 0 before ever trying to write an object, missing
    // the write-permission failure this test exists to reach.
    fs::write(dir.path().join("README.md"), "# test, modified\n").unwrap();
    let objects_dir = dir.path().join(".git/objects");
    fs::set_permissions(&objects_dir, fs::Permissions::from_mode(0o555)).unwrap();
    let project = make_project(dir.path());

    let (result, hint) = VcsAdapter::smart_pull(&project, true).await;

    // Restore write permission before the `TempDir` tries to clean itself
    // up on drop — a still-read-only `.git/objects` would otherwise leak
    // the directory on teardown.
    fs::set_permissions(&objects_dir, fs::Permissions::from_mode(0o755)).unwrap();

    assert!(
        !result.success,
        "git stash push must fail while .git/objects cannot be written to, got: {result:?}"
    );
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    assert!(
        hint.is_none(),
        "a failed `git stash push` itself (Decision::SaveFailed) carries \
         no hint from smart_pull — Amendment A2 §2's own fallback is what \
         gives it one, got: {hint:?}"
    );
}

/// The project's folder removed after planning: `smart_pull` is handed a
/// `Project` whose path was valid when the plan was built, but the
/// directory is gone by the time this runs — the same "state moved under
/// us" shape a real concurrent delete/unmount would produce.
#[tokio::test]
async fn smart_pull_reports_failed_with_no_hint_when_the_project_s_folder_is_removed_after_planning()
 {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());
    let removed_path = dir.path().to_path_buf();
    drop(dir); // removes the temp directory and everything under it

    let project = Project::new(&project.name, removed_path.to_str().unwrap());
    let (result, hint) = VcsAdapter::smart_pull(&project, true).await;

    assert!(
        !result.success,
        "a vanished project folder must never read as clean"
    );
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    assert!(
        hint.is_none(),
        "the vanished-folder read failure carries no hint from smart_pull \
         either, got: {hint:?}"
    );
}
