//! RFC-090 §2/D3: real `jj`, exercised through `VcsAdapter`, for every row
//! of the handoff's own table that had no test before this file — work
//! areas offered, changing the work area, Get latest, the release point's
//! ready check and its undo, the files that need a choice, and each
//! command shown for copying. Every test skips (or, with
//! `KNOTRA_REQUIRE_JJ` set, fails) via [`require_jj_or_skip`], the same as
//! every other Jujutsu test in this suite.

use super::*;

/// `rev`'s own change id — stable across a later rewrite of the same
/// revision, unlike a commit id (a content hash: `jj commit`'s own
/// auto-snapshot gives the same revision a *new* commit id every time its
/// content changes, confirmed against a real `jj` on this handoff's own
/// branch when this read `commit_id.short()` instead — the captured id
/// still resolved, but to the *abandoned* predecessor commit holding only
/// the content as of the moment it was read, not to the revision's later,
/// current content).
fn change_id_of(dir: &std::path::Path, rev: &str) -> String {
    let out = jj_command(
        &["log", "-r", rev, "--no-graph", "-T", "change_id.short()"],
        dir,
    )
    .output()
    .expect("jj log failed to spawn");
    assert!(out.status.success(), "jj log -r {rev} failed");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// `@`'s own change id, used to build a [`ContextTarget::JjChange`] target
/// and to confirm `switch_context` actually landed somewhere specific.
fn current_change_id(dir: &std::path::Path) -> String {
    change_id_of(dir, "@")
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
fn jj_repo_with_a_real_conflict(dir: &std::path::Path) {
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

#[path = "jj_contexts_fetch_and_conflicts/commands_for_copying.rs"]
mod commands_for_copying;
#[path = "jj_contexts_fetch_and_conflicts/conflicted_files.rs"]
mod conflicted_files;
#[path = "jj_contexts_fetch_and_conflicts/get_latest.rs"]
mod get_latest;
#[path = "jj_contexts_fetch_and_conflicts/release_point_ready_check.rs"]
mod release_point_ready_check;
#[path = "jj_contexts_fetch_and_conflicts/resolve_command_real_execution.rs"]
mod resolve_command_real_execution;
#[path = "jj_contexts_fetch_and_conflicts/status.rs"]
mod status;
#[path = "jj_contexts_fetch_and_conflicts/work_areas_and_switching.rs"]
mod work_areas_and_switching;
