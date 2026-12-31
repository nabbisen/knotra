# RFC-090 — implementation handoff, Amendment A3: the command to remove a release point

Implements [RFC-090](../../accepted/090-jujutsu-is-tested-with-a-real-jujutsu.md). Replaces item 3 of
[Amendment A2](amendment-a2-the-command-from-the-hint.md). Issued 2027-01-01. **Immutable.** For 0.39.0.

Item 3 asked for a Git hook that makes a real removal fail. knotra creates and removes Git tags without the
`git` program, so no hook runs. The report was right to stop.

What is still missing: `jj_release_point_not_removed_suggested_command_actually_removes_it` types the command
itself. If knotra showed a wrong command, the test would still pass.

## Change

One commit. What the user sees does not change.

- Move the choice of the command out of `execute_freeze_with_message` (`adapter.rs`) into one function: given
  the project's kind, its folder and the name, it returns the command. The rollback calls it, and nothing else
  builds this command.
- Make it available to the tests in the way `jj_resolve_file_command` is.
- The Jujutsu test takes the command from that function and runs it from another folder. The bookmark is gone
  afterwards; a second bookmark is still there.
- The same test for Git, with a real tag and a second tag. It needs no `jj`.
- Both folders have a space and a `'` in their name.

Show that the Jujutsu test fails when the function returns the Git command, and that the Git test fails when it
returns the Jujutsu command. The second needs no CI run.

## Report

One report together with RFC-089's handoff
[Amendment A4](../089-every-screen-says-what-is-true-now/amendment-a4-the-watcher-does-not-see-its-own-reads.md).
Name the CI run on `main`. The rules there about the shared checkout and `jj` apply here too. Messages cite
"RFC-090".
