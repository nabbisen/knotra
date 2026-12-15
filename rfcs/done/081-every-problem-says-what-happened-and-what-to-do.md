# RFC-081 - Every problem says what happened, and what to do

| Field | Value |
|---|---|
| Status | Implemented (main: b22ebbf, e459dc4, 012ea4f, b15f17d, 2d9bd02, e7aa98e), with handoff Amendments A1 (2d9bd02), A2 (3b6a428, b6af769, f1001e5), A3 and A4 (aa50050, 12e5dbf, e42826e). Accepted 2026-12-15, with the recommendations and D9 |
| Decided by | The project owner: "Accepted with the recommendations. Make them safe operations." |
| Priority | High - Get latest can report "Done" while the user's files hold Git's conflict markers and their work sits in Git's stash, and then offers no way to resolve it |
| Effort | Medium to large - two result rules, one detection fix, one placement rule, one name check, nine steps, seven texts, tests |
| Target | 0.39.0 |
| Related files | `crates/knotra-vcs/src/vcs/git.rs` (`smart_pull` 954-1070, `detect_conflict` 495-515, `switch_context` 1073-), `vcs/jj.rs` (480-560), `vcs/adapter.rs:434-450`, `crates/knotra-app/src/app/sync.rs:206-226`, `state/dashboard.rs:273-300`, `state/freezer.rs:77`, `view/overlays/{smart_pull,freezer,context_switch}.rs`, `view/history.rs:473-630`, `view/add_project_modal.rs:528`, `crates/knotra-ui/src/i18n.rs` |
| Related RFCs | RFC-073 D19/D20 and handoff Amendment A4 §2 (D3 below changes where a step is shown), RFC-045 D4 (no "conflict" or "merge" in plain wording), RFC-077 (Needs a choice, Resolve), RFC-080 (commands with Copy) |

**Revision 2.** The owner asked that every recommendation be checked against the philosophy.
Checking them in the code found that revision 1's main instruction, "Open Resolve", pointed at a
button that does not appear in its own case. It also found that the title's promise was wider than
the design. What changed: D1 gains the detection fix; D2 and D3 are new; the Git sentence reuses
the plan's own words; five texts are corrected. Every finding is in "Problem", with how it was
checked.

## Problem

- **P1. "Done", with conflict markers in the user's files.** **Get anyway** promises "Will save
  work, get latest, then restore." (`note_save_restore`). knotra saves the work (`git stash push`),
  gets the latest, and restores it (`git stash pop`). If the latest changed the same places,
  restoring stops: the file gets Git's conflict markers, and the work stays in Git's stash.
  Probed with Git 2.56.1: `merge` succeeds, `stash pop` exits 1, `UU f`, `stash@{0}`. knotra takes
  the result from the `merge` (`git.rs:1066`), so the row says **Done**. Jujutsu does the same
  (`jj.rs:498-515`): when files need a choice after the fetch, the result is the fetch's, so Done.
- **P2. And then no way forward.** knotra counts a project as needing a choice only while an
  operation is in progress (`git.rs:501`: `MERGE_HEAD`, a rebase, and so on). A stopped
  `stash pop` leaves none (probed: no marker in `.git`, one file in `git diff --diff-filter=U`).
  So the dashboard shows no **Resolve** for the project (`state/dashboard.rs:285`), and the next
  Get latest does not skip it, though it skips every other project that needs a choice
  (`SmartPullSkipReason::Conflict`).
- **P3. Failed, with nothing to do.** Get latest's result window never draws a project's recovery
  step (`smart_pull.rs` has no `recovery_hint` at all). A project whose history has split from the
  shared source's fails at `git merge --ff-only` with no step. Under Show details, the reason
  knotra shows is Git's first line: "hint: Diverging branches can't be fast-forwarded, you need to
  either:", a sentence cut in half (probed). The fetch-only path (`app/sync.rs:206`) carries no
  step either.
- **P4. Steps hidden, or unattached.** Save release point and Change work area put the step under
  Show details. History lists every step under one "Recovery steps" heading, with no project name
  beside it. Change work area never shows Git's reason at all (`context_switch.rs` draws no
  `stderr`).
- **P5. A release-point name Git refuses is accepted.** `freeze_name_is_valid` lets through any
  printable ASCII without spaces, though the field's message says "Use letters, numbers, dots,
  dashes, or underscores". Git refuses `-x`, `.x`, `a..b`, `x.` and `x.lock` (probed with
  `git tag` and `git check-ref-format`). The user learns this only after Save, and projects
  already tagged are rolled back.
- **P6. Developer text on screen.** `RecoveryHint::situation` is English written for developers
  ("stash pop failed — changes remain in stash", "jj detected conflict after fetch"), drawn as it
  is, on a Japanese screen too (`history.rs:605`, `context_switch.rs:345`).
- **P7. Texts that point at nothing.** Three texts send the user to "highlighted" rows or items,
  but nothing is highlighted. "Show details for instructions." is still shown after the details
  are open. "We could not undo everything." does not say what was left.
- **P8.** Add project says "Choose at least one project." when every project found is already
  added. "Keyboard Shortcuts" is the one title in Title Case.

## Design

Every text is a whole sentence. Each says briefly why, then what to do, and names the button that
helps. A text is true for every tool it can be shown for. It holds whether the details are open or
closed, and it uses the words the rest of knotra already uses for the same thing (D20). It says no
"conflict" or "merge" (RFC-045 D4).

### D1. A project that needs the user's action is never Done, and can always be resolved

- **Result rule.** When a run gives a project a step the user must take (`RecoveryHint`), that
  project's result is **Failed**, never Done. One place decides it, where the result and the step
  meet (`app/sync.rs:218`), so later cases follow it too.
- **Detection rule (Git).** A project needs a choice when an operation is in progress, **or when
  any file is unmerged** (`git diff --diff-filter=U` is not empty). It is decided in one place,
  `ConflictStatus`, so everything that reads `has_conflict` follows it, among them the dashboard's
  Resolve and Get latest's skip. The handoff lists every reader. "Ready to finish" is unchanged, since it still needs an operation.
- Its step:

| Key | English | Japanese |
|---|---|---|
| `plain.recovery.work_not_restored` (Git) | Your saved work could not be restored after getting the latest, because the latest changed the same places. Press Resolve on this project and choose what to keep in each file. Git also keeps a copy of your work, so nothing is lost. | 最新を取得した後、保存した作業を復元できませんでした。最新の変更と同じ箇所が変更されていたためです。このプロジェクトの「解決」を押し、各ファイルで残す内容を選んでください。作業のコピーも Git に残っているため、失われることはありません。 |
| `plain.recovery.choice_needed_after_update` (Jujutsu) | Some files in this project need your choice after getting the latest. Press Resolve on this project and choose in each one. | 最新を取得した後、このプロジェクトには選択が必要なファイルがあります。このプロジェクトの「解決」を押し、各ファイルで選んでください。 |

- **Why Failed:** the plan promised to restore the work, and it did not. The sentence starts with
  what failed, so the row's word and its sentence agree. The Jujutsu sentence says "after", not
  "because": knotra does not know the cause.
- **The stash is never dropped by knotra.** It is the user's only copy.

### D2. Every Failed project carries a step

- **Rule:** every project marked Failed in Get latest safely, Save release point and Change work
  area has a step. A guard test fails when a failure path returns none.
- New steps:

| Case | Key | English | Japanese |
|---|---|---|---|
| History has split (Git: `merge --ff-only` refused, both sides ahead) | `plain.recovery.history_split` | This project and the shared source both have new commits, so knotra left the project unchanged. Combine them in your usual Git tool, then try Get latest safely again. | このプロジェクトと共有元の両方に新しいコミットがあるため、knotra はプロジェクトを変更しませんでした。普段お使いの Git ツールで両方をまとめてから、もう一度「安全に最新を取得」をお試しください。 |
| Any other Get latest failure | `plain.recovery.get_latest_failed` | Could not get the latest for this project. The reason is in the details. | このプロジェクトの最新を取得できませんでした。理由は詳細に表示されます。 |
| Any other Save release point failure | `plain.recovery.release_point_not_saved` | Could not save the release point in this project. The reason is in the details. | このプロジェクトにリリースポイントを保存できませんでした。理由は詳細に表示されます。 |

### D3. A step is always shown under its project; the tool's own message stays in the details

- **In all four places** (Get latest safely's result, Save release point's result, Change work
  area's result, History), a project's step (its sentence and any commands, each with Copy) sits
  directly under that project's row. It is **always shown**, not behind Show details. History's
  separate "Recovery steps" list goes away; each step moves under its own project.
- **The details hold the evidence:** the commands knotra ran and Git's or Jujutsu's own message.
  Change work area gains that message, as the other two windows have it.
- **The reason line skips Git's advice:** it is the first line of the tool's message that does not
  start with `hint:`. In the probe above, that is "fatal: Not possible to fast-forward, aborting."
- **This changes RFC-073 handoff Amendment A4 §2**, which put the command under Show details.
  Calm by default still holds: a step appears only on a row that has already failed, and it is
  the one thing that row asks of the user. What stays hidden is the evidence.

### D4. A release-point name is checked as it is typed

- **Characters:** the ones the field's message already names: letters `A-Z a-z`, digits, `.`, `-`,
  `_`.
- **Within them, Git's rule:** not starting with `.` or `-`; not ending with `.` or `.lock`; no
  `..`. One pure function in `knotra-vcs`, tested against `git check-ref-format` and `git tag` as
  the oracle over a fixed list. **The promise is one-way: knotra never accepts a name Git
  refuses.** (Review 382 said "knotra never disagrees with Git". That was too strong, because Git
  also accepts `/` and `+`; see Decision 2.) The test also runs the names through
  `jj bookmark create` wherever `jj` is installed, and the report states whether it ran.
- The field states the first rule the name breaks:

| Key | English | Japanese |
|---|---|---|
| `plain.release.name_invalid` (unchanged) | Use letters, numbers, dots, dashes, or underscores. | 英数字、ドット、ハイフン、アンダースコアのみ使用できます。 |
| `plain.release.name_edges` | A name can't start with a dot or a dash, or end with a dot. | 名前の先頭にドットやハイフン、末尾にドットは使えません。 |
| `plain.release.name_double_dot` | A name can't contain two dots in a row. | ドットを 2 つ続けて使うことはできません。 |
| `plain.release.name_lock` | A name can't end with ".lock". | 名前の末尾に「.lock」は使えません。 |

### D5. What went wrong, in the user's language

- `knotra-vcs` gains a `RecoverySituation` enum, one variant per case, with `message_key()`, as
  `GitOperation::stopped_message_key` does. `RecoveryHint` carries it. The English `situation`
  stays for Copy log (English by design, RFC-038 A1) and is never drawn.
- History entries saved before this have no situation. They show their commands under the
  project, with no English line.

| Case | Key | English | Japanese |
|---|---|---|---|
| Checking the shared source failed (Git, Jujutsu) | `plain.recovery.fetch_failed` | Could not check the shared source for updates. Check your network connection and your access to the shared source, then try Get latest safely again. | 共有元の更新を確認できませんでした。ネットワーク接続と共有元へのアクセス権を確認してから、もう一度「安全に最新を取得」をお試しください。 |
| Change work area refused: uncommitted changes appeared after the plan (Git) | `plain.recovery.switch_blocked_by_changes` | The work area was not changed, because this project now has uncommitted changes. Commit or clear them, then try again. | このプロジェクトに未コミットの変更があるため、作業エリアは変更されませんでした。変更をコミットするか片付けてから、もう一度お試しください。 |
| Change work area failed (Git, Jujutsu) | `plain.recovery.switch_failed` | Could not change the work area to "{target}". The reason is in the details. | 作業エリアを「{target}」に変更できませんでした。理由は詳細に表示されます。 |
| Undoing a release point failed | `plain.recovery.release_point_not_removed` | This release point could not be removed from this project. Run the command below to remove it. | このプロジェクトからリリースポイントを削除できませんでした。下のコマンドを実行して削除してください。 |

- `switch_blocked_by_changes` uses the plan's own words (`plain.switch.reason_dirty`: "Commit or
  clear uncommitted changes first."). **Its command, `git stash push -m before-switch`, is
  dropped:** it hides the work in a stash without saying how to get it back, and the plan's own
  reason offers no such command.

### D6. Texts that name what is on screen

| Key | Today | English | Japanese |
|---|---|---|---|
| `plain.get_latest.review_help_rows` | Review the highlighted rows before continuing. | Each project marked Failed says what to do below it. | 「失敗」と表示された各プロジェクトの下に、対処方法が表示されています。 |
| `plain.release.fix_some` | Fix highlighted items before saving. | Fix {n} items before saving. | 保存前に {n} 件修正してください。 |
| `plain.release.outcome_undone_hint` | Nothing was saved. Try again after fixing the highlighted items. | Nothing was saved. Fix the projects marked Failed, then try again. | 何も保存されていません。「失敗」と表示されたプロジェクトを修正してから、もう一度お試しください。 |
| `plain.release.outcome_partial` | We could not undo everything. | The release point could not be removed from every project. | 一部のプロジェクトからリリースポイントを削除できませんでした。 |
| `plain.release.outcome_partial_hint` | Some projects may need manual cleanup. Show details for instructions. | Copy the command under each project it could not be removed from, and run it in a terminal. | 削除できなかった各プロジェクトの下にあるコマンドをコピーし、ターミナルで実行してください。 |

- `fix_some` now matches `fix_one` ("Fix 1 item before saving.").
- `review_help_rows` is true because of D2, D3 and their guard.

### D7. Add project says why it cannot add

| Key | English | Japanese |
|---|---|---|
| `plain.add_project.search.all_added` | Every project here is already in this workspace. Choose Back to pick another folder. | ここにあるプロジェクトはすべて、このワークスペースに追加済みです。別のフォルダーを選ぶには「戻る」を押してください。 |

Shown as the disabled Add's reason when every project found is already added. "Choose at least one
project." stays for when something could be ticked.

### D8. Sentence case

`shortcut.overlay_title`: "Keyboard Shortcuts" → **"Keyboard shortcuts"**. Japanese unchanged.

### D9. Safe operations (the owner, at acceptance)

Each rule closes a way a change in this RFC, or the code it touches, could harm the user's work.

- **S1. knotra restores only the work it saved, in this run.**
  - Get anyway reads `refs/stash` before and after `git stash push`.
  - **No new entry** (Git saved nothing: probed, `git stash push` prints "No local changes to save"
    and exits 0) means knotra stops before getting the latest and changes nothing. The project is
    Failed with `get_latest_failed`. Today, restore would pop whatever entry is on top: in the
    probe, it applied **the user's own older stash** and removed it from the list. It is not
    reachable through untracked files, which endringer does not count as dirty, but it is
    reachable whenever Git saves less than endringer counted, or the files change between the check
    and the save.
  - **Restore finds knotra's entry by its commit id** in `git stash list --format=%H` and pops
    exactly that `stash@{n}`. If the entry is gone, knotra restores nothing, keeps the result
    Failed, and shows `work_not_found`:

| Key | English | Japanese |
|---|---|---|
| `plain.recovery.work_not_found` (Git; its command: `git -C <folder> stash list`, which only reads) | Got the latest, but knotra did not restore your saved work, because it is no longer where knotra saved it. Run the command below to list the copies of work that Git keeps. | 最新を取得しましたが、保存した作業は復元しませんでした。knotra が保存した場所に見つからなかったためです。下のコマンドを実行すると、Git が保持している作業のコピーを一覧できます。 |

  - knotra never drops, applies or pops any other entry. It never drops its own entry when the
    restore stops (D1).
- **S2. A choice and an unknown state come before any override.** Get latest checks for "needs a
  choice" and for an unreadable state **before** the user's Get anyway (`state/sync.rs:212` checks
  the override first today). An override never pulls such a project.
  - When the unmerged-file count cannot be read, `ConflictStatus` reports `detection_unavailable`,
    never "no files". Get latest skips the project with the existing "Status is not available —
    skipped.", and the dashboard shows its existing cause.
- **S3. A name is refused before any project is touched.** The D4 check also runs at the start of
  the Save release point operation in `knotra-vcs`, so no caller can tag one project with a name
  the check refuses, then roll back.
- **S4. Classifying a failure only reads.** The split-history check (D2) runs only after
  `merge --ff-only` was refused, uses read-only commands, and falls back to `get_latest_failed` if
  it cannot tell.
- **S5. The result rule changes what is shown and recorded, never what runs next.** It triggers no
  rollback. A retry re-reads every project's state first, so S2 applies.
- **S6. History written by 0.38.0 still loads.** A file saved by 0.38.0 opens unchanged, and the
  tests prove it.

## Tests

- **D1:** a real Git repository, as probed:
  - the result is Failed with D1's sentence;
  - the stash is kept;
  - then the dashboard shows Resolve, Resolve lists the file, and the next Get latest skips the
    project as "Needs a choice";
  - after Mark done the project leaves "Needs a choice".
  - A guard: a result with a step is never Done.
- **D2:** a real split history gives `history_split`. A guard drives every failure path of the
  three operations and asserts a step on each.
- **D3:** in each of the four places, with details closed, the step and its Copy are visible;
  the tool's message is not. The reason line skips `hint:` lines.
- **D4:** the oracle test as in D4; the field shows one sentence per rule.
- **D5:** every `RecoveryHint` carries a situation (a guard, like RFC-080's); no `situation`
  string is drawn; an old History entry draws no English.
- **D9:** each S-rule has a test that fails without it:
  - S1 by a real repository: an older user stash and a save that creates no entry. The user's
    stash is untouched, and nothing changed. A moved entry is found by id; a dropped one gives
    `work_not_found`.
  - S2 with an override set on a project that needs a choice, and on one with an unreadable count.
  - S3 by calling the operation with a refused name: no command runs.
  - S6 with a fixture saved by 0.38.0.
- **D6-D8:** each text rendered on its screen in both languages, with details open and closed
  where both apply. The catalog tests: every key in both catalogs; no unused key.

## Out of scope

- A knotra button that drops the stash, or combines a split history: both stay with the user's own
  Git tool.
- Git's and Jujutsu's own messages: they are evidence, shown as the tool wrote them.

## Decisions (2026-12-15)

The owner accepted every recommendation below and added D9. The one text D9 adds,
`work_not_found`, was approved as written the same day ("Yes. Approved.").

**Amended 2026-12-15 (Review 384, the owner: "Yes."):** `work_not_restored`, `work_not_found` and
`outcome_partial_hint` reworded so first-level text carries no tool term (stash, pull, rollback),
as `first_level_wording_has_no_developer_jargon` requires. The tables above hold the amended
texts.

**Added 2026-12-15 (Review 386, handoff Amendments A3 and A4, the owner: "Yes. Approved."):**
`plain.release.name_fix`: "Fix the release name you entered." / 「入力したリリース名を修正してください。」.
It is the disabled "Run the ready check"'s reason when a name is entered but breaks a D4 rule;
`name_required` stays for an empty name.

1. **D1 and D2:** Failed for a project that needs the user's action; Git's unmerged files count as
   needing a choice; every Failed project carries a step.
2. **D4's characters.** **Recommended:** the set the field's message already names. Every name
   knotra accepts works in Git, the screen and the check agree, and one sentence states the rule.
   The cost: names Git allows but this set does not, such as `release/1.0` or `v1.0.0+build`, are
   refused (knotra accepts them today). **Alternative:** Git's whole rule. That needs about six
   more sentences, for `/` placement, `@{`, `~^:?*[\` and the rest, and a new `name_invalid`.
3. **D3:** steps always shown under their project in all four places, which changes A4 §2.
4. **D5:** dropping the stash command from the Change work area's refusal.
5. Every text in D1-D8.
