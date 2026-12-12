# Glossary & Status Vocabulary

| Term | Meaning |
|---|---|
| **All set** | Local and remote identical; working tree clean |
| **Updates available** | Remote has commits not yet pulled |
| **Local commits** | Local has commits not yet pushed |
| **Uncommitted changes** | Changed or new files that are not committed yet |
| **Changed files** | Modified or staged tracked files |
| **Needs a choice** | Merge/rebase/cherry-pick/revert/am conflict, with at least one file still unmerged |
| **Ready to finish** | Same conflict, every file now marked done — one command away, in your own Git tool |
| **Unknown** | Status read failed |
| **Skipped** | Skipped for the current bulk operation |
| **Rolled back** | Partial failure; previously applied changes undone |
| **Rollback failed** | Partial failure; rollback also failed — manual action needed |

| Generic | Git | jj |
|---|---|---|
| Work area | Branch | Change-ID + bookmark |
| Release point | Tag | Bookmark |
| Change work area | `git switch` | `jj edit` |
| Check for updates | `git fetch --prune` | `jj git fetch` |
