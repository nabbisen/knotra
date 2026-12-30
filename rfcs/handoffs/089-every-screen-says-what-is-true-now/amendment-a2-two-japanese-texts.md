# RFC-089 — implementation handoff, Amendment A2: two Japanese texts

Implements RFC-089 [Amendment A1](../../accepted/089-every-screen-says-what-is-true-now.md), accepted
2026-12-30. Issued 2026-12-30. **Immutable.**

**Start now,** with the handoff's Amendment A1: one push and one report for both. If A1 is already
filed, this is its own commit and a short report.

| Text (today, in the Japanese catalog of `i18n.rs`) | New text |
|---|---|
| 処理を停止し、すべての変更を元に戻しました。 | 処理を停止し、すべての変更を取り消しました。 |
| 選択が必要 — 解決後にスキップ解除できます (`plain.get_latest.note_needs_choice`) | 選択が必要なため、解決するまでスキップします。 |

- English does not change. 「元に戻す」 on the button that brings back a removed project does not change.
- Search code, tests and `docs/` for both old texts.
- The second text is longer. Read it in Get latest's plan and in its result, in Japanese at 150 %.
- One line in `CHANGELOG.md` is not needed: the entry on undoing covers the first, and the second is a
  correction of wording.
