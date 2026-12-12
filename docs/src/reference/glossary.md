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

| Generic | Git | jj |
|---|---|---|
| Work area | Branch | Change-ID + bookmark |
| Release point | Tag | Bookmark |
| Change work area | `git switch` | `jj edit` |
| Check for updates | `git fetch --prune` | `jj git fetch` |
