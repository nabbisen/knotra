# Amendment A1 to the RFC-073 A8 handoff: "Uncommitted changes", and blockers that help

To: `rfcs/handoffs/073-calm-by-default/rfc-a8-one-name-for-each-thing.md`. Issued 2026-12-12.
**Immutable.**

Read first: RFC-073's two A8 addenda (2026-12-11, as revised on 2026-12-12, and 2026-12-12), in
`rfcs/accepted/073-calm-by-default.md`. Their tables are exact.

**Start now, together with the handoff.** This amendment adds a **fifth commit** for §1 and §2
below; the handoff's four commits stand, with the replacements named here. If some of them are
already pushed, put the replacements in the fifth commit. Never rewrite a pushed commit.

## 1. The release blockers (replaces "Release blocker" in the handoff's §1)

Each blocker says the state, why it blocks, and what to do.

| Blocker | Condition | English | Japanese |
|---|---|---|---|
| Needs a choice | unfinished operation, files unmerged, or the count is unknown (always for jj) | Needs a choice: some files are not settled. Use Resolve on the dashboard. | 選択が必要：未解決のファイルがあります。ダッシュボードの「解決」で選んでください。 |
| Ready to finish | unfinished operation and `conflict_count == Some(0)` | Ready to finish: one step is left. Resolve on the dashboard shows how. | 完了待ち：最後の手順が残っています。ダッシュボードの「解決」で確認できます。 |
| Uncommitted, Git | `UncommittedChanges` | Uncommitted changes: the release point would not include them. Commit them first. | 未コミットの変更があります。このままではリリースポイントに含まれません。先にコミットしてください。 |
| Uncommitted, jj | `UncommittedChanges` | Uncommitted changes: commit them first. | 未コミットの変更があります。先にコミットしてください。 |

- The name-in-use and unreadable blockers do not change.
- **RFC-065 D3 stands:** every blocker is shown, once, the operation's line first.
- **Use one condition for "ready to finish"**, the dashboard's, as the handoff says.
- **The sentences are longer than before.** They wrap inside their column, under their own first
  line, and push nothing out of the window. Add these rows to the overflow guard, in both languages,
  at 800 × 600 and 1280 × 720, at 100 % and 150 %.
- **Tests:** one per row of the table, in both languages. The Git and jj rows must differ.

## 2. "Unsaved" becomes "Uncommitted changes"

**Keys.** Rename those that carry the old word, so that the glossary's key column reads true:

| Old key | New key | English | Japanese |
|---|---|---|---|
| `filter.dirty` | same | Uncommitted changes | 未コミットの変更 |
| `plain.status.unsaved_work` | `plain.status.uncommitted_changes` | Uncommitted changes | 未コミットの変更 |
| `dashboard.progress.uncommitted` | same | Changed files | 変更したファイル |
| `detail.label_dirty` | same | Changed files: | 変更したファイル: |
| `plain.get_latest.note_unsaved` | `plain.get_latest.note_uncommitted` | RFC table | RFC table |
| `plain.release.blocker_unsaved` | `plain.release.blocker_uncommitted`, and `…_uncommitted_jj` | §1 | §1 |
| `plain.switch.reason_dirty` | same | RFC table | RFC table |
| `plain.switch.dirty_hint` | same | RFC table | RFC table |

- `note_uncommitted` replaces the handoff's 「未保存の作業あり — デフォルトでは更新の確認のみ」.
- **This list is what I found, not an enumeration.** Add `unsaved` and `未保存` to the handoff's §0
  search, with their hits in the same table.

**Tests:**
- `first_level_wording_has_no_developer_jargon`: remove `commit` and `uncommitted` from
  `FORBIDDEN_EN`, and the exception that only `commit` needed. Say why in the comment, citing the
  2026-12-12 addendum. Every other word stays forbidden.
- **New:** no catalog value, under any key, contains "unsaved" (any case) or 「未保存」. Show it
  failing before the change.

**Width.** The chip's name is longer in both languages, so the chips may wrap earlier.
- Run the label-overflow and squeeze guards, re-measure the pinned points, and paste the numbers.
- As in the handoff's §4: a pinned point that changes its **mode** is a stop and report.

## 3. The guide (adds to the handoff's §3)

- **Replace "unsaved"** in `docs/src/guide/change_work_area.md`, `get_latest_safely.md`,
  `save_release_point.md` and `dashboard.md`, in `docs/src/reference/glossary.md`, and in
  `README.md` (its text and the image's alt text).
  - Glossary: **Uncommitted changes** — "Changed or new files that are not committed yet".
    **Changed files** — "Modified or staged tracked files".
  - `docs/src/contributing/ui-ux-*.md` record an earlier design. Leave them.
- **`save_release_point.md` gains a section after the workflow:**

  > ## If a project is not ready
  >
  > knotra saves nothing until every selected project is ready. Each project that is not says why.
  >
  > | The message starts with | What to do |
  > |---|---|
  > | **Needs a choice** | Open **Resolve** on the project's dashboard row and settle each file. |
  > | **Ready to finish** | Open **Resolve** on the project's dashboard row, copy the command it shows, and run it in your Git tool. |
  > | **Uncommitted changes** | Commit the changes. |
  > | **This release name is already in use** | Choose another name, or remove the old release point. |
  > | **Couldn't read this project** | Make sure the project's folder still exists. |
  >
  > Then run the ready check again.

  Check each sentence against the built app before pushing. If one is not true, stop and report.

## 4. Evidence (adds to the handoff's §5)

Before and after, settings A and B, under the same rules:
- the ready check with a Git project in each of the three states of §1. Include one row that shows
  **both** "Ready to finish" and "Uncommitted changes" (a merge, every file marked done);
- the same for a jj project with uncommitted changes, if jj is available in the session. If it is
  not, say so, and show that text by its test;
- the dashboard with the new chip and a "Changed files" row;
- the detail panel's counts;
- Get latest's note;
- Change work area, blocked.

## 5. Report

The handoff's §6, plus:
- the new test failing before and passing after;
- the overflow and squeeze numbers;
- every docs change.

**Not yours:** `docs/src/images/dashboard.png` and the Store screenshots will show old names. I
schedule them at release preparation.
