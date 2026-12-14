# RFC-081 handoff: every problem says what happened, and what to do

**Where this file lives, decided in writing:** it implements an accepted RFC, so it lives under
`rfcs/handoffs/`, in RFC-081's own folder.

Read RFC-081 first (`rfcs/accepted/081-every-problem-says-what-happened-and-what-to-do.md`), all of
it, D9 above all. The owner accepted it with one instruction: **"Make them safe operations."**
Where this handoff and the RFC seem to differ, the RFC wins: stop and file a request.

**Start now.** Baseline: `origin/main`, at the commit that accepts RFC-081 or later. **Four
commits**, in this order, one review request. No version change. No CHANGELOG entry: I word it at
release preparation. **The catalog texts are the RFC's, character for character.**
`work_not_found` (D9 S1) is awaiting the owner's approval; use it as written, and if the owner
changes it I will issue an amendment.

**The checkout rules hold:** no `git stash`, `git reset`, `commit --amend` or file moves in the
shared checkout; a pushed commit is never rewritten. Anything run against another commit runs in a
scratch worktree with its own `CARGO_TARGET_DIR`. **Every test that runs Git or Jujutsu does so in
its own temporary folder, with `GIT_CONFIG_GLOBAL=/dev/null` and `GIT_CONFIG_NOSYSTEM=1`**
(`/dev/null` → `NUL` on Windows), never in knotra's checkout. Assert the folder is a temporary one
before the first command.

**This handoff is immutable.**

## 1. Commit 1: Get latest never touches work it did not save (D1 detection, D9 S1, S2)

This commit comes first because it fixes harm, not wording.

- **S1, in `vcs/git.rs` `smart_pull`:**
  - Before `git stash push`: read `git rev-parse -q --verify refs/stash` (absent is a valid
    answer). After it: read it again.
  - **Unchanged:** stop. No `merge`, no `pop`. Failed, with the step `get_latest_failed`. Nothing
    in the project has changed; the test proves it (`git status --porcelain` and
    `git stash list` identical before and after).
  - **Changed:** the new value is knotra's entry; keep its commit id.
  - **Restore:** find that id in `git stash list --format=%H`, and pop exactly `stash@{n}`.
    **Not found:** pop nothing; Failed, with `work_not_found`. **Restore stops** (D1): the entry
    stays, as Git leaves it.
  - knotra runs no other `stash` subcommand on any other entry, anywhere. A guard test: grep the
    `knotra-vcs` sources for `"stash"` arguments and allow only `push` (with `-m`,
    `knotra-smart-pull`), `list`, and `pop` with an explicit `stash@{n}`. Note: `stash_entries`
    (`adapter.rs:891`) only reads; say what it runs.
  - Probe each case first in a temporary repository, as the RFC did, and paste the transcript.
    The "nothing saved" case: I reproduced it with only an untracked file, which knotra does not
    reach (endringer's `is_dirty` ignores untracked files). **Find a case knotra does reach**, for
    example the files changing between the check and the save, made deterministic in the test, and
    say which you used.
- **D1 detection, in `vcs/git.rs` (around 495-515) and `ConflictStatus`:** `has_conflict` is true
  when an operation is in progress **or** `conflict_count > 0`. When the count cannot be read,
  `detection_unavailable` is true. **"Ready to finish" stays exactly as it is.** List every reader
  of `has_conflict` and `detection_unavailable` in knotra-app, with file and line, and say for each
  what changes for the user.
- **S2, in `state/sync.rs` `build_plan` (around 195-230):** the order becomes: not selected →
  no status → **detection unavailable (skip: `MissingStatus`)** → **needs a choice (skip:
  `Conflict`)** → the user's override → the default. An override never reaches a project that
  needs a choice, or whose state is unknown.
- **The retry:** show, with a test, that a retry builds its plan from fresh state, so S2 applies.
  If it does not, make it so in this commit.
- **Tests, each failing on the baseline:**
  - the stopped restore: Resolve shows; the dashboard row is "Needs a choice"; the next plan
    skips it, with or without an override; after Mark done on every file, the row is no longer
    "Needs a choice";
  - a save that creates no entry, with an older user stash: that stash is untouched;
  - a moved entry (a second stash pushed between save and restore) is found by id; a dropped one
    gives `work_not_found`;
  - an unreadable count: `detection_unavailable`, skipped.

## 2. Commit 2: every Failed project carries a step, in the user's language (D1 result, D2, D5, S4-S6)

- **`RecoverySituation`** in `knotra-vcs`, public, `#[non_exhaustive]`, with `message_key()`.
  `RecoveryHint` gains `situation_kind: Option<RecoverySituation>`, `#[serde(default)]`. The
  English `situation` stays, for Copy log only.
  - **Every** place that builds a `RecoveryHint` sets a kind. A guard test fails if one does not
    (as RFC-080's guard did for commands).
  - `switch_blocked_by_changes` carries **no command** (D5).
- **D2's new cases:**
  - **Split history (Git):** after `merge --ff-only` is refused, read-only
    `git rev-list --left-right --count HEAD...@{u}`. Both counts above 0 → `history_split`.
    Anything else, or a failure to read → `get_latest_failed` (S4). If the work was saved, the
    restore runs exactly as today, under §1's rules.
  - **Fetch-only path** (`app/sync.rs:206`): a failed fetch carries `fetch_failed`.
  - **Every other failure** of Get latest safely and Save release point carries
    `get_latest_failed` / `release_point_not_saved`. A failure that a later rollback undid shows
    "Rolled back" as today, with no step.
  - **A guard** drives every failure path of the three operations (Get latest safely, Save release
    point, Change work area) and asserts a step. List the paths it drives.
- **D1 result rule,** in one function at `app/sync.rs:218`: a project with a step is Failed. **S5:**
  this function only sets what is shown and recorded; show that no control flow reads it
  differently (grep the readers of the outcome, list them).
- **S6:** a History file written by 0.38.0, committed as a test fixture (fictional paths only),
  loads; its steps draw with no English line.
- **Tests:** each new case with a real repository where Git is the cause; the guards fail on the
  baseline; both languages.

## 3. Commit 3: a step sits under its project, always shown (D3)

- **Four places:** Get latest safely's result, Save release point's result, Change work area's
  result, and History's expanded entry. Under each project's row: its step's sentence, then each
  command with its Copy (RFC-080's `command_copy_row`). **Not behind Show details.** History's
  "Recovery steps" heading and list go; if `history.recovery_header` is then unused, remove it from
  both catalogs.
- **The details keep the evidence:** commands run, and the tool's message. **Change work area
  gains the reason line,** as Get latest's and Save release point's rows have it.
- **The reason line** in all three windows: the first line of `stderr` that does not start with
  `hint:`, falling back to `error_message`. One shared function.
- **Tests:** in each place, with details closed, the step and its Copy are found and the tool's
  message is not; with details open, both. The reason line, given the probed split-history
  `stderr`, is "fatal: Not possible to fast-forward, aborting."
- **Layout:** at 800 × 600 and 150 %, both languages, the longest step (`work_not_restored`) wraps
  inside its row, and nothing is cut. Add a case to the existing overflow guard for each window.

## 4. Commit 4: names, and the texts on screen (D4, S3, D6-D8, guide)

- **D4:** one pure function in `knotra-vcs` (for example `release_point_name_problem(&str) ->
  Option<NameProblem>`), returning the **first** rule broken, in the order: empty, characters,
  edges, double dot, `.lock`. `freeze_name_is_valid` and the field's message use it.
  - **Oracle test:** over a fixed list (each rule's edges, and names that pass, `v1.2.3`,
    `a.b_c-d`, `1`, `V-1_0`), every name the function accepts is accepted by
    `git check-ref-format refs/tags/<name>` **and** by `git tag <name>` in a temporary repository.
    Where `jj` is installed, also `jj bookmark create <name>`. **Report whether the `jj` part ran,
    locally and on each CI platform.**
- **S3:** `execute_freeze` and `execute_freeze_with_message` (`adapter.rs:275/286`) and
  `create_tag` / `create_tag_with_message` refuse a name the function refuses **before running
  any command**, with a Failed result for every project and no rollback needed. **`delete_tag`,
  `push_tag`, `list_tags` and the rollback never refuse a name:** they act on names that already
  exist, including ones saved before 0.39 (`release/1.0`). A test proves the rollback of an old
  `release/1.0` tag still runs.
  - This changes public `knotra-vcs` behaviour; say so in the report, for the CHANGELOG.
- **D6-D8:** the texts, both catalogs.
- **Guide pages made false by this RFC**, each updated in this commit:
  - `docs/src/guide/get_latest_safely.md:18-21`: Get anyway, the result of a stopped restore, the
    step under each project;
  - `docs/src/guide/save_release_point.md`: the name rule (around line 8), and the results table
    (lines 23 and 25: Failed's and Rollback failed's "Click Show details" no longer hold);
  - "Keyboard Shortcuts" → "Keyboard shortcuts" in `docs/src/reference/keyboard.md:1`,
    `docs/src/SUMMARY.md:22` and the link text at `docs/src/guide/dashboard.md:75`.
  - **Grep `docs/src` and `README.md`** for "highlighted", "Show details", "stash", "Recovery" and
    "release name". List each hit, and whether it changed.
- **Tests:** each text rendered on its screen in both languages, with details open and closed
  where both apply (a wording rule is checked on screen). The catalog tests.

## 5. Gates, on Rust 1.95, before each push

```
cargo +1.95 fmt --all --check
cargo +1.95 clippy --locked --workspace --all-targets -- -D warnings
cargo +1.95 test -p knotra
cargo +1.95 test -p knotra-ui --features test-support
cargo +1.95 test -p knotra-vcs
git diff --check <baseline>..HEAD
cargo +1.95 clippy -p knotra --bin knotra -- --force-warn dead_code     # must print no "never used"
cargo +1.95 deny --manifest-path Cargo.toml check
mdbook build docs
```

**Run each line as written.** The total is 828 at `cd4d07c` (641 + 72 + 115). State the baseline
count you start from. Paste every `test result` line, and add them up.

## 6. Evidence

Headless renders, written by the tests' own snapshot helper into
`.git-exclude/evidence/rfc-081/`, each answering a question in an index (question, file, what it
shows):

1. Get latest's result after a stopped restore: the Failed row with `work_not_restored` and no
   details open. English 1280 × 720 at 100 %; Japanese 800 × 600 at 150 %.
2. The dashboard right after: the row with Resolve.
3. Get latest's result with a split history, Japanese, details open: the step, then the reason
   line.
4. Save release point after a failed undo, details closed: the command and its Copy.
5. History, an expanded entry with two failed projects: each step under its own project.
6. The name field with `v1..2`, both languages.

**Privacy:** every path on screen is the test's temporary folder or a fixed fictional path; say
which, per image. The strict chunk check (IHDR, IDAT, IEND only, nothing after IEND), by a script,
pasted.

## 7. Report

Number it one above the highest number already in `.git-exclude/review-request/`.

- Per commit: the tests that fail on the baseline, then pass.
- §1's probe transcripts, the reachable "nothing saved" case, the stash guard's allowed list, and
  the readers of `has_conflict` / `detection_unavailable`.
- §2's list of failure paths the guard drives, and the outcome readers (S5).
- §4's oracle output, whether `jj` ran (locally, per CI platform), the public behaviour change,
  and the guide grep.
- The images, with the index and the privacy check.
- Gates, pasted, with each crate's counts and their sum.
- **CI's result for each commit once its run has finished, with the ids.**
- knotra's status, reflog (pasted) and `git worktree list`.
