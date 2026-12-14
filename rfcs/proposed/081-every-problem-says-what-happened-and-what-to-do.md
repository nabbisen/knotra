# RFC-081 - Every problem says what happened, and what to do

| Field | Value |
|---|---|
| Status | Proposed |
| Decided by | (the project owner) |
| Priority | High - D1: Get latest can report "Done" while the user's changes sit in Git's stash, with conflict markers in their files |
| Effort | Medium - one result rule, one name check, seven messages, six texts, tests |
| Target | 0.39.0 |
| Related files | `crates/knotra-vcs/src/vcs/git.rs:1040-1070` (Get latest's stash), `vcs/git.rs`, `vcs/jj.rs`, `vcs/adapter.rs:434-450` (`RecoveryHint::situation`), `crates/knotra-app/src/state/freezer.rs:77` (`freeze_name_is_valid`), `view/overlays/{smart_pull,freezer,context_switch}.rs`, `view/history.rs:605`, `view/add_project_modal.rs:528`, `crates/knotra-ui/src/i18n.rs` |
| Related RFCs | RFC-073 D19/D20 (one word per result, one name per thing), RFC-045 D4 (no "conflict" or "merge" in plain wording), RFC-077 (a conflict shows its way forward), RFC-080 (commands with Copy) |

## Problem

- **P1. "Done", when the user's changes were not put back.** With uncommitted changes and **Get
  anyway**, knotra sets the changes aside (`git stash push`), gets the latest, then puts them back
  (`git stash pop`). If the latest changed the same lines, putting them back stops: the file gets
  Git's conflict markers, and the changes stay in Git's stash. Probed with Git 2.56:
  `merge` succeeds, `stash pop` exits 1, `UU f`, `stash@{0}: knotra-smart-pull`. knotra takes the
  project's result from the `merge` (`git.rs:1066`), so the row says **Done**, and the only word
  about the stash is an English line in History's details.
  **The same holds for Jujutsu** (`jj.rs:498-515`): when files need a choice after the fetch, the
  result is the fetch's, so Done, with "jj detected conflict after fetch" beside it. Two cases of
  one cause: a result that carries a step the user must take is still reported as Done.
- **P2. A release-point name Git refuses is accepted.** `freeze_name_is_valid` allows any
  printable ASCII without spaces. Its own message says "Use letters, numbers, dots, dashes, or
  underscores", which is a narrower rule than the code's. Git then refuses names such as `-x`,
  `.x`, `a..b`, `x.` or `x.lock` ("is not a valid tag name", probed). The user learns this only
  after Save, and projects already tagged are rolled back.
- **P3. Developer text on screen.** Eight places build `RecoveryHint::situation` in English:
  "fetch failed", "stash pop failed — changes remain in stash", "working tree is dirty (3
  uncommitted, 0 untracked)", "switch to 'x' failed", "jj detected conflict after fetch", "rollback
  failed — tag/bookmark 'v1' may still exist on this project". History (`history.rs:605`) and
  Change work area (`context_switch.rs:345`) draw them as they are, on a Japanese screen too.
- **P4. Texts that point at nothing.** "Review the highlighted rows before continuing." (Get
  latest), "Fix highlighted items before saving." and "Try again after fixing the highlighted
  items." (Save release point). Nothing is highlighted; a row carries its result word and sign.
  "We could not undo everything." / "Show details for instructions." keeps saying "Show details"
  after the details are open, and the commands that fix it are hidden until then.
- **P5. A wrong reason.** In Add project, when every project found is already in the workspace,
  the disabled Add says "Choose at least one project.", though nothing can be chosen.
- **P6.** "Keyboard Shortcuts" is the one title in Title Case.

## Design

Every text below is a whole sentence (Task 144's rule), says why in brief, says what to do, names
the button that helps, and holds for Git and Jujutsu. No "conflict" or "merge" (RFC-045 D4).

### D1. A project that needs the user's action is never Done

- **The rule:** when Get latest safely attaches a step the user must take (`RecoveryHint`) to a
  project, that project's result is **Failed** (D19's word), never Done. One place decides it
  (`app/sync.rs:218`, where the result and hint meet), so every case, today's and later ones,
  follows it.
- Its reason sits under the row, in Get latest's result and in History:

| Key | English | Japanese |
|---|---|---|
| `plain.recovery.changes_not_put_back` (Git) | Got the latest, but it changed the same lines as your uncommitted changes. Open Resolve and choose what to keep in each file. A copy of your changes stays in Git's stash. | 最新を取得しましたが、未コミットの変更と同じ行が変更されていました。「解決」を開き、各ファイルで残す内容を選んでください。変更のコピーは Git の stash に残っています。 |
| `plain.recovery.choice_needed_after_update` (Jujutsu) | Got the latest, but some files in this project need your choice. Open Resolve and choose in each one. | 最新を取得しましたが、このプロジェクトには選択が必要なファイルがあります。「解決」を開き、各ファイルで選んでください。 |

- **Why Failed, not Done:** the user asked for a project that is up to date and ready to work in;
  it is not ready until they act. A8's rule holds: the red row is the one to act on. The Jujutsu
  text does not say the update caused the choice, because knotra does not know that.
- knotra never drops the stash. Removing it stays the user's choice.

### D2. A release-point name follows Git's rule, checked as it is typed

- The characters become those the existing message names: letters `A-Z a-z`, digits, `.`, `-`,
  `_`. **This narrows today's code,** which also lets through `/`, `+`, `@` and other printable
  ASCII: the message and the check have disagreed since the field was added. A name with `/`
  (`release/1.0`) is common in Git; see "Decision needed".
- Within them, Git's own rule: not starting with `.` or `-`; not ending with `.` or `.lock`; no
  `..`. Checked in `knotra-vcs` as one pure function, and tested against `git check-ref-format`
  (and `git tag`'s leading-dash refusal) as the oracle over a fixed list of names.
- The field says which rule the name breaks, one sentence at a time:

| Key | English | Japanese |
|---|---|---|
| `plain.release.name_invalid` (unchanged) | Use letters, numbers, dots, dashes, or underscores. | 英数字、ドット、ハイフン、アンダースコアのみ使用できます。 |
| `plain.release.name_edges` | A name can't start with a dot or a dash, or end with a dot. | 名前の先頭にドットやハイフン、末尾にドットは使えません。 |
| `plain.release.name_double_dot` | A name can't contain two dots in a row. | ドットを 2 つ続けて使うことはできません。 |
| `plain.release.name_lock` | A name can't end with ".lock". | 名前の末尾に「.lock」は使えません。 |

### D3. What went wrong, in the user's language

- `knotra-vcs` gains a `RecoverySituation` enum, one variant per case, with `message_key()`, as
  `GitOperation::stopped_message_key` already does. `RecoveryHint` carries it. The English
  `situation` string stays for logs and Copy log; it is never drawn.
- **History entries saved before this** have no situation kind: they show their commands, and no
  English line.

| Case | Key | English | Japanese |
|---|---|---|---|
| Checking the shared source failed (Git, Jujutsu) | `plain.recovery.fetch_failed` | Could not check the shared source for updates. Run the command below to see why. | 共有元の更新を確認できませんでした。下のコマンドを実行すると理由がわかります。 |
| Changes not put back (Git), files need a choice (Jujutsu) | D1's keys | | |
| Change work area refused: uncommitted changes | `plain.recovery.switch_blocked_by_changes` | The work area was not changed, because this project has uncommitted changes. Commit them, or set them aside with the command below, then try again. | このプロジェクトに未コミットの変更があるため、作業エリアは変更されませんでした。変更をコミットするか、下のコマンドで退避してから、もう一度お試しください。 |
| Change work area failed (Git, Jujutsu) | `plain.recovery.switch_failed` | Could not change the work area to "{target}". Run the command below to see why. | 作業エリアを「{target}」に変更できませんでした。下のコマンドを実行すると理由がわかります。 |
| Undoing a release point failed | `plain.recovery.release_point_not_removed` | This release point could not be removed from this project. Run the command below to remove it. | このプロジェクトからリリースポイントを削除できませんでした。下のコマンドを実行して削除してください。 |

### D4. Texts that name what is on screen

| Key | Today | English | Japanese |
|---|---|---|---|
| `plain.get_latest.review_help_rows` | Review the highlighted rows before continuing. | Check the projects marked Failed, then try Get latest safely again. | 「失敗」と表示されたプロジェクトを確認してから、もう一度「安全に最新を取得」をお試しください。 |
| `plain.release.fix_some` | Fix highlighted items before saving. | Fix {n} items before saving. | 保存前に {n} 件修正してください。 |
| `plain.release.outcome_undone_hint` | Nothing was saved. Try again after fixing the highlighted items. | Nothing was saved. Fix the projects marked Failed, then try again. | 何も保存されていません。「失敗」と表示されたプロジェクトを修正してから、もう一度お試しください。 |
| `plain.release.outcome_partial` | We could not undo everything. | Some release points could not be removed. | 一部のリリースポイントを削除できませんでした。 |
| `plain.release.outcome_partial_hint` | Some projects may need manual cleanup. Show details for instructions. | Copy the command under each project marked Rollback failed, and run it in a terminal. | 「ロールバック失敗」と表示された各プロジェクトのコマンドをコピーし、ターミナルで実行してください。 |

- `fix_some` now matches `fix_one` ("Fix 1 item before saving." / 「保存前に 1 件修正してください。」).
- **The command for a project marked Rollback failed is always shown,** with its Copy, without
  Show details: it is the action the sentence asks for.

### D5. Add project says why it cannot add

| Key | English | Japanese |
|---|---|---|
| `plain.add_project.search.all_added` | Every project here is already in this workspace. Choose Back to pick another folder. | ここにあるプロジェクトはすべて、このワークスペースに追加済みです。別のフォルダーを選ぶには「戻る」を押してください。 |

Shown as the disabled Add's reason when every project found is already added. "Choose at least one
project." stays for the case where something could be ticked.

### D6. Sentence case

`shortcut.overlay_title`: "Keyboard Shortcuts" → **"Keyboard shortcuts"**. Japanese unchanged.

## Tests

- **D1:** a real Git repository, as probed: the result is Failed, the reason is D1's sentence in
  both languages, the stash is kept, and the strip counts the project as failed. A guard at the
  one deciding place: a result with a hint is never Done, for Git and Jujutsu.
- **D2:** the pure check against `git check-ref-format` and `git tag` over a fixed list (each rule's
  edge, and names that pass); the field shows the one sentence for each rule broken.
- **D3:** every `RecoveryHint` built in `knotra-vcs` carries a situation kind (a guard, like
  RFC-080's); History and Change work area draw the catalog sentence, never `situation`; an old
  entry without a kind draws no English.
- **D4-D6:** each text rendered on its screen in both languages (a wording rule is checked on
  screen); the Rollback failed command is visible with details closed.
- The catalog tests: every new key in both catalogs; no unused key.

## Out of scope

- What the Resolve sheet says after the user has chosen in every file of D1's case (no Git
  operation is in progress, so RFC-077's "Ready to finish" does not appear). The whole-app review
  part 2 checks it on screen first.
- Git's own stderr, shown under Show details: it is Git's evidence, not knotra's sentence.

## Decision needed

1. D1, with **Failed** as the result of a project that needs the user's action, for Git and
   Jujutsu.
2. D2's characters. **Recommended:** the set the message already names, so the screen and the
   check agree, and a name works the same in every project. **Alternative:** also allow `/`, which
   needs one more rule sentence (no `/` at either end, none doubled) and a changed
   `name_invalid`.
3. D4's always-visible command for Rollback failed.
4. Every text in D1-D6.
