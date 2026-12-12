# RFC-073 A8 follow-up: one name for saving a release point

Follows Review 375 §3 and the owner's approval (2026-12-12). The decision is the last addendum of
`rfcs/accepted/073-calm-by-default.md`. Issued 2026-12-12. **Immutable.**

**Start now.** Baseline: `origin/main` (`83da374` or later). **One commit, no captures, one short
report.** No version change, and no CHANGELOG entry.

## 1. The change

The activity strip, History and the detail panel name the operation with
`plain.activity.kind_freeze`: "Record release point" / 「リリースポイントを記録」. The button and the
window say "Save release point" / 「リリースポイントを保存」 (`plain.save_release_point`).

- In `operation_kind_label` (`view.rs`), `OperationKind::Freeze` reads `plain.save_release_point`.
- Remove `plain.activity.kind_freeze` from both catalogs. One key, so the two cannot drift apart again.
- Leave `plain.activity.kind_freeze_rollback` as it is. Nothing creates that kind today.

## 2. The test

Render the activity strip after a release run that saved one project, in both languages. The line
reads "Save release point: 1 done" / 「リリースポイントを保存: 1 件完了」, and "Record" / 「記録」 is not
shown. Show it failing on today's code first.

## 3. Check before you finish

- Grep `docs/`, `README.md` and the tests for "Record release point" and 「リリースポイントを記録」.
  Change any hit, and list each one in the report.
- `label_overflow_guard.rs`: if the strip's or History's label is measured there, the new text is
  longer in English. Run the guard and say what it measured.

## 4. Report

Short: the test failing and then passing, the grep's hits, every gate, the test counts, and CI's
result.
