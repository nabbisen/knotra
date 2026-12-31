# RFC-089 - every screen says what is true now

| Field | Value |
|---|---|
| Status | Accepted |
| Decided by | project owner, 2026-12-30 - D1 to D9 and their texts accepted as proposed |
| Priority | Medium - a few screens say something untrue, unclear, or twice |
| Effort | Small to medium - texts in two languages, and changes to how some lines are drawn; no Git or Jujutsu behaviour changes |
| Target | 0.39.0 |
| Related files | `crates/knotra-ui/src/i18n.rs`, `crates/knotra-app/src/app.rs`, `crates/knotra-app/src/state/palette.rs`, `crates/knotra-app/src/view/{add_project_modal,command_palette,history,selection_bar,shell}.rs`, `crates/knotra-app/src/view/overlays/{changelog,conflict,context_switch,freezer,smart_pull}.rs`, `docs/src/guide/save_release_point.md`, `docs/src/reference/glossary.md`, `docs/src/contributing/ui-ux-handoff.md` |
| Related RFCs | RFC-031 N2 (one text of it changes), RFC-073 (result words and signs), RFC-080 (a command is shown and copied as the same text), RFC-081 (every problem says what happened and what to do), RFC-084 (every screen drawn on demand) |

## Summary

Every screen was drawn in every state a user can meet, in both languages, and read against one
question: can the user tell what happened, why, and what to do next? Most can. This RFC corrects the
ones that cannot. It changes words and how lines are drawn. It adds no feature.

## Problem

- **P1. A stopped search says "No projects found in this folder."** If nothing was found before the
  search stopped, knotra does not say that it stopped, or that some folders could not be read. The
  user believes the whole folder was searched.
- **P2. The workspace menu names the wrong thing.** In Japanese, the current workspace is marked
  「現在の作業エリアです。」, "this is the current work area". A work area is something else in knotra.
- **P3. Change work area does not say what it will do.** Its confirmation reads "svc", "release/v2",
  "Local work area", "No next step needed." When it fails, it says so twice.
- **P4. Some instructions cannot be followed.** Change work area says "Choose where this project
  should go." while the list is still loading. Resolve says "Open each file…" while it is loading,
  working, or has failed, with no file on screen.
- **P5. Some words are for developers.** "Rolled back", "Rollback failed", "saves atomically",
  "Validate the release point again" (the button is "Run the ready check").
- **P6. Some signs and controls are typed characters.** Generate notes uses `☑` and `☐` for its
  project list, so they do not look or behave like knotra's other checkboxes. The palette uses `⚡`,
  `⎇` and `⊞`, which nothing explains. Their shape depends on the fonts installed.
- **P7. Some lines are placed with typed spaces.** When such a line wraps, its second line starts
  further left than its first. History also shows commands with a `$` that is not part of them.
- **P8. A Jujutsu command cannot be copied.** Resolve shows ``Finish with: `jj resolve <path>` ``
  with marks around the command and no Copy, against RFC-080.
- **P9. You cannot see that you are in Settings.** Dashboard and History are marked as the current
  screen. Settings is not.
- **P10. A project's details stay open over History and Settings.** They belong to the dashboard, and
  take a quarter of a screen that is about something else.

## Design

### D1. A search that stopped says so

When nothing was found, the window shows one of these instead of "No projects found in this folder.":

| Why it stopped | English | 日本語 |
|---|---|---|
| The user pressed Stop | Stopped before the search finished. No projects found so far. | 検索の途中で中止しました。それまでにプロジェクトは見つかりませんでした。 |
| The limit | No projects found in the first {n} folders. Choose a smaller folder to search all of it. | 最初の {n} フォルダーでは、プロジェクトが見つかりませんでした。すべてを探すには、より小さいフォルダーを選んでください。 |

Folders that could not be read are listed below it, as they already are when something is found. A
finished search keeps today's text.

### D2. "Current" names what is current

| Where | English | 日本語 |
|---|---|---|
| Workspace menu, the current workspace | This is the current workspace. | 現在のワークスペースです。 |
| Change work area, the current work area | This is the current work area. | 現在の作業エリアです。 (unchanged) |

Each reason starts where the name above it starts, not at the edge of the list.

### D3. Change work area says what it will do, and says a failure once

- **Before:** the confirmation keeps the project, the target and its kind, and then says:
  - *The files in this project's folder will change to match "{target}".*
  - 「このプロジェクトのフォルダーにあるファイルが、「{target}」の内容に変わります。」

  "No next step needed." is no longer shown there. With uncommitted changes, today's caution follows
  the sentence. When the change is not possible, only the reason is shown, as today.
- **After a failure:** the sign stands beside the sentence that says what happened and what to do.
  The title "We could not change the work area." and the target's own line are not shown, because the
  sentence already says both. A result with no such sentence keeps the title and today's hint.
- **After success:** unchanged.

### D4. An instruction is shown only when it can be followed

- Change work area, loading: "Loading…" alone.
- Resolve: "Open each file, choose the final version, then mark it done." only while files are listed.
- Resolve, failed: the text says what to do.

| English | 日本語 |
|---|---|
| We could not finish that action. The reason is in the details. Close this window and open Resolve again to see what is left. | この操作を完了できませんでした。理由は詳細に表示されます。この画面を閉じて、もう一度「解決」を開くと、残りを確認できます。 |

### D5. Plain words for undoing

| Today | English | 日本語 |
|---|---|---|
| Rolled back / ロールバック済み | Undone | 取り消し済み |
| Rollback failed / ロールバック失敗 | Undo failed | 取り消し失敗 |
| Rollback succeeded. / ロールバックは成功しました。 | Every change was undone. | すべての変更を取り消しました。 |
| Rollback failed. / ロールバックは失敗しました。 | Some changes could not be undone. | 一部の変更を取り消せませんでした。 |
| This saves atomically — either all succeed or none do. | Every project gets the release point, or none does. | unchanged |
| Validate the release point again. / リリースポイントをもう一度検証してください。 | Run the ready check again. | もう一度準備確認を実行してください。 |

The words are the same in the release window, History and the result strip. Copy log is unchanged: it
is English for other tools and other people. The guide and the glossary change in the same commit.

### D6. Signs are drawn, and a checkbox is a checkbox

- Generate notes lists its projects with the same checkbox as Add project.
- The dependency warning, the "✓" in the selection bar and the "○" of a waiting project use knotra's
  own signs.
- The palette shows an icon for a project and for a workspace. An action has none: most rows are
  actions, and a sign on every row says nothing. All names start at the same place.

### D7. An indent is layout, and a command is only the command

- No line on screen is placed with typed spaces. A wrapped line starts where its first line starts.
- History shows a command without `$`.
- In the release window, further reasons, notes and details take the full width under the project's
  name, as recovery steps already do.
- Resolve, Jujutsu: "Finish with:" on its line, then the command with Copy, as every other command.

A test reads the view code and fails on a typed indent or a typed sign, so neither comes back.

### D8. Settings is marked as the current screen

The Settings button in the header looks current, in the same way as Dashboard and History, both with
its word and as an icon alone. It stays a Tab stop, and pressing it does what it does today.

### D9. A project's details belong to the dashboard

- Leaving the dashboard closes them. Coming back shows the dashboard without them.
- Choosing a project in the palette from History or Settings goes to the dashboard and opens them.

## Not in this RFC

Seen in the same review, and proposed for 0.40.0. Each is a question of design, not a wrong word:

- **The selection bar at 150 %** takes about 40 % of the window and leaves about one row of the list.
- **A project's details** say "Needs a choice: Yes" low in a list, with no button for it, while
  "Remove from workspace" is the strongest button. The workspace menu has the same strong Remove.
- **Resolve** is a card at the top of an otherwise empty sheet.
- **The palette's chosen row** looks like a second field with focus.
- **The status column** of the dashboard is narrow, so "Changed files: 1" can wrap before its number.
- **Japanese line breaking** is iced's.

**Looked at and kept:** in a dark theme the page behind a dialog becomes lighter, not darker. snora
chooses this on purpose: black over a nearly black page cannot be seen.

## Alternatives

- **Hide the details panel on other screens and show it again on return.** Rejected: coming back
  to the dashboard would open something the user did not just ask for.
- **Keep "Rolled back" because developers know it.** Rejected: the same windows already say "undid all
  changes". Two words for one thing is the confusion.
- **Leave all of it for 0.40.0.** Rejected for D1 to D9: they are small, and P1 and P2 are untrue today.

## Tests

- D1: each stop reason with nothing found, with and without unreadable folders; a finished search.
- D3, D4: each phase of both windows, by the exact sentences shown and not shown.
- D5: the retired words are in no text of either language.
- D6, D7: the guard over the view code, seen failing on one planted case of each kind; a wrapped line
  in History keeps its indent.
- D8, D9: Settings is marked at each header width; the details close on leaving, and the palette opens
  them on the dashboard from History and from Settings.
- The existing guards for small windows, zoom and Japanese text cover every new text.
- The changed screens are drawn again with RFC-084's command and read once in both languages.

## Rollback

Each part can be reverted alone. Nothing saved on disk changes: History files keep their form.

## Amendment A1 (accepted 2026-12-30): one Japanese word for undoing, and a skip that says what happens

**Status:** accepted by the project owner, 2026-12-30.

- **P1.** D5 chose 「取り消し」 for "undo", but the release window's own heading still says
  「元に戻しました」. The same window shows two words for one thing.
- **P2.** Get latest skips a project that needs a choice. The Japanese text says that the skip "can be
  released after resolving", as if the user had to release it. There is nothing to release.

| Where | English (unchanged) | 日本語 today | 日本語 |
|---|---|---|---|
| Release window, everything undone | We stopped and undid all changes. | 処理を停止し、すべての変更を元に戻しました。 | 処理を停止し、すべての変更を取り消しました。 |
| Get latest, a project that needs a choice | Needs a choice — skipped until resolved. | 選択が必要 — 解決後にスキップ解除できます | 選択が必要なため、解決するまでスキップします。 |

「元に戻す」 stays on the button that brings back a project just removed from the list: there it is a
command, not a result.

## Amendment A2 (accepted 2026-12-31): Resolve says what is true now

**Status:** accepted by the project owner, 2026-12-31. Target 0.39.0.

### Problem

- **P1. A failed read looks like success.** If knotra cannot read which files need a choice, Resolve says
  "No files need your choice now." In a Git project in the middle of a rebase it even says "Every file is
  marked done.", with the command to finish. The adapter reports the failure; no screen reads it. For
  Git, the exit code is not looked at either. With Jujutsu older than 0.36, the read always fails.
- **P2. A file with a Japanese name cannot be resolved in a Git project.** Git writes such a name as
  `"\350\263\207…"`. Resolve shows that, the editor cannot open it, and Mark done fails.
- **P3. The list is read once.** knotra keeps it until it closes. After the next step of a rebase in a
  terminal, opening Resolve again shows the files of the step before. RFC-089's own text tells the user to
  "open Resolve again to see what is left".
- **P4. Two texts are not true for Jujutsu.** "Then mark it done": a Jujutsu project has no such button.
  "Finish with:": in Jujutsu, saving the edited file already finishes it, and the command then fails with
  "No conflicts found". It is another way, not the last step.

### D10. The list is read when it is shown

- Opening Resolve always reads the files and the operation in progress.
- While the list is shown, knotra reads it again whenever it has read that project's status. The old list
  stays until the new one is there. The question before stopping, a running action and its result are not
  replaced.
- If nothing changed, nothing is read again and again.

### D11. A failed read says so

- Resolve shows the failure in its own words, then the tool's own message. It shows neither "No files" nor
  "Ready to finish". Stop keeps its own rule: always shown for Git, and a reason when it cannot work.
- A Git run that fails is a failure, not an empty list.

### D12. A file has its real name

- Git is asked for names in the form that needs no quoting. Every name that Git can hold is shown as it is,
  opens in the editor, and can be marked done.
- Mark done means exactly that file. A name with `*`, `[`, a leading `-` or `:` is not a pattern or an
  option.

### D13. Jujutsu has its own words

| Where | English | 日本語 |
|---|---|---|
| Above the files, Jujutsu | Open each file, choose the final version, and save it. | 各ファイルを開き、最終バージョンを選んで保存してください。 |
| Above the command, instead of "Finish with:" | Or run this in a terminal: | または、ターミナルで次を実行: |
| The read failed | knotra could not read which files need your choice. The reason is below. Fix it, then open Resolve again. | 選択が必要なファイルを読み取れませんでした。理由は下のとおりです。対処してから、もう一度「解決」を開いてください。 |
| The read failed, Jujutsu, one more line | Resolve needs Jujutsu 0.36 or later. | 「解決」には Jujutsu 0.36 以降が必要です。 |

Git's texts do not change. The guide's page on Resolve says the same about Jujutsu.

### Alternatives

- **A Refresh button in Resolve.** Rejected: the user would have to know that the list can be old.
- **Read Jujutsu older than 0.36 in the old way.** Rejected: its output mixes the name with a remark, and
  the two cannot be told apart for every name.
- **After 0.39.0.** Rejected: with Jujutsu older than 0.36, P1 would be new in 0.39.0.

### Tests

- Real Git: names in Japanese, with a space, a quote, `[x]`, `*`, and a leading `-` and `:`: listed as
  they are, marked done, and only that file. An unreadable index gives the failure.
- Real Jujutsu, in CI: a file is edited and saved, and it leaves the list without the command.
- The application: opening twice reads twice; a changed list replaces the shown one; the question before
  stopping stays; no repeated reading when nothing changed.
- Each new state drawn in both languages, and at 150 % at the smallest window.
