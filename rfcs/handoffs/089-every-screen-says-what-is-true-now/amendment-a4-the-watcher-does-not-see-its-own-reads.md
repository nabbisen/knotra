# RFC-089 — implementation handoff, Amendment A4: the watcher does not see its own reads

Implements [RFC-089](../../accepted/089-every-screen-says-what-is-true-now.md) Amendment A2, D10: "If nothing
changed, nothing is read again and again." Amends
[Amendment A3](amendment-a3-resolve-says-what-is-true-now.md). Issued 2027-01-01. **Immutable.** For 0.39.0.

**Two commits:** the watcher (§1), and the corrections in Resolve (§2). RFC-090's handoff
[Amendment A3](../090-jujutsu-is-tested-with-a-real-jujutsu/amendment-a3-the-command-to-remove-a-release-point.md)
can go before or after. One report for both.

## 1. The watcher

**Cause.** `watcher.rs` watches the modification time of the folder `.jj/working_copy`. Every jj command that
looks at the files creates `working_copy.lock` in that folder and removes it. So each of knotra's own reads,
the status read included, looks like a change. The other watched path, `.jj/op_heads`, does not exist: jj keeps
it in `.jj/repo/op_heads/heads`. With "Refresh when files change" on, a Jujutsu project is read again at every
tick, without end.

**Change.** For a Jujutsu project, watch the **set of file names** in `<repo>/op_heads/heads`:

- `<repo>` is `.jj/repo`. In a further work area `.jj/repo` is a **file** that holds the path; read it, and join
  it to `.jj` (jj writes it relative or absolute).
- Count only names made of hexadecimal digits. jj also puts a file named `lock` there.
- Compare names, not times. Do not watch `.jj/working_copy` at all.
- If the folder cannot be read, that is a value like any other: no event while it stays so, and no panic.
- Git's paths do not change.
- Correct the table at the top of the module.

**Tests without `jj`** (`watcher/tests.rs`), with folders made by hand:

- a `working_copy.lock` that appears and goes, and a changed time of `.jj/working_copy`: no event;
- a `lock` that appears and goes in `heads`: no event;
- one head replaced by another: one event, then none;
- `.jj/repo` as a file, once with a relative and once with an absolute path: an event for a new head;
- no `heads` folder: no event.

The first of these must fail before the change.

**Tests with real projects** (`conflict_read_comes_to_rest.rs`). One *round* is what knotra really does:
`read_project_status`, `list_conflicted_files`, `operations_in_progress_detailed`.

1. Make the conflict. Run one round, so that everything that has to be written is written.
2. Take the base line. Run a second round. **No event.**
3. Change something for real: for Git `git add` a file, for Jujutsu save a file. Run a round. **An event.**
4. Run another round. **No event.**

Do this for Git, for Jujutsu, and for a further Jujutsu work area. Remove the `#[ignore]` and its comment; no
test is left ignored. Show in a CI run that step 2 fails for Jujutsu with the old watcher, on a branch that is
not merged.

If step 2 still fails for Jujutsu after the change, list the names in `heads` before and after, stop, and report
them.

## 2. Resolve

- **Back from the question.** `StopCancelled` shows the list again, and the answer to a read may have been
  rejected while the question was shown. Read again there (`dispatch_conflict_read`), with the old list staying
  until the answer comes. Test: a read answered during the question, then "Keep resolving", gives one new read.
- **A failure without a message.** If Git or jj fails and its error output is empty, `read_error` names the
  program and its exit code, as `jj.rs` does for the log (`jj log exited with code …`). Never an empty text.
  Test the text with a small function of its own.
- **`jj.rs`, `list_conflicted_files`:** do not trim a name. Only the end of the line goes.
- **The comment** in `resolve_browsing_jujutsu` (screen catalogue) still says "Finish with:".
- **`docs/src/guide/resolve_conflicts.md`.** Replace the paragraph "Resolve reads the conflicted files again…"
  with:

  > Resolve reads the files again each time it opens, and each time knotra refreshes the project while it is
  > open. After you save a file, the list changes at the next refresh. To see it at once, close Resolve and open
  > it again.

  Under "Jujutsu's difference", the instruction stands above the files, not in each file's row. Replace from
  "Each conflicted file's row shows" to "not the last step." with:

  > Above the files, Resolve says **Open each file, choose the final version, and save it.** Saving the file is
  > enough; jj clears the conflict on its own once every file is resolved. Each file's row also shows
  > **Or run this in a terminal:** and a command, with Copy beside it. That command is another way to do the
  > same thing, not the last step.

No text on screen changes, so no new pictures.

## 3. Changelog

Under the entry "Fixed — Resolve says what is true now", add a new entry:

```
### Fixed — a Jujutsu project is no longer read without end

With "Refresh when files change" on, knotra took its own reading of a Jujutsu project for a change, and read
it again every few seconds. Now it reads again only after something happened in the project.
```

## 4. Report

- The CI run that shows the old watcher failing, and the CI run on `main`, with the number of tests and none
  ignored in `knotra-vcs`.
- Everything found, also what you did not fix.
- The checkout is shared: no `git stash`, no `git reset`, no file moves. Commit only your own paths. No `jj` on
  the owner's computer. Messages cite "RFC-089". No AI attribution.
