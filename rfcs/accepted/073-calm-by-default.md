# RFC-073 - Calm by default

| Field | Value |
|---|---|
| Status | Accepted |
| Priority | High - older users meet about twenty controls, four meanings of "check", and developer settings before they meet their projects |
| Effort | Medium - five stages: fewer things shown, hands and eyes, calm Settings, one word per action, your data |
| Target | 0.34.0 (`.git-exclude/reviewed/257-older-users-assessment-and-0.34.0-direction.md` §6, `258`, `259`) |
| Related files | `crates/knotra-app/src/view/{shell,settings,detail_panel,history,command_palette,selection_bar}.rs`, `crates/knotra-app/src/view/dashboard/{mod,toolbar,row,section,empty}.rs`, `crates/knotra-app/src/view/overlays/{freezer,smart_pull}.rs`, `crates/knotra-app/src/{config,state/palette}.rs`, `crates/knotra-ui/src/{i18n,widget/chip,widget/status}.rs`, `docs/src/` |
| Decided by | project owner, 2026-11-03 - "Accepted", with D16's texts; D5: remove "Needs a choice" (recommended); D6: keep the labelled palette in the header (recommended) |
| Related | RFC-071 (type, colour, layout, zoom), RFC-070 (high contrast), RFC-072 (its "your data" half moves here, Review 259 §2), RFC-074 (0.35.0, the flow) |

## Summary

RFC-071 made knotra readable. This RFC makes it **calm**: it shows less at once, uses one word
for one action, and keeps developer settings out of the way. Nothing is taken away. What most
people rarely need moves one step further out of sight.

## Problem

Measured at `df04f4a`. Reviews 257, 258 and 260 have the full findings.

1. **Too much at once.**
   - About twenty controls come before the first project.
   - With **no projects at all**, the dashboard still shows six chips at "0", Group, Sort,
     Search and an unavailable Select (`stage-4/zoom/en-100.png`).
   - "Git" stands under every name, even when every project is Git.
   - The workspace menu shows an unlabelled number (`shell.rs:140-158`: the count of projects
     needing help), and looks like a settings menu.
   - "Needs help" and "Needs a choice" are two chips with the same red symbol and
     overlapping counts.
2. **Status is drawn three ways.**
   - Tone badges on the dashboard;
   - "!" / "✓" in the ready check;
   - "✓ Success" text on History and in results.
3. **Small targets and symbols.**
   - Chips are about 30 px tall, and the header links, group toggles and names about the
     height of their text.
   - The badge symbol is about 10 px.
4. **Settings shows developer controls to everyone**, as typed numbers: "Max concurrent
   reads", "Max operation log entries", "Change detection interval", experimental file
   monitoring. "Some changes take effect on next launch" does not say which. A typed value is
   applied, and saved, on every valid keystroke (Review 259 §1).
5. **One word, four actions:** "Check now", "Check for updates", "Check all projects", "Check
   only", "Check readiness"; and "Refresh", "Refresh dashboard", "Fetch".
   - **In Japanese**, "Refresh" is 「更新」, the same word as "Updates available" (「更新あり」).
   - "Work area" is both 「作業エリア」 and 「作業場所」.
   - "Unsaved work" is both 「作業中の変更」 and 「未保存の作業」.
   - The detail panel speaks Git: "Remote", "Ahead", "Dirty", "Untracked", "Fetch".
6. **knotra keeps the user's project paths and history on disk, and says nowhere what or
   where** (Review 258 §2).
7. **A dead entry:** the command palette's "Toggle theme" is always hidden and does nothing
   (`state/palette.rs:142`).

## Design

### Stage 1 - show less

**D1. No toolbar on an empty dashboard.** With no projects in the workspace, the chips, Group,
Sort, Search and Select are not drawn. "Welcome to knotra" and "Add project folder" stand
alone.

**D2. Group and Sort move into one "Arrange" menu**, beside Search. Opening it shows the two
existing selects, unchanged.

- Chips, Search and Select stay where they are.
- RFC-066's dashboard focus order gains "Arrange" in place of the two selects.

**D3. The project kind shows only when it tells something.** "Git" / "Jujutsu" appears under a
name only when the workspace holds both kinds.

**D4. Workspaces stay out of the way until there are two.**

- **With one workspace,** its name is plain text in the header, not a menu.
- **With two or more,** the menu appears as today, for switching.
- **Creating, renaming and removing workspaces** move to a new **"Workspaces"** section in
  Settings, built from the existing dialogs and texts. The palette's actions stay.
- **The unlabelled count goes** from the workspace name. The "Needs help" chip already says it.

**D5. One chip per meaning.** "Needs a choice" is a kind of "Needs help": every project needing
a choice also needs help. **Proposed: the "Needs a choice" chip goes.** Each row in "Needs
help" still says why ("A resolution choice is needed").

- Owner input 2 offers the alternative, which keeps both chips under clearer names.

**D6. The command palette keeps its label**, with a neutral icon in place of "⌘", a macOS
symbol. Owner input 3 asks whether it belongs in the header at all.

**D7. Remove the dead "Toggle theme"** entry and its catalog key.

### Stage 2 - hands and eyes

**D8. Everything you can press is at least 36 px tall** (`SMALL_BUTTON_HEIGHT`), and 44 px where
the row allows: chips, header links, group toggles, project names, the Arrange menu.

- Text keeps its size. The hit area grows.
- A guard pins it: every pressable widget built by a `knotra-ui` helper has a height of at
  least 36.

**D9. One status sign everywhere.** The ready check, Smart Pull's plan and results, Change work
area's results, and History's entries use RFC-071's `status_badge` in place of "!", "✓", "✗",
"-".

- **Outcomes map exhaustively:** success → `success`, check mark; failure → `danger`, alert;
  skipped → `info`, a minus sign.
- The words beside the badge stay.

**D10. A larger badge symbol:** at least 14 px inside the badge. The badge grows if needed,
never past the text's line height plus 4 px.

### Stage 3 - calm Settings

**D11. Settings shows what people use; the rest is under "Advanced", closed by default.**

| Shown | Under Advanced |
|---|---|
| Language, Theme, Zoom | Simultaneous reads (was "Max concurrent reads") |
| Refresh automatically (D12) | Operation log size |
| Editor, comparison tool | File-system monitoring and its interval |
| Workspaces (D4) | Your data (Stage 5) |

**D12. Choices, not typed numbers.** Each number setting becomes a select.

| Setting | Choices |
|---|---|
| Refresh automatically | Off · Every 30 seconds · Every minute · Every 5 minutes · Every 15 minutes |
| Simultaneous reads | 2 · 4 · 8 · 16 |
| Operation log size | 100 · 200 · 500 · 1000 |
| Change detection interval | 1 · 2 · 5 seconds |

- A saved value that is not a choice loads as the nearest one, like zoom.
- Saving is A7's: at once.
- Nothing can be typed half-way, so no unintended value is ever applied or saved.

**D13. Say which settings need a restart.** Each one that does carries the note "Takes effect
after you restart knotra." under it. The general hint goes.

- The handoff finds which settings these are by reading the code, and reports each one with
  its reason.

### Stage 4 - one word per action

**D14. Each action has one name, in both languages.** "Check" means only "check for updates".

| Action | English | Japanese |
|---|---|---|
| Re-read every project's status (local, quick) | **Refresh** | **再読み込み** |
| Ask the shared source for news, change nothing | **Check for updates** | **更新を確認** |
| Get the news and move forward safely | **Get latest** (already) | **最新を取得** |
| The release ready check | **Ready check** (as a name) | **準備確認** |

The keys this touches are in D16.

**D15. The detail panel speaks knotra's words, not Git's**, matching the dashboard's.

**D16. Texts (owner approval needed).** Changed values only; keys keep their names.

| Key | English, now → proposed | Japanese, now → proposed |
|---|---|---|
| `plain.check_now` | Check now → **Refresh** | 今すぐ確認 → **再読み込み** |
| `shortcut.action_check_now` | Check now → **Refresh** | 今すぐ確認 → **再読み込み** |
| `palette.action.refresh` | Refresh dashboard → **Refresh all projects** | ダッシュボードを更新 → **すべてのプロジェクトを再読み込み** |
| `detail.refresh` | Refresh (same) | 更新 → **再読み込み** |
| `plain.activity.kind_refresh` | Refresh (same) | 更新 → **再読み込み** |
| `status.refreshing` | Refreshing… (same) | 更新中… → **再読み込み中…** |
| `plain.status.checking` (shown while status is re-read: `shell.rs:203`, `dashboard/mod.rs:202`, `dashboard/empty.rs:16`) | Checking… → **Refreshing…** | 確認中… → **再読み込み中…** |
| `plain.activity.retry_refresh_again` | Use Refresh to check again. → **Use Refresh to try again.** | 更新を使ってもう一度確認してください。 → **再読み込みでもう一度お試しください。** |
| `palette.action.check_all` | Check all projects → **Check all projects for updates** | すべてのプロジェクトを確認 → **すべてのプロジェクトの更新を確認** |
| `detail.fetch` | Fetch → **Check for updates** | フェッチ → **更新を確認** |
| `plain.activity.kind_fetch` | Check for updates (same) | 取得 → **更新を確認** |
| `plain.activity.retry_failed_fetches` | Retry failed checks → **Retry failed update checks** | 失敗した取得を再試行 → **失敗した更新確認を再試行** |
| `plain.activity.retrying_fetch` | Retrying failed checks → **Retrying failed update checks** | 失敗した取得を再試行中 → **失敗した更新確認を再試行中** |
| `palette.disabled.no_fetchable_projects` | No projects can be checked right now. → **No projects can be checked for updates right now.** | 今は確認できるプロジェクトがありません。 → **今は更新を確認できるプロジェクトがありません。** |
| `plain.selection.none_fetchable` | None of the selected projects can be checked right now. → **None of the selected projects can be checked for updates right now.** | 選択したプロジェクトは今は確認できません。 → **選択したプロジェクトは今は更新を確認できません。** |
| `plain.get_latest.check_only`, `plain.get_latest.action_check` | Check only → **Only check for updates** | 確認のみ → **更新の確認のみ** |
| `plain.release.check_readiness` | Check readiness → **Run the ready check** | 準備確認 → **準備確認を実行** |
| `plain.release.checking` | Checking… → **Running the ready check…** | 確認中… → **準備確認中…** |
| `plain.activity.kind_smart_pull` | Get latest (same) | 最新版を取得 → **最新を取得** |
| `plain.activity.kind_context_switch` | Change work area (same) | 作業場所を変更 → **作業エリアを変更** |
| `filter.dirty` | Unsaved work (same) | 作業中の変更 → **未保存の作業** |
| `detail.label_vcs` | VCS: → **Kind:** | VCS: → **種類:** |
| `detail.label_remote` | Remote: → **Shared source:** | リモート: → **共有元:** |
| `detail.label_branch` | Branch: → **Work area:** | ブランチ: → **作業エリア:** |
| `detail.label_ahead` | Ahead: → **Local commits:** | 先行: → **ローカルのコミット:** |
| `detail.label_behind` | Behind: → **Updates available:** | 遅れ: → **更新あり:** |
| `detail.label_dirty` | Dirty: → **Unsaved files:** | 未コミット: → **未保存のファイル:** |
| `detail.label_untracked` | Untracked: → **New files:** | 未追跡: → **新しいファイル:** |
| `detail.label_conflict` | Conflict: → **Needs a choice:** | 競合: → **選択が必要:** |

**New keys:**

| Key | English | Japanese |
|---|---|---|
| `dashboard.arrange` (D2) | Arrange | 並べ方 |
| `settings.section.workspaces` (D4) | Workspaces | ワークスペース |
| `settings.section.advanced` (D11) | Advanced | 詳細設定 |
| `settings.refresh_auto_label` (D12) | Refresh automatically | 自動で再読み込み |
| `settings.choice.off` | Off | オフ |
| `settings.choice.every_30s` | Every 30 seconds | 30秒ごと |
| `settings.choice.every_1m` | Every minute | 1分ごと |
| `settings.choice.every_5m` | Every 5 minutes | 5分ごと |
| `settings.choice.every_15m` | Every 15 minutes | 15分ごと |
| `settings.max_concurrent_label` (changed) | Simultaneous reads | 同時に読み込む数 |
| `settings.max_logs_label` (changed) | Operation log size | 操作ログの保持数 |
| `settings.needs_restart` (D13) | Takes effect after you restart knotra. | knotra を再起動すると反映されます。 |
| `plain.selection.all_in_closed_groups` (W3) | Open a group to choose its projects. | グループを開いてプロジェクトを選んでください。 |

- **W3** is shown when projects exist but every one sits in a closed group, in place of "No
  projects match this view."
- **One reuse corrected:** Change work area's list-loading line (`overlays/context_switch.rs:166`) uses `plain.status.checking`, but it is loading, not refreshing. It switches to the existing `detail.loading` ("Loading…" / 「読み込み中…」, value checked by the handoff). No new text.
- **Removed keys:**
  - `filter.conflict`, with D5;
  - `palette.action.toggle_theme`, with D7;
  - `settings.refresh_interval_label` and `settings.restart_hint`, with D12 and D13.

### Stage 5 - your data

**D17. Measure first** (Review 259 §2). For each way of installing (tar.gz, `cargo install`, the
Microsoft Store package), record:

- where knotra's settings, workspaces and history actually live on disk;
- what an uninstall leaves behind.

The Store package needs the owner's Windows machine. The handoff gives a five-minute
checklist.

**D18. Then tell the user.**

- **A "Your data" page in the docs:** what knotra keeps (settings, the list of project
  folders, operation history), where, per platform and installer, and that it never stores
  anything inside a project.
- **"Your data" under Settings → Advanced:** the same facts for this installation, with the
  real folder of each.
- **"Open folder"** appears only where D17 showed it opens the right place.
- The texts for D18 come to the owner as an amendment, after D17. They cannot be written
  before the facts are known.

## Requirements

- R1. D1–D7: each covered by a view test where the codebase has one, and by the captures.
- R2. D8's guard; D9's exhaustive outcome mapping; D10's measured symbol size.
- R3. D11–D13:
  - nearest-choice loading, tested like zoom;
  - the restart list reported, with reasons.
- R4. D16's texts exact, in both catalogs; the unused-key test passes.
- R5. D17's measurements reported before D18 starts.
- R6. Each stage is its own review request, with its own CHANGELOG entries and before/after
  captures under the GUI rules.
- R7. The Store images are retaken in 0.34.0's release prep.

## Out of scope

- The flow changes (Review 257 F1–F3): RFC-074, 0.35.0.
- Removing knotra's data (RFC-072's other half): 0.35.0.
- F6.
- Issue #4.
- Any colour, size or theme rule from RFC-070 or RFC-071.

## Owner inputs

1. **Accept,** with D16's texts. Each line can be changed; tell me which.
2. **D5:**
   - remove "Needs a choice" (recommended);
   - or keep both chips, renamed so they read as different things.
3. **D6:** keep the labelled command palette in the header (recommended, as today), or move it
   to the Settings screen and the shortcut only.
4. **D17:** five minutes on your Windows machine, when stage 5 asks.

## Amendment A8 (accepted 2026-12-03) - one name for each thing

The owner, 2026-12-03, to Review 347 §5's decision 2: "Agreed. Proceed." This amendment writes
it down. **Accepted by the owner on 2026-12-03 ("Accepted."), with the texts below.**

**Implemented** on `main` at `a6a7a64` (2026-12-12), through the handoff and its Amendments A1 to A5
(Reviews 371 to 375).

### Why

D14 gave each **action** one name. Review 347 W5 found the same problem in **states, results
and screens**:

- one failed Get latest is "Needs help", "need help", "failed" and "Partial";
- the history is "History", "What happened" and "Operation log";
- a project with no remote has three wordings;
- knotra's list is both 一覧 and リスト.

The glossary (`docs/src/reference/glossary.md`) was meant to hold these names, and the screens
have drifted from it. It has drifted itself, too: line 10 says Unknown means "Status read failed",
which RFC-032 R5 forbids.

### D19. A project's status and an operation's result never share a word

- **A project's status** keeps RFC-032's groups: **Needs help**, **In progress**, **All set**.
- **An operation's result**, per project, is one of three, everywhere it appears (Get latest's
  rows and summary, the activity strip, History, the ready check, Change work area):

| Result | English | Japanese |
|---|---|---|
| it worked | Done | 完了 |
| it did not | Failed | 失敗 |
| not attempted | Skipped | スキップ |

- **A whole run's result**, in History: **Done**, **Some failed** (「一部失敗」), **Failed**,
  **Rolled back**, **Rollback failed**. Today's "Partial" goes.
- So Get latest's summary reads "6 done. 1 failed. 13 skipped." / 「6 件完了。1 件失敗。13 件スキップ。」,
  and the strip reads "Get latest: 6 done, 1 failed, 13 skipped" / 「最新を取得: 6 件完了、1 件失敗、
  13 件スキップ」.

### D20. One name for each screen and each thing

| Thing | English | Japanese | Replaces |
|---|---|---|---|
| The history screen: tab, heading, guide | History | 履歴 | heading "What happened" / 「実行内容」 |
| Its setting | History size | 履歴の保存件数 | "Operation log size" / 「操作ログの保持数」 |
| A project's remote | Shared source | 共有元 | "update source" / 「更新元」, 「更新の取得元」, "nowhere to get updates from" |
| No remote | No shared source is set. | 共有元が設定されていません。 | the three wordings above |
| knotra's list of projects | the list | 一覧 | 「リスト」 |
| A conflict, as a project's state | Needs a choice | 選択が必要 | "A resolution choice is needed" / 「解決方法を選ぶ必要があります」 |
| Its next state (RFC-077) | Ready to finish | 完了待ち | — |
| The action that opens the sheet, and its title | Resolve | 解決 | "Choose resolution" / 「解決方法を選ぶ」 |
| Stopping it | Stop resolving | 解決を中断 | "Stop this fix attempt" / 「この修正を中断」, "fix attempt" |

D14's rule carries over: "Check" still means only "check for updates", which is why D21 does not
say "checking".

### D21. A project not yet read is not counted as needing help (changes RFC-032 R5)

- **Today:** while knotra starts, every project sits under Needs help, with the red alert sign and
  "Project status is not known yet". RFC-032 R5 put Unknown there; RFC-071 D3 gave that group the
  danger tone.
- **Now:** a project whose status has not been read yet goes in its own group, **Loading** /
  「読み込み中」, first in the list, with a calm sign (`info` tone, a neutral symbol). Its row reads
  "Status not loaded yet" / 「状態を読み込み中です」.
  - The group appears only while it has a project in it.
  - It is not counted in any status chip.
- **A status that could not be read** (a read error, a missing folder) stays under Needs help, as
  today: that does need the user.

### D22. The glossary is the source, and a test keeps it

- `glossary.md`'s table gains a column with each term's catalog key, and holds every name in D19
  and D20.
- **A test** reads the glossary and fails when a term's English text differs from its catalog
  entry. The Japanese text is checked against a second column.
- The guide's pages use the same words. The handoff greps `docs/` and `README.md` for every
  replaced word, and lists each change.

### Requirements for A8

- R8. Every text in D19–D21, exact, in both catalogs. The old keys go (the unused-key test).
- R9. D21's group: a view test at start-up (all loading), part-way, and done. The chips' counts
  are tested.
- R10. D22's test, shown failing on one changed term.
- R11. Before/after captures, settings A and B, of each screen D19–D21 changes, under the GUI
  rules and Task 142 §5's privacy rules.

### A8 addendum (decided by the owner 2026-12-11): one empty result, and the ready-to-finish blocker

Two choices that the handoff needed, both decided by the owner from two options each.

- **No matches, said once** (Review 355 W6):
  - The list says "No projects match the current filter." / 「現在のフィルターに一致するプロジェクトはありません。」,
    **with no button**.
  - The toolbar keeps its own Clear filters. It appears as soon as a filter is typed and does not
    move.
  - While nothing matches, the toolbar's **Select is hidden**: there is nothing to select. Its
    reason, "No projects match this view.", goes with it.
- **Saving a release point is blocked by an unfinished Git operation.** The message gives the
  state's name (D20), why it blocks, and where to act: Resolve on the dashboard opens the sheet
  that shows the files, or the command left to run. Decided by the owner on 2026-12-12; it
  replaces the wording chosen on 2026-12-11, which said neither why nor how.

  | State | English | Japanese |
  |---|---|---|
  | Needs a choice | Needs a choice: some files are not settled. Use Resolve on the dashboard. | 選択が必要：未解決のファイルがあります。ダッシュボードの「解決」で選んでください。 |
  | Ready to finish | Ready to finish: one step is left. Resolve on the dashboard shows how. | 完了待ち：最後の手順が残っています。ダッシュボードの「解決」で確認できます。 |

### A8 addendum (decided by the owner 2026-12-12): "Uncommitted changes", not "Unsaved work"

"Unsaved" reads as "not saved in my editor". A user who has saved every file is then told the wrong
thing, and given the wrong remedy. It also collides with "Save release point". The exact word says
what to do: commit.

This replaces RFC-021's "Unsaved work" for `StatusColor::Dirty`, and D14's texts for `filter.dirty`
and `detail.label_dirty`. "Commit" and "uncommitted" are now allowed in first-level texts; "unsaved"
/ 「未保存」 is not used for a project's state anywhere.

| Where | English | Japanese |
|---|---|---|
| The state's name: filter chip, project status | Uncommitted changes | 未コミットの変更 |
| The count of changed tracked files, beside "New files" | Changed files | 変更したファイル |
| Release blocker, Git | Uncommitted changes: the release point would not include them. Commit them first. | 未コミットの変更があります。このままではリリースポイントに含まれません。先にコミットしてください。 |
| Release blocker, Jujutsu | Uncommitted changes: commit them first. | 未コミットの変更があります。先にコミットしてください。 |
| Get latest safely, a project's note | Has uncommitted changes — only checks for updates by default. | 未コミットの変更あり — デフォルトでは更新の確認のみ |
| Change work area, blocked | Commit or clear uncommitted changes first. | 先に未コミットの変更をコミットするか、片付けてください。 |
| Change work area, caution | This project has uncommitted changes. Review them before changing work area. | このプロジェクトには未コミットの変更があります。作業エリアを変更する前に内容を確認してください。 |

- 「未コミットの変更があります」 is used only where "Uncommitted changes:" opens the blocker. The
  name everywhere else is 「未コミットの変更」 (the owner, 2026-12-12).
- **Jujutsu has its own blocker text** because its release point is a bookmark on the working-copy
  commit (`jj.rs`, `bookmark create -r @`), which does include those changes.

### A8 addendum (2026-12-12): what a release run says about each project

D19 says "everywhere it appears". The release window's result rows were not named there, so this
states it. Every word below is already one of D19's; none is new.

| What happened to the project | English | Japanese | Sign |
|---|---|---|---|
| The release point was saved | Done | 完了 | success, check |
| Saving failed | Failed | 失敗 | danger, alert |
| It was saved, then undone because another project failed | Rolled back | ロールバック済み | info, the skipped symbol |
| It was saved, and undoing it failed | Rollback failed | ロールバック失敗 | danger, alert |

- It replaces "Saved" / 「保存済み」, "Undone" / 「元に戻しました」 and "Needs help" / 「対応が必要」 in
  those rows. The window's title and its sentence below are unchanged.
- **A project whose release point was undone is never shown as saved or done:** not in the window,
  the activity strip, History, the detail panel, or the copied log.
- Rolled back is not red, so the red row is the one to act on.

### A8 addendum (decided by the owner 2026-12-12): one name for saving a release point

The activity strip and History called the operation "Record release point" / 「リリースポイントを記録」,
while its button and window say "Save release point" / 「リリースポイントを保存」. D20 gives each thing
one name. The owner approved making them one (Review 375 §3: "Approved."):

| Where | Before | After |
|---|---|---|
| Activity strip, History entry, detail panel's recent operations | Record release point / リリースポイントを記録 | Save release point / リリースポイントを保存 |

Get latest keeps its short form "Get latest" in those places: D19 chose it, and it is the same verb.
