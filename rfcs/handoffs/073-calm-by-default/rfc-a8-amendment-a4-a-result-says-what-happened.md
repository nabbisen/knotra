# Amendment A4 to the RFC-073 A8 handoff: a result says what happened

To: `rfcs/handoffs/073-calm-by-default/rfc-a8-one-name-for-each-thing.md` and its Amendments A1 to
A3. Follows the review of your last report. Issued 2026-12-12. **Immutable.**

**Start now.** Baseline: `origin/main` (`a47acf5` or later). Your pushed commits stand. This adds two
commits, seven captures, and one short report. The decision behind §2 is the last addendum of
`rfcs/accepted/073-calm-by-default.md`.

## 1. First commit: "Needs help" is never a result (D19)

**The defect.** `plain.needs_help` is still shown as a project's result in two places:
- `smart_pull.rs:629`, the result rows of Get latest. Your own `setting-a-after/02` shows it:
  "1 failed" above a row that says "Needs help".
- `freezer.rs:407`, the result rows of Save release point (§2 settles that window's words).

The running phase (`smart_pull.rs:423`) already says "Failed", so the same project changes its word
when the run ends.

**The change:**
- Both places say Failed / 失敗. Remove `plain.needs_help`.
- Rename the three keys, so that a key's name cannot hide its text again:

  | Now | Becomes | Text (unchanged) |
  |---|---|---|
  | `plain.get_latest.done_row` | `plain.result.done` | Done / 完了 |
  | `plain.get_latest.needs_help_row` | `plain.result.failed` | Failed / 失敗 |
  | `plain.get_latest.skipped_row` | `plain.result.skipped` | Skipped / スキップ |

**The test.** The D19 test reads a list of keys, so it cannot see which key a screen uses. Keep it,
and add one that renders. For Get latest's running rows and its result rows, in both languages,
with one project done, one failed and one skipped without a reason:
- the three words are shown;
- "Needs help" / 「対応が必要」 is not.

Show it failing on today's code first.

**In the same commit:**
- **The crossing test types with real keys.** It sends `SearchChanged` messages today, so the field's
  own key handling is not tested. Send key events through the widget tree instead:
  `iced_test::simulator::typewrite("m")`, then
  `iced_test::simulator::press_key(Named::Backspace, None)`, and `drive` each message that `Rig`
  collected. I ran exactly this on `a47acf5`: all six steps keep the focus and the right mode.
- **Five meanings in `glossary.md`:**

  | Term | Meaning |
  |---|---|
  | Needs help | A project that needs you: a choice to make, one last step to run, a status that could not be read, or a missing folder |
  | Done | It worked, for one project or for a whole run |
  | Failed | It did not work, for one project or for a whole run |
  | Some failed | In one run, some projects failed and others did not |
  | the list | knotra's list of projects |

## 2. Second commit: an undone release point is never shown as saved

**The defect.** It is older than A8. I reproduced it with two real projects: the first is saved, the
second fails, so knotra undoes the first. The tag really is gone, yet the window says:

> We stopped and undid all changes.
> first: **Saved**

- **Cause:** `freezer.rs:395` and `:402` ask `pr.success` first. `execute_freeze_with_message` leaves
  `success: true` on a project it later undoes, so the "Undone" arm is never reached.
- **Worse, when the undo fails:** the window says "Show details for instructions", but the command is
  drawn only under `!pr.success` (`freezer.rs:429`). The project that has it is exactly the one with
  `success: true`. **The command never appears.**
- **The same mistake elsewhere:** the strip says "1 done", History and the detail panel show the green
  check, and the copied log says `[ok]`, for a release point that no longer exists.

**The change:**
- **One function** decides a project's state in a release run: done, failed, rolled back or rollback
  failed. Rollback is asked **before** `success`. The window reads its word and its sign from it.
  - The words and signs are in the RFC addendum's table. Use the existing keys
    `history.rollback_note` and `history.status_rollback_failed`. Remove `plain.release.row_saved`
    and `plain.release.row_undone`.
  - The sign is a `status_badge`, as D9 asks, not the plain "✓", "⟲" and "!".
- **Show details** answers "why" and "how":
  - the command, for every project that has a `recovery_hint`;
  - the first line of `stderr`, for a failed project, as Get latest's window does
    (`smart_pull.rs:673`). Today this window gives no reason at all. Where `execute_freeze_with_message`
    builds the project's result, use `error_message` when `stderr` is empty (a missing folder).
- **History, the detail panel, and the copied log** have only the saved log, whose format stays as it
  is. In a run with `rollback_attempted`, a project that succeeded is:
  - *rollback failed*, if the run's `rollback_succeeded` is not `Some(true)` and `recovery_hints` has
    an entry for that project;
  - *rolled back*, otherwise.

  Put this in one function too, and use it in all three.
  - History shows the word on its own line below the project's name, where a skip reason goes.
  - The copied log, which stays English, says `[ROLLED BACK]` or `[ROLLBACK FAILED]`.
- **The activity strip:** for such a run, the run's own result replaces the counts:
  "<operation>: Rolled back" / "<operation>: Rollback failed", with the operation name it already
  has, and the same in Japanese with the existing keys.
- **The guide,** `save_release_point.md`. The **Workflow** line's last step becomes "→ result". Then
  add this section after "Never overwrites…":

  > ## If saving fails
  >
  > knotra stops at the first project that fails, and removes the release point from the projects
  > that already had it. Each project says what happened to it.
  >
  > | Result | Meaning |
  > |---|---|
  > | **Done** | The release point was saved. |
  > | **Failed** | It could not be saved. Click **Show details** to see why. |
  > | **Rolled back** | It was saved, then removed. Nothing is left to do. |
  > | **Rollback failed** | It was saved, and could not be removed. Click **Show details** and run the command it shows. |

**Tests,** each shown failing first:
1. **A real run** in `git_integration.rs`: two projects, the second one's folder is missing. The
   outcome is `RolledBack`, the first has `rollback_succeeded == Some(true)`, and its tag is gone.
2. **The window,** both languages, for a rolled-back run and for a run whose rollback failed: each
   row's word; "Done" is not shown for the undone project; with details open, the failed project's
   reason and the recovery command are shown.
3. **The strip, History, and the copied log** for both runs. **The detail panel:** its sign is not
   success.

## 3. Evidence

Seven captures, on the final commit. Replace the files of the same name.

| File | Must show |
|---|---|
| `setting-a-after/02-get-latest-mixed-summary.png`, and B's | the failed row says Failed / 失敗 |
| `setting-a-after/09-ready-check-combined-blockers.png`, `setting-a-after/13-get-latest-note.png` | "✓ 2 selected" and "✓ 3 selected". Both files are from before `45e7bec` and still have two spaces |
| `setting-b-after/09-ready-check-combined-blockers.png` | **完了待ち** with 未コミットの変更. Yours shows 選択が必要, which is a different state. Mark `docs-site`'s file done first, as you did for `setting-b-after/06` |
| `setting-a-after/15-release-rolled-back.png` | new: a Rolled back row and a Failed row |
| `setting-b-after/16-release-rollback-failed.png` | new: a ロールバック失敗 row, details open, the command visible |

The last two may be headless; say so. In 16, use a path under `/tmp/knotra-demo/`.

**`INDEX.md`,** four lines:
- `setting-a-after/01`: the three projects are `conflict`, `proj-conflict-01` and `proj-conflict-02`,
  not `docs-site`.
- `setting-a-after/02`: your line says `ahead-behind` is "Done" and the conflicts are "Needs help".
  The image shows `ahead-behind` as "Needs help". **Reading this row correctly would have found §1.**
- "Honest gaps": image 14 shows `reason_conflict`, not `dirty_hint`/`reason_dirty`. The last review
  already said so.
- The build: twelve files are older than `45e7bec`. Give each kept file the commit it was really
  captured on.

## 4. Report

A short report on this amendment only; it does not replace 241. Give: each new test failing and then
passing, every gate, the test counts, CI's result, and the seven captures, each described after
opening it.

No version change, and no CHANGELOG entry.
