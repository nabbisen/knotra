# RFC-081 handoff Amendment A1: plain words for saved work

Answers request 382 (Review 384). The owner approved the three texts below on 2026-12-15 ("Yes.").
RFC-081's tables now hold them (`rfcs/accepted/081-…md`, "Amended 2026-12-15").

**Start now**, on the fixup you hold uncommitted on `b15f17d`. **This amendment is immutable.**

## 1. In the commit 3 fixup

- **Two texts, both catalogs, character for character:**

| Key | English | Japanese |
|---|---|---|
| `plain.recovery.work_not_restored` | Your saved work could not be restored after getting the latest, because the latest changed the same places. Press Resolve on this project and choose what to keep in each file. Git also keeps a copy of your work, so nothing is lost. | 最新を取得した後、保存した作業を復元できませんでした。最新の変更と同じ箇所が変更されていたためです。このプロジェクトの「解決」を押し、各ファイルで残す内容を選んでください。作業のコピーも Git に残っているため、失われることはありません。 |
| `plain.recovery.work_not_found` | Got the latest, but knotra did not restore your saved work, because it is no longer where knotra saved it. Run the command below to list the copies of work that Git keeps. | 最新を取得しましたが、保存した作業は復元しませんでした。knotra が保存した場所に見つからなかったためです。下のコマンドを実行すると、Git が保持している作業のコピーを一覧できます。 |

- **`WorkNotFound`'s hint gains one command:** `git_command_line(&project.path, &["stash",
  "list"])`. It only reads. Your stash guard's allowed list already has `list`; say so.
- **`WorkNotRestored` keeps no command** (as `git.rs:1143` has it). A `stash pop` there would apply
  the work a second time. Add a test that asserts it has none.
- **The guard:** `first_level_wording_has_no_developer_jargon` collects every violation and fails
  once, listing them sorted by key, so the output does not depend on `HashMap` order. Show it
  failing on the old `work_not_found` text, listing both "pull" and "stash", before the new text
  goes in. The `plain.resolve.stopped.merge` exemption is unchanged. **No new exemption.**
- **Tests:** in both languages, with details closed, each sentence is shown under its project, and
  `work_not_found`'s command is shown with its Copy.

## 2. In commit 4

| Key | English | Japanese |
|---|---|---|
| `plain.release.outcome_partial_hint` | Copy the command under each project it could not be removed from, and run it in a terminal. | 削除できなかった各プロジェクトの下にあるコマンドをコピーし、ターミナルで実行してください。 |

The handoff's table for this key (the "marked Rollback failed" wording) is replaced. It follows the
window's title, "The release point could not be removed from every project.". Show the two
together in commit 4's evidence (image 4).

## 3. Before any further text goes in

Run the guard over **every** text commit 4 adds (D4, D6-D8) as the first step of commit 4. If one
fails, stop and file a request, as you did here.

## 4. Report

In RFC-081's single report: the guard's failure output (§1), the command under `work_not_found`,
and the fixup's own commit id.
