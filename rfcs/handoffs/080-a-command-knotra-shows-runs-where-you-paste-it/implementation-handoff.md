# RFC-080 handoff: a command knotra shows runs where you paste it

**Where this file lives, decided in writing:** it implements an accepted RFC, so it lives under
`rfcs/handoffs/`, in RFC-080's own folder.

Read RFC-080 first (`rfcs/accepted/080-a-command-knotra-shows-runs-where-you-paste-it.md`), all of
it.

**Start now.** Baseline: `origin/main` (the commit that accepts RFC-080, or later). **Three
commits** (§1–§3), one review request. No version change. No CHANGELOG entry: I word it at release
preparation. **No new catalog texts.**

**The checkout rules hold:** no `git stash`, `git reset`, `commit --amend` or file moves in the
shared checkout; a pushed commit is never rewritten. Anything run against another commit runs in a
scratch worktree with its own `CARGO_TARGET_DIR`.

**This handoff is immutable.**

## 1. Commit 1: one way to build a command line (D2)

- **A new private module in `knotra-vcs`** (for example `vcs/command_line.rs`), not public:
  - `enum Shell { PowerShell, Posix }`, with `Shell::current()`: `PowerShell` when
    `cfg!(windows)`, otherwise `Posix`;
  - `fn command_line(shell: Shell, program: &str, args: &[&str]) -> String`: the program, then each
    argument, joined by one space.
- **An argument is left as it is** when it is not empty and holds only ASCII letters, digits and
  `-_./:@%+=,`, plus `\` for `PowerShell`. **Otherwise it is quoted:**
  - `PowerShell`: `'` + the argument with each `'` written as `''` + `'`;
  - `Posix`: `'` + the argument with each `'` written as `'\''` + `'`;
  - an empty argument is `''` in both.
- **Unit tests, both shells, on every platform:** `a b`, `it's`, `x;rm -rf ~`, `a$(id)b`,
  `` a`id`b ``, `$HOME`, `プロジェクト`, `C:\Users\me\My Projects\svc`, `-n`, the empty string, and
  one plain argument that must stay unquoted.
- **Round trip through a real shell** (one test, `#[cfg]` per platform), for every case above:
  - **Unix:** run `sh -c "printf '%s' <quoted>"`; stdout must equal the argument byte for byte;
  - **Windows:** run `powershell -NoProfile -NonInteractive -EncodedCommand <base64 UTF-16LE>` of
    `[IO.File]::WriteAllText('<tmp file>', <quoted>, [Text.UTF8Encoding]::new($false))`, then read
    the file. It must equal the argument. Writing to a file avoids the console's code page. The
    temporary file is in the test's own temporary folder.
  - CI runs this on all three platforms. **Report the Windows job's line for this test.**

## 2. Commit 2: every command uses it (D1)

- **The eight places** (RFC-080's "Related files"), each built with `command_line`:
  - Git: `git -C <folder> <arguments>`;
  - Jujutsu: `jj -R <folder> <arguments>`;
  - `adapter.rs:434-443` (undo of a release point): `git -C <folder> tag -d <name>` and
    `jj -R <folder> bookmark delete <name>`;
  - `jj.rs:502`: two commands, each its own entry.
  - Every name (branch, target, release point) is one argument, so it is quoted when needed.
- **`GitOperation::finish_command`** becomes `finish_command(self, folder: &str) -> String`,
  returning `git -C <folder> <operation> --continue`. It has not been released (it is not in
  `0.37.0`), so this is not a breaking change for users of `knotra-vcs`. Its caller,
  `view/overlays/conflict.rs:910`, passes the project's folder. The tests at
  `conflict.rs:1189-1202` change with it.
- **Tests:**
  - each of the nine recovery commands and the finishing command, built for a folder with a
    space and a `'`, starts with `git -C` or `jj -R`, and contains no `cd ` and no `&&`;
  - **a real run:** in a temporary Git repository whose folder has a space and a `'`, make a tag
    `v1`, build the release-point undo command, and run it through the platform's shell (as §1)
    with the working folder set to a different, unrelated folder. The tag must be gone.
  - **The guard** (in `knotra-vcs`'s tests): reads every `.rs` file under `crates/knotra-vcs/src`
    and fails if a string literal contains `cd {`, `&& git` or `&& jj`, or if a `suggested_commands`
    value is built with `format!`. **Show it failing on the baseline,** with the lines it names.
- **The guide,** in the same commit:
  - `docs/src/guide/resolve_conflicts.md:20-21`: the example becomes
    `git -C <your project folder> rebase --continue`, and "run it in your own Git tool" becomes
    "run it in a terminal or your own Git tool". The rest of the paragraph stays.
  - Grep `docs/` and `README.md` for `cd `, `&&` and `--continue` in user pages (`docs/src/guide`,
    `docs/src/reference`, `quickstart.md`, `introduction.md`, `README.md`). Report each hit and
    what you did. Pages under `docs/src/contributing/` are design history; leave them.

## 3. Commit 3: a Copy beside each command (D3)

- **Where:** each command in
  - the release window's result rows (`view/overlays/freezer.rs:459`);
  - Change work area's result (`view/overlays/context_switch.rs:348`);
  - History's detail (`view/history.rs:609`).
- **How it looks:** one row per command, the command text on the left, filling the row and
  wrapping, then `ghost_control` with `plain.resolve.copy_command`, as at `conflict.rs:916`.
  **The command is shown as it is copied:** no `$ ` and no leading spaces in the text (History
  shows `    $ ` today). Indent with padding, not spaces.
- **What it does:** one new message, for example `Message::CopyCommand(String)`. It writes the
  command to the clipboard and sets the status line to `plain.resolve.copied`, as
  `CopyFinishCommandRequested` does (`app/conflict_ops.rs:318-321`). The Resolve sheet's own
  message stays as it is.
- **Keyboard:** each Copy is a Tab stop, with its own id.
- **Copy is never squeezed:** at 533 × 400 (800 × 600 at 150 %), Japanese, with a folder path long
  enough to wrap, Copy keeps its natural width inside the viewport. Use `label_overflow_guard.rs`'s
  `check_label`, in a test that stays.
- **The guide:** `docs/src/guide/save_release_point.md:25`'s "run the command it shows" becomes
  "click **Copy** beside the command it shows, and run it in a terminal". `docs/src/guide/history.md`
  line 5-6: after "recovery hints", add ", each with **Copy**".
- **Tests,** each shown failing first where it can:
  - in all three places, both languages: the command is on screen exactly as built, and pressing
    Copy publishes `CopyCommand` with exactly that text;
  - the keyboard reaches Copy in the release window's result;
  - an old History entry (`cd "…" && …` from a saved log) still shows its text, with Copy.

## 4. Gates, on Rust 1.95, before each push

```
cargo +1.95 fmt --all --check
cargo +1.95 clippy --workspace --all-targets -- -D warnings
cargo +1.95 test -p knotra
cargo +1.95 test -p knotra-ui --features test-support
cargo +1.95 test -p knotra-vcs
git diff --check
cargo +1.95 clippy -p knotra --bin knotra -- --force-warn dead_code     # must print no "never used"
cargo +1.95 deny --manifest-path Cargo.toml check
mdbook build docs
```

**Run each line as written.** The total is 810 at `e61b585` (632 + 72 + 106). State the baseline
count you start from. Paste every `test result` line, and add them up.

## 5. Evidence

Headless renders are enough; no live session. Two images, written by the tests' own snapshot
helper into `.git-exclude/evidence/rfc-080/`:

1. the release window after an undo that failed, English, 1280 × 720, 100 %;
2. the same, Japanese, 800 × 600 at 150 %, with the long folder path.

**Privacy:** the folder on screen is the test's own temporary folder or a fixed fictional path;
say which. The strict chunk check (IHDR, IDAT, IEND only, nothing after IEND), by a script, pasted.

## 6. Report

Number it one above the highest number already in `.git-exclude/review-request/` (so 377, if nothing else arrives first).

- Each commit, with its tests failing on the baseline where a behaviour changes, then passing.
- The Windows CI line for the round-trip test.
- The guard's failure on the baseline.
- The grep, and the guide lines changed.
- The two images.
- Gates, pasted, with each crate's counts and their sum.
- **CI's result for each commit once its run has finished, with the ids.**
- knotra's status, reflog (pasted) and `git worktree list`.
