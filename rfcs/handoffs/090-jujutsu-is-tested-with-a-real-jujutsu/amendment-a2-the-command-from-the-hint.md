# RFC-090 — implementation handoff, Amendment A2: the command from the hint

Amends [`amendment-a1-tests-that-can-fail.md`](amendment-a1-tests-that-can-fail.md). Issued 2026-12-31.
**Immutable.**

**Start now,** from `origin/main`. One commit, tests only: no production code, no text, no changelog. Prove it
on a branch, as before; no `jj` on the owner's computer.

RFC-089's handoff [Amendment A3](../089-every-screen-says-what-is-true-now/amendment-a3-resolve-says-what-is-true-now.md)
follows directly. One report for both is enough.

1. **From another folder.** Both tests in `resolve_command_real_execution.rs` run the command in the
   project's own folder. Run it in a different, empty folder, as before the move.
2. **After Get latest finds a conflict.** `jj_choice_needed_commands…` types `jj status` and `jj resolve`
   itself. Take both from the hint that `smart_pull` returns, as `get_latest.rs` already makes one, and run
   them unchanged. The settings the test needs (`:ours`, a name) go in through `JJ_CONFIG`, not into the
   command.
3. **A release point that could not be removed.** The test types the command itself. Take it from the
   `ReleasePointNotRemoved` hint of `execute_freeze_with_message`. Projects are done one after the other, so
   there is a point between creating and undoing: the second project is a Git repository whose
   `reference-transaction` hook makes the first project's `.jj` read-only and then refuses. Give the
   permissions back, run the hint's command from another folder, and the bookmark is gone.
   If the hook cannot do this, stop and report.
4. **The change of work area.** Remove `jj_switch_context_to_a_change_id_moves_the_working_copy`: its file
   has the same content before and after. In the test that stays, the target is a change **older** than the
   last one. Check `jj`'s own `@`, and that the file has the older content.
5. **An old comment.** `jj_unreadable_conflict_state_blocks_freeze…` still says that the failed check cannot
   be tested and was verified by reading. It has its own test now. Keep only what this test proves.

For 1 to 4, see each fail once on the branch: a wrong command in the hint for 2 and 3, a bare path instead
of `root-file:` for 1, and a change of work area that does nothing for 4.
