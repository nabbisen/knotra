# Glossary & Status Vocabulary

| Term | Meaning | Catalog key | 日本語 |
|---|---|---|---|
| **Loading** | A project whose status has not been read yet; never counted in a status chip | `tier.loading` | 読み込み中 |
| **Status not loaded yet** | A Loading row's own status text | `dashboard.loading_row` | 状態を読み込み中です |
| **All set** | Local and remote identical; working tree clean | `filter.all_set` | 問題なし |
| **Updates available** | Remote has commits not yet pulled | `filter.behind` | 更新あり |
| **Local commits** | Local has commits not yet pushed | `filter.ahead` | ローカルのコミット |
| **Uncommitted changes** | Changed or new files that are not committed yet | `filter.dirty` | 未コミットの変更 |
| **Changed files** | Modified or staged tracked files | `dashboard.progress.uncommitted` | 変更したファイル |
| **Needs a choice** | Merge/rebase/cherry-pick/revert/am conflict, with at least one file still unmerged | `dashboard.cause.conflict` | 選択が必要 |
| **Ready to finish** | Same conflict, every file now marked done — one command away, in your own Git tool | `dashboard.cause.ready_to_finish` | 完了待ち |
| **Skipped** | Skipped for the current bulk operation | `history.status_skipped` | スキップ |
| **Rolled back** | Partial failure; previously applied changes undone | `history.rollback_note` | ロールバック済み |
| **Rollback failed** | Partial failure; rollback also failed — manual action needed | `history.status_rollback_failed` | ロールバック失敗 |
| **Needs help** | At least one project needs a choice, has an unreadable status, or a missing folder | `tier.needs_attention` | 対応が必要 |
| **In progress** | Local and remote differ, or there are local or incoming changes still to apply | `tier.active` | 作業中 |
| **Done** | Every project in a bulk run succeeded | `history.status_success` | 完了 |
| **Failed** | Every project in a bulk run failed | `history.status_failed` | 失敗 |
| **Some failed** | At least one project in a bulk run failed, at least one did not | `history.status_partial` | 一部失敗 |
| **History** | The record of past bulk operations | `history.title` | 履歴 |
| **History size** | How many History entries are kept before the oldest is dropped | `settings.max_logs_label` | 履歴の保存件数 |
| **Shared source** | The project's configured remote | `detail.label_remote` | 共有元 |
| **No shared source is set.** | A project with nowhere configured to pull from or push to | `plain.get_latest.note_no_upstream` | 共有元が設定されていません。 |
| **the list** | A plural screen's own rows (the project list, the history list) — not a status term of its own, so it has no catalog key | — | 一覧 |
| **Resolve** | Opens the sheet to work through a conflict's unmerged files | `dashboard.resolve` | 解決 |
| **Stop resolving** | Abandons an in-progress resolve, discarding its own edits | `plain.resolve.stop_attempt` | 解決を中断 |

| Generic | Git | jj |
|---|---|---|
| Work area | Branch | Change-ID + bookmark |
| Release point | Tag | Bookmark |
| Change work area | `git switch` | `jj edit` |
| Check for updates | `git fetch --prune` | `jj git fetch` |
