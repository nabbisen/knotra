# RFC-090 — implementation handoff

Implements [RFC-090](../../accepted/090-jujutsu-is-tested-with-a-real-jujutsu.md), D1 to D5, and with D4
the last open part of RFC-089 (D7). Issued 2026-12-30. **Immutable.** For 0.39.0.

**Order:** after RFC-089's handoff Amendments A1 and A2.

**Three commits, one report:** `jj` in CI and the tests (§1, §2), the two defects (§3), the command with
Copy (§4). `main` stays green: push §1 and §2 to `main` together with the §3 fixes they need.

## 0. How to run it without `jj` on this computer

Do not install or run `jj` on the owner's computer. Push a branch `rfc-090` and run the CI workflow on it
(`workflow_dispatch`, `--ref rfc-090`). Work there until it is green, then bring the commits to `main`.
Delete that branch when they are on `main`. It is public: the same care for names and paths applies.

## 1. D1 and D2: CI has `jj`, and its absence fails

- In the Test job, Linux only, before the tests, in the manner of the `mdbook` steps (cache, `curl`,
  `sha256sum -c`, `~/.local/bin`, `GITHUB_PATH`):
  - version `0.48.0`, file `jj-v0.48.0-x86_64-unknown-linux-musl.tar.gz`, from
    `https://github.com/jj-vcs/jj/releases/download/v0.48.0/`;
  - SHA-256 `8b9f6a597d9c06a6e12cc4462438ce0b19c8bf493344423f8d66a099601ffd2e`.
- **Check the hash also when the file comes from the cache,** or keep the checked archive in the cache and
  unpack it each time.
- A step prints `jj --version`. The job sets `KNOTRA_REQUIRE_JJ=1`, for Linux only.
- One helper decides for every Jujutsu test: run; skip and say so; or, with the variable, fail with a
  reason. `jj_repo_uses_jujutsu_vcs_kind` has its own check and a second silent skip when `jj git init`
  fails. Both go. An init that fails is a failure.
- `jj_available()` is true when `jj` starts, even if it returns an error. It must need success.

## 2. D3: what has no test, even where `jj` exists

| knotra does | Function in `jj.rs` | Test today |
|---|---|---|
| History | `log_since`, `recent_commits` | yes |
| Bookmark names, name rules | `local_bookmark_names`, `bookmark_create` | yes |
| Status: clean, changed, with a conflict | `read_status`, `detect_jj_conflict` | kind only |
| Work areas offered | `list_contexts` | no |
| Change the work area: bookmark, change, a target that does not exist | `switch_context` | no |
| Get latest: from a local remote, and a fetch that fails | `fetch`, `smart_pull` | no |
| Ready check, and a release point undone when a second project fails | `validate_for_freeze`, `bookmark_delete` | no |
| The files that need a choice | `list_conflicted_files` | no |
| Each command shown for copying, run from another folder | `jj_command_line` callers | no |

Test through `VcsAdapter`, as the application calls it. Compare with what `jj` itself says afterwards, not
only with knotra's own result.

The commands knotra runs take no test configuration of their own, so the developer's `jj` settings could
reach them. Isolate the test process without changing production code for it. If that cannot be done, stop
and report.

## 3. Two defects expected from reading the code

Show each failing against the real `jj` first. If one does not fail, say so: my reading was wrong.

1. **A failed conflict check says "no conflict".** `detect_jj_conflict` looks only at whether `jj` started.
   If `jj` starts and fails, its empty output is read as "no conflict", and a release point can be called
   ready. Only a successful run that prints `true` or `false` is an answer. Anything else is
   `detection_unavailable`, which already has its words on screen (RFC-065 Amendment A1.1).
2. **A file's path includes `jj`'s remark.** `list_conflicted_files` takes each whole line of
   `jj resolve --list`. `jj` prints the path **and then a description**, such as "2-sided conflict". So
   Resolve would show a wrong name, and the editor would open a file that does not exist. The exit code is
   not read either; `jj` returns an error also when there is simply no conflict, so the two cannot be told
   apart there.
   - Ask for the paths alone. `jj` 0.48 has `conflicted_files()` in its commit template language: one path
     on each line, relative to the project's folder.
   - A run that fails gives `read_error`, not an empty list.
   - Older versions of `jj` may not have it. Then the run fails, and the user reads that the files could
     not be read. That is honest. Find the first version that has it, and put it in the report.

Neither needs a new text. If one does, stop and report. Each gets a `CHANGELOG.md` entry that says what a
user saw.

For anything else the tests find, follow the RFC's D5.

## 4. D4: the command that resolves a file

- Built in `knotra-vcs` through `jj_command_line`:
  `jj -R <folder> resolve 'root-file:"<path>"'`, with the path relative to the project's folder.
  - A bare path is not enough: `jj` reads it as a glob pattern, from the current folder.
  - Inside `"…"`, `jj` has its own escapes. A path with `"` or `\` needs them. Prefer the fallback below
    to a clever escape.
- **Fallback:** `jj -R <folder> resolve`. `jj` then opens each file that needs a choice.
- **Windows:** PowerShell 5.1 removes the inner `"` when it starts a program. Without them, a simple name
  still works. For a name with anything but letters, digits and `-_./`, use the fallback on Windows.
- **Prove** each form by running it, through a shell, from another folder, with a tool that needs no
  window (`--tool :ours` added by the test). Names: ordinary, with a space, with parentheses, with
  `[x]`, with `'`, and in a subfolder. Then only that file is resolved.
- On screen: "Finish with:", then `command_copy_row`, with an id for each file. If every row would show the
  same fallback, still show it in each row: each row says what to do with its own file.
- `docs/src/guide/resolve_conflicts.md`, "Jujutsu's difference": the command as shown, and Copy.
- Draw `resolve-browsing-jujutsu` in both settings, and add a file with a space in its name. At 150 % in
  Japanese the command wraps, and Copy stays whole.

## 5. Checks and report

- Local: format, clippy and tests of the changed crates. On this computer the Jujutsu tests skip.
- Name the CI runs: the first one that fails for the right reason, and the last one on `main`. Quote
  `jj`'s version from the log, and the count of Jujutsu tests that ran. **None may skip.**
- Show once that a missing `jj` and a wrong hash fail the job, on the branch.
- The table of §2, with the test for each row.
- Everything the tests found, also what you did not fix.
- The checkout is shared: no `git stash` in any worktree, no `git reset`, no file moves. Commit only your
  own paths. Messages cite "RFC-090". No AI attribution.
