# RFC-089 — implementation handoff, Amendment A3: Resolve says what is true now

Implements [RFC-089](../../accepted/089-every-screen-says-what-is-true-now.md) Amendment A2, D10 to D13.
Amends [`implementation-handoff.md`](implementation-handoff.md). Issued 2026-12-31. **Immutable.** For
0.39.0.

**Order:** after RFC-090's handoff
[Amendment A1](../090-jujutsu-is-tested-with-a-real-jujutsu/amendment-a1-tests-that-can-fail.md): its tests
and its CI set-up are used here.

**Two commits, one report:** what the adapter reads (§1), and what Resolve shows (§2 to §5). Show each
defect failing in a test before its fix.

## 1. The adapter: real names, real failures (D11, D12)

In `vcs/git.rs`:

- `list_conflicted_files` runs `git diff --name-status --diff-filter=U` and reads lines. Git quotes a name
  with non-ASCII letters, a quote or a control character: `"\350\263\207…"`. Add `-z` and read the fields
  between the NUL characters: status, name, status, name. Do not trim a name.
- A run that does not succeed gives `read_error` with what Git said, as `jj.rs` does since RFC-090.
- `mark_resolved` runs `git add <path>`. Use `git --literal-pathspecs add -- <path>`: exactly that file.
- A name that is not valid UTF-8 cannot be held in knotra's text. It may show replacement characters, and
  Mark done then fails and says so. It must never act on another file.
- The number beside the project (`conflict_count`) counts lines. It stays right; leave it.

Tests with a real Git, for each name: `資料/設計.md`, `a b.txt`, `a"b.txt`, `a[x].txt` beside an `ax.txt`
that also needs a choice, `*.txt`, `-n.txt`, `:x.txt`. Each is listed as it is. After Mark done, that file
is resolved and every other one is not. Names that Windows does not allow are left out there, and the test
says which. Also: a damaged index gives `read_error`.

## 2. The list is read when it is shown (D10)

- `ProjectSelected` never answers from `conflict_ops.cached`. It always reads, and shows "Reading files…"
  until the answer is there.
- When a project's status has been read (`WorkspaceStatusRefreshed`) and Resolve is `Browsing` that project,
  read its files and operations again. The old list stays on screen meanwhile. All other phases are left
  alone.
- **An answer may arrive late.** Give each read a number, as the changelog draft has. An answer counts only
  if it is the latest read, for the project on screen, and the phase is `Loading` or `Browsing`. Today
  `conflict_files_loaded` accepts any answer in any phase. An action that starts makes earlier reads old.
- **It must come to rest.** knotra watches the project's files, and `git diff` or `jj log` may write inside
  `.git` or `.jj`. Prove with a real project of each kind that, with nothing changed, a read is not followed
  by another. If it is, stop and report.
- Focus stays where RFC-075 says when a file leaves the list.
- Correct the comment on `cached` ("invalidated on re-check"): it never was.

## 3. A failed read says so (D11)

- Whenever the shown detail has a `read_error`, Resolve shows the sentence of D13, then the tool's own
  message through `reason_line`. For Jujutsu, D13's extra line comes last.
- Then there is no "No files need your choice now.", no "Ready to finish" and no instruction. In the code
  this is asked **first**, before the empty list and before `ready_to_finish`.
- For Git, Stop stays, with its own rule.
- Use the notice that other failures in this window use.

## 4. Jujutsu's words (D13)

- Copy the four texts, in both languages, exactly from the RFC's table. Git's texts do not change.
- The instruction depends on the project's kind. "Finish with:" is replaced; give its key a name that says
  what it is now, and leave no unused key.
- `docs/src/guide/resolve_conflicts.md`, "Jujutsu's difference": saving the edited file is enough; the
  command is another way; Resolve needs Jujutsu 0.36 or later. Add to the page that Resolve reads the files
  again when it opens.
- A test with a real `jj`, in CI: edit and save a file with a conflict; it leaves the list without the
  command.

## 5. Pictures

- New in the catalogue: a failed read for Git, and for Jujutsu; a Git list with a Japanese file name.
  `ConflictPhase`'s coverage names them.
- Drawn again: `resolve-browsing-jujutsu`.
- Each new text also fits at 150 % in the smallest window: the existing guards cover it, or are extended.
- Read every picture that differs, in both settings, and list each one.

## 6. Changelog

```
### Fixed — Resolve says what is true now

A file with a Japanese name, or a name with a quote, can now be resolved in a Git project. Before, Resolve
showed it as numbers, and "Mark done" failed.

Resolve reads the files each time you open it, and again when the project changes. Before, it could show
the files of an earlier step of a rebase.

If the files cannot be read, Resolve says so and why. Before, it said that no file needed your choice.

For Jujutsu, Resolve no longer names a button that is not there. It needs Jujutsu 0.36 or later.
```

## 7. Report

- For each of D10 to D13: the test that failed first, and the picture.
- The result of "it must come to rest", for Git and for Jujutsu.
- The CI run on `main`. Everything found, also what you did not fix.
- The checkout is shared: no `git stash`, no `git reset`, no file moves. Commit only your own paths. No
  `jj` on the owner's computer. Messages cite "RFC-089". No AI attribution.
