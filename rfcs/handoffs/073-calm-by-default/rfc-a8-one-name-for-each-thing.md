# RFC-073 handoff for the RFC's Amendment A8: one name for each thing

Issued 2026-12-11.

**Where this file lives, decided in writing:** it implements an accepted RFC amendment, so it
lives in RFC-073's handoff folder, beside its stage handoffs.
- **The name says "rfc-a8"** because this folder's own handoff amendments already run A1 to A7.
  This file is not handoff amendment A8.
- **An amendment to this file** is named `rfc-a8-amendment-aN-….md`.

Read, in this order:
1. RFC-073 Amendment A8 (D19–D22, R8–R11) and its addendum of 2026-12-11
   (`rfcs/accepted/073-calm-by-default.md`);
2. Review 355 W6, W8 and W9 (`.git-exclude/reviewed/355-task-142-review.md` §3);
3. Review 350 §2 "Two more" and Review 351 §1 (the two texts that call a project ready to finish a
   conflict);
4. RFC-079's decision line (`rfcs/done/079-…`): the owner chose 「デフォルト」 over 「既定」.

**Start now.** Baseline: `origin/main` (`b188c6c` or later).
- **Four commits**, one per section below, each titled by what it changes. The message must
  describe what the code does. The last two commits did not (Reviews 367 L4 and 370).
- Then the evidence, then one review request.
- **No version change. No CHANGELOG entry:** I word it at release preparation.

**The checkout rules hold:**
- no `git stash`, `git reset`, `commit --amend` or file moves in the shared checkout;
- a pushed commit is never rewritten;
- scratch worktrees at absolute paths, each with its own `CARGO_TARGET_DIR`;
- every gate passes before each push, `cargo deny` with all four checks.

## 0. Enumerate first, by instrument

The lists below are what I found. **They are not complete.** A list someone supplies can be shown
true by checking it, but never complete.

Before writing any code, grep **both catalogs** (`crates/knotra-ui/src/i18n.rs`) and every
`format!` that builds user text in `crates/knotra-app/src` for each replaced word:

| English | Japanese |
|---|---|
| need help (as a result), succeeded, Partial | 成功 (as a result) |
| What happened, Operation log | 実行内容, 操作ログ |
| update source, nowhere to get updates | 更新元, 取得元 |
| — | リスト |
| resolution choice, Choose resolution, fix attempt, fix, fixing (in the resolve flow) | 解決方法を選ぶ, 修正 (in the resolve flow) |
| — | 作業場所 |
| — | 既定 |
| "Check" or "Checking" for anything but checking for updates (D14, kept by D20) | — |

Also grep for a digit or `}` directly before or after 件.

- Paste the table in the report: each key, its old text, and its new text, in both languages.
- Say for each hit whether it changes, and why if it does not. For example, 成功 in "Rollback
  succeeded." / 「ロールバックは成功しました。」 is a sentence, not a per-project result.

## 1. The texts (D19, D20, W8, W9, and the two RFC-077 leftovers)

### Fixed by D19 and D20, exact

D19's and D20's tables are exact. For example:
- `plain.get_latest.summary`'s "{failed} need help" becomes "{failed} failed";
- `plain.activity.succeeded` / `succeeded_count` become "done" / "{n} done", and
  「完了」 / 「{n} 件完了」;
- `history.status_partial` becomes "Some failed";
- `history.title` becomes "History" / 「履歴」;
- `settings.max_logs_label` becomes "History size" / 「履歴の保存件数」;
- the three no-remote texts become "No shared source is set." / 「共有元が設定されていません。」;
- リスト becomes 一覧;
- `dashboard.cause.conflict` becomes "Needs a choice" / 「選択が必要」;
- `dashboard.resolve` and the sheet's title become "Resolve" / 「解決」.

### Stopping the resolve flow

D20 names it "Stop resolving" / 「解決を中断」. Its other texts follow from that name:

| Key | English | Japanese |
|---|---|---|
| `plain.resolve.stop_attempt` | Stop resolving | 解決を中断 |
| `plain.resolve.stop_confirm_title` | Stop resolving? | 解決を中断しますか？ |
| `plain.resolve.stop_confirm_body` | Your edits to these files will be lost, and the project will go back to how it was before. | これらのファイルに加えた編集は失われ、プロジェクトは元の状態に戻ります。 |
| `plain.resolve.stop_confirm_keep` | Keep resolving | 解決を続ける |
| `plain.resolve.stopping` | Stopping… | 中断中… |
| `plain.resolve.stop_unavailable` | This cannot be stopped here. | ここでは中断できません。 |
| `plain.switch.reason_conflict` | Finish resolving before changing work area. | 解決を終えてから作業エリアを変更してください。 |
| `plain.resolve.loading` | Reading files… | ファイルを読み込み中… |

`plain.resolve.loading` is here because of D14: "Check" means only checking for updates.

### W8: the work area has one Japanese name, 作業エリア

| Key | Japanese |
|---|---|
| `dashboard.work_area_unknown` | 作業エリアを確認できません |
| `dashboard.cause.detached_context` | 作業エリアが接続されていません |
| `plain.activity.retry_context_again` | 「作業エリアを変更」をもう一度開いてください。 |

### W9: a Japanese count is the number, one space, then 件

D19's own texts have the space ("6 件完了").
- `plain.release.fix_one` becomes 「保存前に 1 件修正してください。」.
- Check how `selected_suffix` and `hidden_suffix` are joined to their number, by rendering them,
  and make the joined text follow the same rule.
- **A test** rejects any Japanese catalog value with a digit or `}` directly before 件, and checks
  the joined suffix texts.

### 既定 → デフォルト

`plain.get_latest.note_unsaved` becomes 「未保存の作業あり — デフォルトでは更新の確認のみ」. This
follows the owner's RFC-079 choice. "One name for each thing" covers "default" too.

### The two texts that still call a ready-to-finish project a conflict

- **Detail panel** (`detail_panel.rs`, its conflict row). The row's label is the state's name, as
  every other row's is:

  | State | Label | Value |
  |---|---|---|
  | Files still need a choice | "Needs a choice:" / 「選択が必要:」 | "Yes" / 「はい」, as today |
  | Ready to finish (`has_conflict` and `conflict_count == Some(0)`) | "Ready to finish:" / 「完了待ち:」 (new key) | "Yes" / 「はい」 |
  | No operation in progress | "Needs a choice:" | "No" |
  | Detection unavailable | "Needs a choice:" | "Unknown" |

  Use the same condition the dashboard uses for its `ready_to_finish` cause. Do not write a second
  copy of it.
- **Release blocker** (`freezer.rs`, `FreezeBlocker::UnresolvedConflict`). It says the state, as
  the addendum's table gives:
  - Needs a choice: "Needs a choice — resolve it first." The English changes from "Needs your
    choice"; the Japanese is unchanged.
  - Ready to finish: "Ready to finish — finish it in your own Git tool first." /
    「完了待ち — 先にお使いの Git ツールで完了させてください。」 (new key).
  - jj (`conflict_count == None`) stays "Needs a choice", as today.

**Tests:**
- the unused-key test removes every old key;
- one view test per detail-panel state and per blocker state.

## 2. Loading (D21)

As D21 says, exactly.

**Group:**
- "Loading" / 「読み込み中」, placed first;
- `info` tone with a neutral symbol, not the danger sign;
- shown only while it holds a project, and never counted in a chip.

**Row:** "Status not loaded yet" / 「状態を読み込み中です」.

**A project that could not be read** (a read error, a missing folder) stays under Needs help. Show
in the report where the code tells the two apart.

**R9's view test, at three points:**
- at start-up, every project loading;
- part-way;
- done.

Assert the chip counts at each point.

## 3. The glossary and its test (D22)

- **The table** (`docs/src/reference/glossary.md`) gains columns for each term's catalog key and its
  Japanese text. It holds every name in D19 and D20, and D21's Loading.
  - Line 10's "Unknown: Status read failed" goes. RFC-032 R5 forbids that wording.
- **R10's test** reads the glossary. It fails when a term's English or Japanese differs from its
  catalog entry. Show it failing on one changed term.
- **The guide and README:** grep `docs/` and `README.md` for every replaced word in §0's table. At
  least these pages use them:
  - `docs/src/guide/history.md`;
  - `docs/src/guide/dashboard.md`;
  - `docs/src/guide/resolve_conflicts.md`.

  List each change in the report. A behaviour change ships with its guide page.

## 4. No matches, said once (W6, the addendum)

- **The empty block** keeps its sentence only. Remove its Clear filters button, its id
  `ids::empty::clear_filters`, and every inventory that lists it: the Tab-order and danger lists,
  and `squeeze_guard`'s scenes.
- **A11's centring guard** keeps working on the whole block. It measures `ids::empty::block()`,
  not a button.
- **While nothing matches,** the toolbar's Select is **hidden**. The condition is the one that
  shows the empty block: no section at all. Not "every group closed", which keeps its own reason.
- **"No projects match this view."** goes if nothing else uses it. Check the palette's "Select
  visible projects" first.
- **The toolbar's Clear filters** is unchanged.

**Tests:**
- with a filter that matches nothing, Select is absent;
- one Clear filters exists;
- the sentence appears once on screen, in both languages.

Run the squeeze guard's matrix. The toolbar is shorter now, so the pinned numbers may change:
- re-measure them and paste the new numbers;
- **do not edit an expected mode to fit**: a pinned point that changes its mode is a stop and
  report.

## 5. Evidence (R11)

In `.git-exclude/evidence/rfc-073-a8/`, with an `INDEX.md`.

**Live, through `gui-session.sh` only.** Headless only through `app::update` from a reachable
start, with `headless::resize`.

**Settings:**
- A: English, 100 %, Light, 1280 × 720;
- B: Japanese, 150 %, Dark, 1280 × 720.

**Builds:** before = `b188c6c`, after = the last commit.

**Screens, before and after, per setting:**
- the dashboard at start-up (Loading);
- a filter with no matches;
- Get latest's summary and the activity strip after a run with done, failed and skipped rows;
- History, its heading and a "Some failed" run;
- Settings' History size;
- the detail panel of a ready-to-finish project;
- the release blocker for a ready-to-finish project;
- the resolve sheet's Stop and its confirmation.

**Rules:**
- the pointer is off the page before every capture;
- run the strict chunk check by script and paste it;
- for each image, list every path, name and time on screen.

## 6. Report

- **§0's table.**
- **Each new test** failing before its fix and passing after, pasted from a run of the committed
  code, with the command and the commit id.
- **§2:** where a not-yet-read project and an unreadable one part.
- **§3:** every docs and README change.
- **§4:** the re-measured pinned numbers.
- **The evidence**, with its index.
- **Gates**, all of them, pasted, with each crate's counts and the sum (baseline 787).
- **CI's result** once the run has finished, with its id.
- **knotra's state:** status, reflog and `git worktree list`.
