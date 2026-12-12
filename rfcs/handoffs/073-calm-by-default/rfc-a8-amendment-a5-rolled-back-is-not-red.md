# Amendment A5 to the RFC-073 A8 handoff: Rolled back is not red

To: `rfcs/handoffs/073-calm-by-default/rfc-a8-one-name-for-each-thing.md` and its Amendments A1 to
A4. Follows Review 374 of your report 242. Issued 2026-12-12. **Immutable.**

**Start now.** Baseline: `origin/main` (`62e0618` or later). Your pushed commits stand. This is **one
commit, three captures, and one short report.**

## 1. The sign

The addendum in `rfcs/accepted/073-calm-by-default.md`, which A4 §2 points to for "the words and
signs", gives Rolled back the **info** tone and the **skipped** symbol: "Rolled back is not red, so
the red row is the one to act on." The code gives it danger and alert, and 242 does not say so.

`setting-a-after/15` shows why it matters. The window says "Try again after fixing the highlighted
items", and both rows are red, but only `docs-site` needs fixing.

- `ProjectRunOutcome::RolledBack` → `(Tone::Info, status_symbol::skipped())`.
- **Keep one mapping.** `FreezeProjectState` and `badge_for_freeze_project_state` repeat
  `ProjectRunOutcome` and `badge_for_project_run_outcome`. Remove them: `freeze_project_state`
  returns `ProjectRunOutcome`, and the window reads its sign from the one function. Then the window
  and History cannot differ.
- The whole run's sign (`summarise_status`) stays as it is.

## 2. The tests A4 asked for

Two of my mutations pass all 626 tests today:
- History reverted completely (the old badge, and no word below the name);
- the window's Rolled back sign changed to the green check.

So add or correct:
1. **The sign:** `badge_for_project_run_outcome` gives success, danger, info, info and danger for
   Done, Failed, Skipped, Rolled back and Rollback failed.
2. **History, rendered** (A4 §2, test 3): an opened entry, both languages, for a rolled-back run and
   for a run whose rollback failed. The word is shown below the project's name, and for the second
   run so is the recovery command.
3. **The strip:** `find("0 done")` can never be found, because the run in the test has one done
   project. Check "1 done" / 「1 件完了」, by exact text of the whole line the old code would draw,
   in both languages and for both runs.
4. **The detail panel:** add the run whose rollback failed. Its sign is danger.
5. **The D19 key list** in `i18n.rs`: add `plain.result.done`.

Show 1 to 4 failing first: 1 on today's code, the others on the mutation that each is meant to catch.

## 3. Comments

- `freezer.rs`: the new text was inserted between `continuation_line` and its own doc comment, so
  that comment now describes `FreezeProjectState`. Put it back above `continuation_line`.
- `keyboard_acceptance.rs`: the crossing test's comment says
  `typing_in_the_search_box_never_leaves_the_field` sends raw events. It sends messages. Remove the
  claim.
- `operation.rs`: `error_message` is set for every result, not only when `stderr` is empty. The
  window prefers `stderr`. Say that.

## 4. Evidence

All three may be headless. Open each one before writing its line.

| File | Must show |
|---|---|
| `setting-a-after/15-release-rolled-back.png` | Rolled back with the info sign, Failed with the red one |
| `setting-b-after/16-release-rollback-failed.png` | Project **names** in the name column (yours has paths there), and the command knotra really builds: `cd "/tmp/knotra-demo/demo/billing-service" && git tag -d v1.0.0` |
| `setting-a-after/17-history-rolled-back.png` | new: the rolled-back run in History, opened |

**`INDEX.md`:**
- The note on `setting-b-after/09` says no version of it ever showed 選択が必要. The one filed with
  report 241 did. Remove that sentence.
- The twelve old files were the nine you list, `a2-no-matches/after-…png`, and the former
  `setting-a-after/09` and `13`. Give the `a2-no-matches` file its build too.

## 5. Report

Short, on this amendment only: each test failing and then passing, the gates, the counts, CI's result,
and the three captures. **If you leave out or change anything asked here, say so first.**

No version change, and no CHANGELOG entry.
