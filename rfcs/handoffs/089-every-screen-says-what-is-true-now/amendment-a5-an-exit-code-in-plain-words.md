# RFC-089 — implementation handoff, Amendment A5: an exit code in plain words

Implements [RFC-089](../../accepted/089-every-screen-says-what-is-true-now.md) Amendment A2, D11: a failed read
says so. Corrects [Amendment A4](amendment-a4-the-watcher-does-not-see-its-own-reads.md) §2. Issued 2027-01-02.
**Immutable.** For 0.39.0. One commit.

## 1. The text

If Git or jj fails and writes nothing, Resolve now shows `jj log exited with code Some(1)`. `Some(…)` is how
Rust prints a value; it means nothing to a user. A4 named the wrong model for this text.

`command_failure_text` (`crates/knotra-vcs/src/vcs.rs`) gives:

| Exit code | Text |
|---|---|
| known, for example 1 | `jj log failed with exit code 1` |
| none: the system ended the program | `jj log was stopped before it finished` |

- `jj.rs` builds the old text by hand in two more places (the two `jj log` reads for commits). Both call
  `command_failure_text` instead.
- Afterwards, no text that can reach a screen or a log prints an exit code with `{:?}`. Search for it in
  `crates/*/src` and say in the report what you found.
- The tests state both texts exactly.

## 2. Left over

- Delete the test `jj_release_point_not_removed_suggested_command_actually_removes_it`
  (`commands_for_copying.rs`). It types the command itself, so it cannot find a wrong one.
  `release_point_removal_command_real_execution.rs` does its work now. Delete what only that test used.
- Two comments name the label "Finish with:" as if it were still shown: `jj.rs`, above
  `jj_resolve_file_command`, and `view/ids.rs`. The label is "Or run this in a terminal:". Comments that say
  what the label **was** stay.

No picture and no changelog entry: the text with `Some(…)` was never released in Resolve.

## 3. Report

- The CI run on `main`, with the number of tests. `git_integration` has one test fewer.
- The checkout is shared: no `git stash`, no `git reset`, no file moves. Commit only your own paths. No `jj` on
  the owner's computer. Messages cite "RFC-089". No AI attribution.
