# RFC-080 handoff Amendment A1: quote what a shell reads as syntax

**Where this file lives, decided in writing:** it amends RFC-080's handoff, so it lives in RFC-080's
own handoff folder.

**Start now.** Baseline: `origin/main` (`1ee8aa3` or later). **One commit**, one review request. No
version change, no CHANGELOG entry, no catalog change.

**The checkout rules hold:** no `git stash`, `git reset`, `commit --amend` or file moves in the
shared checkout, **not even briefly**. To test against another commit, use a scratch worktree
with its own `CARGO_TARGET_DIR`.

**This amendment is immutable.**

## 1. Why

RFC-080's handoff left `@ % = ,` in the set of characters that need no quotes. Each is syntax in a
shell knotra's users paste into, at the start of an argument or on its own. Git accepts every name
below (`git check-ref-format`), and knotra's release-point name check accepts them too:

| Argument | Shell | What happens today |
|---|---|---|
| `=ls` | zsh, macOS's default shell | becomes `/usr/bin/ls` (probed: `zsh -c 'printf "[%s]\n" =ls'` prints `[/usr/bin/ls]`); `=nosuch` stops the command with "not found" |
| `@x` | PowerShell | splatting: `$x` is passed in its place, usually nothing |
| `,x` | PowerShell | the array operator |
| `--%` | PowerShell | the stop-parsing token: PowerShell drops it and stops reading the line as PowerShell |

None of these runs code, but the pasted command does something other than what knotra showed.

**One more, not yet measured:** in argument mode PowerShell reads a token that looks like a number
as a number (`0x10`, `1kb`, `1e3`, `+5`). Release-point names such as `1.0.0` start with a digit.
Whether PowerShell 5.1 passes such a token to a native program unchanged is not known; quoting it
removes the question.

## 2. The fix

- **`Posix`:** an argument stays unquoted only when it holds ASCII letters, digits and `-_./:+`
  alone.
- **`PowerShell`:** an argument stays unquoted only when it starts with an ASCII letter, or with
  `-` or `--` followed by a letter, and the rest holds ASCII letters, digits and `-_./:+\` alone.
  So `C:\Users\me\svc`, `v1.0.0`, `-C` and `--prune` stay as they are; `1.0.0` becomes `'1.0.0'`.
- Everything else is quoted, as today. Quoting more is always safe.
- **`command_line`** becomes private to its module; only `git_command_line` and `jj_command_line`
  are `pub(crate)`.
- **`cases()` gains:** `=ls`, `@x`, `,x`, `a,b`, `--%`, `x%y` and `main@origin`, each expected
  quoted in both shells; and `1.0.0`, `0x10`, `1kb`, `+5`, expected quoted for `PowerShell` and
  unquoted for `Posix` (the expectation becomes per shell). The existing plain case
  `plain-arg_1.2/3:4@5%6+7=8,9` is now expected quoted; add `plain-arg_1.2/3:4+5` and `v1.0.0` as
  cases that stay unquoted in both.
- **The POSIX round trip** also runs through `zsh` and `fish` when each is installed (skip each,
  with a printed line, when it is not). macOS CI has zsh, so the `=ls` case is enforced there.
  **Show the zsh run failing on `1ee8aa3`** for `=ls`, then passing.
- **The PowerShell round trip** runs the new cases. **Report the Windows CI line,** and show it
  failing on `1ee8aa3` for at least `@x` (a CI run of a test-only commit on a scratch branch is
  fine; delete the branch afterwards). In that same run, report what `1ee8aa3`'s rule did with
  `1.0.0` and `0x10`: passed through unchanged, or changed.

## 3. Evidence

Retake `.git-exclude/evidence/rfc-080/en-1280x720-100-tiny-skia.png`: its command is the fixture
`git tag -d v1.0.0`, which knotra no longer builds. Use a command built by `git_command_line`, with
the same fictional folder as the Japanese image. The strict chunk check, pasted.

## 4. Gates and report

The gates of the handoff's §4, run as written. The total is 826 at `1ee8aa3` (639 + 72 + 115).
Number the report one above the highest number in `.git-exclude/review-request/` (so 378, if
nothing else arrives first). Report:

- the failing-then-passing runs above;
- gates, pasted, with each crate's counts and their sum;
- **CI's result once the run has finished, with its id;**
- knotra's status, reflog (pasted) and `git worktree list`.
