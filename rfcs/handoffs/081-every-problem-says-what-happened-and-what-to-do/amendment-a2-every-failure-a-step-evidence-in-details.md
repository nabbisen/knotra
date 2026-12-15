# RFC-081 handoff Amendment A2: every failure a step, the evidence in the details

Answers report 383 (Review 385). **Start now**, on `main` at `e7aa98e` or later. **Three commits**
(§1–§3), then the evidence (§4), one report. **No new catalog text.** If one turns out to be
needed, stop and file a request. **This amendment is immutable.** The checkout rules and the test
isolation rules of the handoff hold.

## 1. Commit A2-1: the stash decision tells "none" from "unreadable" (F3)

- **Reading `refs/stash`** gives one of three answers: `Absent` (`git rev-parse -q --verify
  refs/stash` exits 1 with empty output), `Present(id)`, or `Unreadable` (anything else, including
  failure to start the command).
- **One pure function** decides what to do from (before, the save's success, after), with every
  combination in a unit test:
  - **before `Unreadable`** → do not save. Failed, `get_latest_failed`. Nothing changed.
  - **the save failed** → Failed, `get_latest_failed` (covered by §2's fallback too).
  - **after `Unreadable`** → read once more. Still `Unreadable` → **no merge, no pop.** Failed,
    `get_latest_failed`, with the read-only `git stash list` command. Its `error_message` (shown
    only in the details) says that the work was saved as "knotra-smart-pull" and not restored.
  - **after equal to before** (both `Absent`, or the same `Present(id)`) → nothing saved: as today.
  - **after `Present(new id)`, different from before** → knotra's entry is `new id`: as today.
- `smart_pull` calls the function and does nothing the function did not choose.
- **Tests:**
  - the unit table above;
  - the existing integration tests, unchanged and green.
  - Show the unit test for "before `Unreadable`, a user entry exists, nothing saved" choosing *do
    not save*, and show that the old logic (`Option` comparison, ported into the test as a
    reference) chose *pop*.

## 2. Commit A2-2: every Failed project carries a step, by construction (F1)

- **One fallback per operation, where its results are collected:**
  - Get latest safely: `app/shared.rs` `apply_recovery_result_rule`, which every Get latest path
    goes through, the "project not found" path at `app/sync.rs:181` included;
  - Change work area;
  - Save release point.
- **The rule:** a result whose effective outcome is Failed and that has no step gets the
  operation's generic step:
  - Get latest: `get_latest_failed`;
  - Change work area: `switch_failed`, with its `{target}`;
  - Save release point: `release_point_not_saved`.
  - **Exempt:** Rolled back rows, Rollback failed rows (they already have `release_point_not_removed`)
    and Skipped rows.
- **Tests that drive the paths,** each in a temporary repository, each asserting that a step is
  shown under the row:
  - an unreadable working tree. For example, make `.git/index` unreadable; `#[cfg(unix)]`, and
    say what you used.
  - `git stash push` failing: an `index.lock` present;
  - the project's folder removed after planning;
  - Change work area with an unreadable working tree.
  - The task-join path cannot be driven: cover it with a unit test of each fallback.
- **The guard** now asserts on results, not on construction sites. Over every path above, plus the
  existing integration scenarios, every Failed result has a step after the fallback. Keep the
  construction-site guard as it is, too.
- `plain.switch.failed_hint`: if it is now unused, remove it from both catalogs and say so.
  Otherwise say where it is still shown, and that it is true there.

## 3. Commit A2-3: the tool's message only in the details (F2)

- **In all three windows** (Get latest safely, Change work area, Save release point), the reason
  line (`view::reason_line`, the tool's message or `error_message`) is drawn **only while the
  details are open**, under that project, after the step.
- **Change work area's body** while failed shows no tool text. The step sentence under the result
  says what happened and what to do, drawn once.
- **History** is unchanged: its expanded entry is already the details.
- **Tests, both languages, in each window:**
  - **Details closed:** the step and its Copy are found. The reason line is **not** found. Use a
    sentinel `stderr` and a sentinel `error_message`, and assert that neither is on screen.
  - **Details open:** both are found.

## 4. Evidence (the handoff's §6, after A2)

The six images of the handoff's §6, plus:

7. Change work area, failed, Japanese, 800 × 600 at 150 %, details closed: no English on screen
   but the folder path.
8. The same, details open: the reason line under the project.

Same index, privacy note per image, and chunk check, as §6 states.

## 5. Proof that the tests can fail

- **Commit 1's safety tests,** in a scratch worktree at `11fe284` (before RFC-081), with the tests
  ported over: paste their failures. They are the nothing-saved-with-an-older-entry test, the S2
  override test, and the stopped-restore detection test.
- **A2's new tests,** against `e7aa98e`: paste their failures.
- Say any test that could not be ported, and why.

## 6. Report

Number it one above the highest in `.git-exclude/review-request/`.

- Per commit: the failing-then-passing tests.
- The unit table's output (§1).
- The paths driven (§2), and what made each fail.
- The sentinel tests (§3).
- The eight images, with the index and the privacy check.
- Gates, pasted, with each crate's counts and their sum (885 at `e7aa98e`).
- **CI's result for each commit once its run has finished, with the ids.**
- knotra's status, reflog (pasted) and `git worktree list`.
