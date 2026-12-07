# RFC-077 - A conflict always shows its way forward

| Field | Value |
|---|---|
| Status | Implemented (main: 8be80ae, 2833b5d, 42ec976, bc33b34, 1489cf4, 0bd5ffc; Task 147: e7162d4, 0190bca, 3898039, a0b1641), with Amendment A1 |
| Priority | High - a user doing the right thing reaches a dead end, and the one prominent action left throws their work away (Review 347 W1) |
| Effort | Medium - one status distinction, one end state for the Resolve sheet, one guide page |
| Target | 0.38.0 |
| Decided by | project owner, 2026-12-03 - "Agreed. Proceed." to Review 347 §5's decision 1 (knotra shows how to finish, and does not commit); then "Accepted.", with the texts in D2 and D4 |
| Depends on | Task 146 (Stop runs the right command for each operation, and knotra knows which operation is in progress) |
| Related files | `crates/knotra-vcs/src/vcs/git.rs` (`read_conflict_cli`, `list_conflicted_files`), `crates/knotra-app/src/state/conflict_ops.rs`, `crates/knotra-app/src/app/background/conflict.rs`, `crates/knotra-app/src/view/overlays/conflict.rs`, `crates/knotra-app/src/state/dashboard.rs`, `crates/knotra-ui/src/i18n.rs`, a new `docs/src/guide/resolve_conflicts.md` |
| Related | RFC-026 (the Resolve sheet's contract), RFC-033 item 4 (focus entry), RFC-045 (Jujutsu guidance), RFC-032 (the dashboard's tiers), Review 347 W1 and §5 |

## Summary

When a merge, cherry-pick, revert, rebase or `am` stops on a conflict, knotra lists the files that
need a choice and lets the user mark each one done. After the last one, nothing tells them what is
left. This RFC makes every step of a conflict say what comes next:

- the dashboard tells "a file needs your choice" apart from "ready to finish";
- when nothing is left to choose, the sheet gives the one command that finishes, ready to copy;
- the sheet never opens with the focus on the action that throws the work away;
- what knotra did is shown, not thrown away;
- the guide gains a page on conflicts.

**knotra does not finish the operation itself.** It has never made a commit (§Alternatives).

## Problem

Measured at `9142d5f` (Review 347 W1, §5):

- **P1. The dashboard and the sheet use two different signals.** The dashboard reads git's marker
  files (`git.rs:297-300`), which stay until the operation ends. The sheet lists
  `git diff --diff-filter=U` (`git.rs:1004`), which empties as files are marked done. After the
  last "Mark done", the sheet says "No files need your choice now." while the dashboard still says
  "A resolution choice is needed".
- **P2. The sheet's last state is a dead end.**
  - The instruction "Open each file, choose the final version, then mark it done." stays.
  - The only actions are Close and the red "Stop this fix attempt", which holds the focus
    (`task-138/b/14`).
  - Nothing says the operation still has to be finished.
- **P3. Success is computed, then dropped.** `app/background/conflict.rs:36-54` builds
  `plain.resolve.done`, then returns to the list without showing it. `ConflictPhase::Done`
  carries a `success` flag that every real site sets to `false`.
- **P4. The guide has no page on conflicts.**

## Design

### D1. Two states, from one source

`knotra-vcs` reports, for a Git project:

- **which operations are in progress** (Task 146's function);
- **how many files are still unmerged**, from the same `git diff --diff-filter=U` the sheet lists.
  `ConflictStatus.conflict_count` already exists for this, and is `None` for Git today.

These give two states:

| State | When | Dashboard text (en / ja) |
|---|---|---|
| **Needs a choice** | an operation is in progress, and at least one file is unmerged | "A resolution choice is needed" / 「解決方法を選ぶ必要があります」 (unchanged) |
| **Ready to finish** | an operation is in progress, and no file is unmerged | "Ready to finish" / 「完了待ち」 |

- Both stay in the Needs help group: each waits for the user. The dashboard row's action opens the
  sheet in both states.
- Get latest safely skips both, as it skips "Needs a choice" today.
- **No breaking change to `knotra-vcs`:** `has_conflict` keeps its meaning (an operation is in
  progress), and `conflict_count` becomes `Some(n)` for Git. Its doc comment says both.
- RFC-073's amendment on names (proposed beside this RFC) may rename these texts. If it does,
  that is a catalog edit only.

### D2. When nothing is left to choose, the sheet says how to finish

In the "Ready to finish" state, the sheet shows, in place of the instruction and the empty list:

> Every file is marked done. To finish, run this in your Git tool:
> `git rebase --continue`   [Copy]

- **The command is `git <operation> --continue`** for each of the five: merge, cherry-pick,
  revert, rebase and am. One rule, no special case. `git merge --continue` finishes a merge as
  `git commit` does (probed, git 2.56.1).
- **[Copy]** puts the command on the clipboard, as the changelog's Copy does.
- **More than one operation in progress:** no command. The sheet says "More than one Git operation
  is in progress. Finish or stop them in your own Git tool." (Task 146's reason, extended).
- **Jujutsu:** unchanged. RFC-045's per-file hint already names `jj resolve`, and Jujutsu has no
  operation to finish.

**Texts** (whole sentences, Task 144's rule):

| Key | English | Japanese |
|---|---|---|
| `plain.resolve.ready_to_finish` | Every file is marked done. To finish, run this in your Git tool: | すべてのファイルを完了にしました。操作を完了させるには、お使いの Git ツールで次を実行してください: |
| `plain.resolve.copy_command` | Copy | コピー |
| `plain.resolve.copied` | Copied. | コピーしました。 |
| `dashboard.cause.ready_to_finish` | Ready to finish | 完了待ち |

### D3. The focus never starts on a destructive action

RFC-033 item 4: "focus entry to the first meaningful control".

- In the Resolve sheet, the focus starts on the first file's first action. In "Ready to finish",
  it starts on Copy. With neither, it starts on Close.
- **The same rule for every dialog:** no dialog opens with the focus on an action drawn in the
  danger style. The handoff enumerates every dialog's first focus by instrument, and a test keeps
  the rule.

### D4. What knotra did is shown

- **`ConflictPhase::Done` carries what happened:** stopped, or failed with its result. The `success`
  flag goes. A successful "Mark done" needs no banner: the file leaves the list, and the state
  moves as D1 says.
- **After a successful Stop:** one whole sentence per operation, so each language words it
  naturally:

  | Key | English | Japanese |
  |---|---|---|
  | `plain.resolve.stopped.merge` | Stopped. The project is back where it was before the merge. | 中断しました。マージを始める前の状態に戻りました。 |
  | `plain.resolve.stopped.cherry_pick` | Stopped. The project is back where it was before the cherry-pick. | 中断しました。チェリーピックを始める前の状態に戻りました。 |
  | `plain.resolve.stopped.revert` | Stopped. The project is back where it was before the revert. | 中断しました。リバートを始める前の状態に戻りました。 |
  | `plain.resolve.stopped.rebase` | Stopped. The project is back where it was before the rebase. | 中断しました。リベースを始める前の状態に戻りました。 |
  | `plain.resolve.stopped.am` | Stopped. The project is back where it was before the patches were applied. | 中断しました。パッチを適用する前の状態に戻りました。 |
- **After a failure:** today's "We could not finish that action.", with Show details.

### D5. A guide page

`docs/src/guide/resolve_conflicts.md`, in the guide's plain style:

- what "Needs a choice" and "Ready to finish" mean;
- each step: open, compare, mark done, finish in your Git tool;
- what Stop does, and that it cannot be undone;
- Jujutsu's difference.

`SUMMARY.md` and the dashboard page link to it.

## Alternatives

**knotra finishes the operation itself.** Rejected (Review 347 §5):

- **Safe:** it would be knotra's first commit, written on the user's behalf. It would run their
  hooks, and a rebase or a merge message can open an editor.
- **Robust:** a rebase continues step by step, and may stop again on new conflicts.
- **Clean:** five operations, five finishing paths.
- **Not knotra's to finish:** knotra never starts these operations. The user's own tool did, and
  it is where they finish.

If users ask for it later, it can be its own RFC.

## Requirements

- R1. D1's two states, from one source, with no breaking change to `knotra-vcs`
  (`cargo public-api diff`).
- R2. D2's end state, for each of the five operations, as headless tests; Copy is tested through the
  clipboard task it returns.
- R3. D3's rule, over every dialog, by a test that enumerates them.
- R4. D4: no `success` flag. Each of Stopped and Failed is shown, in both languages.
- R5. D5's page; `mdbook build docs` succeeds.
- R6. Evidence: a live same-script pair, settings A and B, for a rebase fixture under `/tmp`:
  "Needs a choice", then "Ready to finish" with its command, then Stopped. Task 142 §5's privacy
  rules apply.

## Stages

One stage, after Task 146 lands. One handoff, at `rfcs/handoffs/077-…/`.

## Owner decision

Accepted on 2026-12-03 ("Accepted."), with the texts in D2 and D4.

## Amendment A1 (accepted 2026-12-05) - a cherry-pick or revert between its steps

Found in Review 349, probed on git 2.56.1.

**The case.** `git cherry-pick A..B` (or a revert of several commits) stops on a conflict. The
user resolves it in their own tool and commits, as git's own message suggests. Then:

- `CHERRY_PICK_HEAD` is gone, but `.git/sequencer/` remains, with steps still to apply;
- `git status` says "Cherry-pick currently in progress", with `git cherry-pick --continue`;
- knotra sees no marker, so the project shows **All set**.

`git cherry-pick --abort` in this state prints "You seem to have moved HEAD. Not rewinding",
and leaves the user's commit in place. So Stop cannot honestly say "back where it was before".

**The design:**

- **Detection follows git's own status.** Wherever `wt_status_get_state` reports a cherry-pick or
  revert in progress from the sequencer, knotra does too. The handoff cites the source lines.
- **The project is "Ready to finish"** (D1), and the sheet gives `git cherry-pick --continue` or
  `git revert --continue` (D2). Neither rule changes.
- **Stop is disabled, with its reason:**

  | Key | English | Japanese |
  |---|---|---|
  | `plain.resolve.stop_steps_committed` | Some steps are already committed, so knotra cannot undo this safely. Finish or stop it in your own Git tool. | 一部の手順はすでにコミット済みのため、knotra では安全に取り消せません。お使いの Git ツールで完了させるか、止めてください。 |

- **`knotra-vcs` stays additive** (no breaking change): it reports whether the operation is
  stopped at a step or between steps.

**Accepted by the owner on 2026-12-05,** with 「完了させる」 in place of 「仕上げる」. The same word replaces 「仕上げ」 in D1 and D2 (「完了待ち」, 「操作を完了させるには」), so finishing an operation has one name (A8).
