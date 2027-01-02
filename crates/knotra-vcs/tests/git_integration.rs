//! Integration tests for `knotra_vcs` — create real Git repositories in various
//! states and verify that `VcsAdapter` reads them correctly.
//!
//! Required states:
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
/// portable stand-in `GIT_CONFIG_GLOBAL` points at.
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
/// later means editing this function alone.
///
/// `VISUAL`/`EDITOR` are deliberately not set: git prefers `GIT_EDITOR` over
/// both (verified directly, not assumed — a real editor stub set via
/// `GIT_EDITOR` wrote the commit message while a *different* stub set via
/// both `VISUAL` and `EDITOR` was never invoked, git 2.55.0), so setting
/// `GIT_EDITOR` alone is sufficient.
///
/// Correction: an earlier revision of this harness also forced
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

/// `endringer` 0.33.5 reads a *missing* `.git/index`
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

/// True if a real `jj` binary is on `PATH` **and** `jj --version` actually
/// succeeds — not merely that the process started (RFC-090 D1/§1: the
/// previous `.status().is_ok()` was true even when `jj` started and then
/// returned a non-zero exit, which is not "available" by any definition a
/// caller of this function cares about).
fn jj_available() -> bool {
    Command::new("jj")
        .arg("--version")
        .status()
        .is_ok_and(|s| s.success())
}

/// RFC-090 §1/D2: the one place every Jujutsu test's "can it run?" decision
/// is made. `jj` is optional for a git-only contributor, so `ok == false`
/// is a silent skip there — but CI's own Linux Test job sets
/// `KNOTRA_REQUIRE_JJ`, and with it set the same `ok == false` is a hard
/// failure instead: a missing or broken `jj` must never again be silently
/// counted as "ok" (the defect this RFC exists to close). Shared by
/// [`require_jj_or_skip`] and `jj_repo_uses_jujutsu_vcs_kind`'s own second
/// check (a `jj git init` that fails is independent of `jj` being on `PATH`
/// at all, but must fail the same way under the same variable).
fn require_or_skip(ok: bool, reason: &str) -> bool {
    if ok {
        return true;
    }
    // CI sets this through `matrix.os == 'ubuntu-latest' && '1' || ''` (a
    // job's own `env:` cannot see `runner`) — on every other platform that
    // still *sets* the variable, to an empty string, not absent. `is_some()`
    // alone was confirmed failing every Jujutsu test on Windows and macOS
    // for exactly this reason on this handoff's own first CI run.
    if std::env::var_os("KNOTRA_REQUIRE_JJ").is_some_and(|v| !v.is_empty()) {
        panic!("{reason} — KNOTRA_REQUIRE_JJ is set, so this is a failure, not a skip");
    }
    eprintln!("{reason} — skipping jj integration test");
    false
}

/// [`require_or_skip`] for the common case: is a real `jj` binary usable at
/// all. Every test in this suite that needs `jj` calls this first.
///
/// RFC-090 Amendment A1 §3: on a developer's own computer, running this
/// suite locally never sets `JJ_CONFIG` at the job level the way CI's own
/// Linux job does (`ui.color = "always"`, proving `knotra_vcs::vcs::jj`'s
/// own `run_jj` carries `--color never` regardless) — the adapter under
/// test there sees that developer's own, real jj settings, colour included.
/// This is expected, not a gap: `KNOTRA_REQUIRE_JJ` is likewise never set
/// locally, so a missing `jj` still only skips, the same as it always has.
fn require_jj_or_skip() -> bool {
    require_or_skip(jj_available(), "jj not found")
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

/// `rev`'s own change id — stable across a later rewrite of the same
/// revision, unlike a commit id (a content hash: `jj commit`'s own
/// auto-snapshot gives the same revision a *new* commit id every time its
/// content changes, confirmed against a real `jj` on this handoff's own
/// branch when this read `commit_id.short()` instead — the captured id
/// still resolved, but to the *abandoned* predecessor commit holding only
/// the content as of the moment it was read, not to the revision's later,
/// current content).
fn change_id_of(dir: &Path, rev: &str) -> String {
    let out = jj_command(
        &["log", "-r", rev, "--no-graph", "-T", "change_id.short()"],
        dir,
    )
    .output()
    .expect("jj log failed to spawn");
    assert!(out.status.success(), "jj log -r {rev} failed");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Two children of the same commit, each changing `f.txt` differently,
/// merged into one commit — jj creates the conflict on the merge
/// automatically, the same way a real user's rebase/merge would.
///
/// Every id is read via `"@-"`, right after `jj_commit` describes it —
/// never via `"@"`, the fresh, still-empty, undescribed commit `jj_commit`
/// leaves behind as the new working copy. `jj new <elsewhere>` abandons
/// exactly that kind of commit when leaving it (confirmed against a real
/// `jj` on this handoff's own branch: a `base_id`/`a_id` read via `"@"` and
/// then navigated away from this way "doesn't exist" by the time this
/// function's own final `jj new` names it).
fn jj_repo_with_a_real_conflict(dir: &Path) {
    init_jj_repo(dir);
    jj_commit(dir, "f.txt", "base\n", "base");
    let base_id = change_id_of(dir, "@-");
    jj(&["new", &base_id], dir);
    jj_commit(dir, "f.txt", "side-a\n", "side-a");
    let a_id = change_id_of(dir, "@-");
    jj(&["new", &base_id], dir);
    jj_commit(dir, "f.txt", "side-b\n", "side-b");
    let b_id = change_id_of(dir, "@-");
    jj(&["new", &a_id, &b_id], dir);
}

fn head_sha(dir: &Path) -> String {
    let out = git_command(&["rev-parse", "HEAD"], dir).output().unwrap();
    assert!(out.status.success(), "git rev-parse HEAD failed");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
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

/// RFC-090 §2/D3: runs one shown command-line string (e.g. a
/// `RecoveryHint.suggested_commands` entry) through a real shell, from
/// `cwd` — which must not be the project's own folder — proving the
/// string is pasteable as shown, not only that in-memory code built the
/// right `Vec<String>`. Uses whichever shell the string was actually built
/// for — `powershell`/`-Command` on Windows, `sh -c` elsewhere — the same
/// choice `adapter/tests.rs`'s own `release_point_undo_command_deletes_
/// the_tag_from_any_cwd` makes, since a string quoted for `Shell::
/// PowerShell` is not generally valid POSIX shell syntax (confirmed: the
/// first version of this helper always used `sh`, and failed on Windows
/// CI for a folder name containing a `'`, which PowerShell's own quoting
/// doubles rather than backslash-escaping).
fn process_from_elsewhere(command: &str, cwd: &Path) -> std::process::Output {
    process_from_elsewhere_with_env(command, cwd, &[])
}

/// [`process_from_elsewhere`], with extra environment variables set on the
/// child process itself — never folded into `command`'s own text
/// (RFC-090 Amendment A2 §2/§3: a test's own settings, such as a
/// `JJ_CONFIG` pointing at `:ours`, must not change the shown command a
/// user would actually paste).
fn process_from_elsewhere_with_env(
    command: &str,
    cwd: &Path,
    envs: &[(&str, &str)],
) -> std::process::Output {
    let (program, args): (&str, Vec<&str>) = if cfg!(windows) {
        (
            "powershell",
            vec!["-NoProfile", "-NonInteractive", "-Command", command],
        )
    } else {
        ("sh", vec!["-c", command])
    };
    Command::new(program)
        .args(&args)
        .current_dir(cwd)
        .envs(envs.iter().copied())
        .output()
        .unwrap_or_else(|e| panic!("{program} {args:?} (from {cwd:?}) failed to spawn: {e}"))
}

#[path = "git_integration/conflict_read_comes_to_rest.rs"]
mod conflict_read_comes_to_rest;
#[path = "git_integration/contexts_and_changelog.rs"]
mod contexts_and_changelog;
#[path = "git_integration/freeze_and_release_points.rs"]
mod freeze_and_release_points;
#[path = "git_integration/git_conflicted_files_special_names.rs"]
mod git_conflicted_files_special_names;
#[path = "git_integration/jj_contexts_fetch_and_conflicts.rs"]
mod jj_contexts_fetch_and_conflicts;
#[path = "git_integration/jj_history_and_freeze.rs"]
mod jj_history_and_freeze;
#[path = "git_integration/operations_in_progress.rs"]
mod operations_in_progress;
#[path = "git_integration/release_point_removal_command_real_execution.rs"]
mod release_point_removal_command_real_execution;
#[path = "git_integration/repo_status_states.rs"]
mod repo_status_states;
#[path = "git_integration/status_reads_and_stash.rs"]
mod status_reads_and_stash;
