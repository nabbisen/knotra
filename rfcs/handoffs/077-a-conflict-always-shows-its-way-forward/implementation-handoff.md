# RFC-077 handoff — a conflict always shows its way forward

RFC: `rfcs/accepted/077-a-conflict-always-shows-its-way-forward.md`, D1-D5 and Amendment A1. Read
it first, then Review 349.

**Start now.** Baseline: `origin/main` (`4cc00e0` or later). **Six commits,** one review request.
No version change. No CHANGELOG entry: I word it at release preparation.

**This handoff is immutable.**

## Rules for this checkout (Review 349 F3, F4)

- **Never use `git stash`, `git reset`, `commit --amend`, file moves, or a tool that runs
  `git checkout` itself, in the shared checkout.** Tasks 141, 142 and 145 share it.
- **A pushed commit is never rewritten.** Never try a force-push. A defect in a pushed commit is
  fixed by a new commit.
- **Every commit passes all the gates in §8 before it is pushed.** Each commit builds, lints and
  tests clean on its own.
- **A CI fix is pushed only once its cause is confirmed**, from the run's own log or by
  reproducing it.
- Task 145 changes `overlay.rs` and the freezer. If it lands first, rebase your local, unpushed
  work on it. Never hand-merge `Cargo.lock`.

## 1. Commit 1 — A1: the sequencer case (Review 349 F1)

- **Read `sequencer_get_last_command`** and its call in `wt_status_get_state`, git 2.56.1. Cite the
  lines. Say which file it reads and how it tells a cherry-pick from a revert.
- **`detect_operations` follows it:** when the sequencer has a step left and no marker file, it
  reports `CherryPick` or `Revert`, exactly as `git status` does.
- **`knotra-vcs` also says whether the operation is stopped at a step or between steps.** Additive
  only (`cargo public-api diff`, pasted). Name the new item, and say why its shape is the
  cleanest.
- **`GitOperation`'s doc comment** loses its two false sentences and states the rule.
- **Tests, real repositories:** a two-commit cherry-pick, and a two-commit revert, each stopped on
  a conflict, resolved, then committed:
  - git reports it in progress, and so does knotra, as between steps;
  - `stop_in_progress` runs nothing, and fails with its reason;
  - before the commit, at the step, Stop still restores HEAD and the working tree.

## 2. Commit 2 — D1: two states, and a row that updates itself

- `ConflictStatus.conflict_count` is `Some(n)` for Git, from the same `git diff --diff-filter=U`
  the sheet lists. Its doc comment states what `has_conflict` and `conflict_count` mean now.
- **The dashboard:** "A resolution choice is needed" when `n > 0`; "Ready to finish" / 「仕上げ待ち」
  when `n == 0` (`dashboard.cause.ready_to_finish`). Both stay in Needs help, and both rows open
  the sheet. `row.rs:494` is where the cause becomes text.
- **The row updates itself (Review 349 F2):** after Mark done and after Stop, the project's status
  is read again, exactly as Refresh reads it for that one project. No full refresh.
- **Get latest safely** still skips both states (`state/sync.rs:219`, unchanged). Keep a test that
  says so for "Ready to finish".
- **Tests:** each state's row text, both languages; the row after the last Mark done reads "Ready to
  finish" with no Refresh; the row after a successful Stop leaves Needs help.

## 3. Commit 3 — D2 and A1: the sheet says how to finish

- In "Ready to finish", the sheet shows `plain.resolve.ready_to_finish`, then the command
  `git <operation> --continue`, then **Copy** (`Message::CopyToClipboard`, as the changelog does,
  `app.rs:306`). After copying: "Copied." / 「コピーしました。」
- **The command is chosen by one function** over `GitOperation`, with no wildcard arm. The
  instruction "Open each file…" and the empty-list line are not shown in this state.
- **More than one operation:** no command. The reason reads as Task 146's text does.
- **Between steps (A1):** the command is shown, and Stop is disabled with
  `plain.resolve.stop_steps_committed`.
- **Tests:** the command for each of the five operations, as a whole string; the A1 state's
  disabled Stop and its reason; Copy returns the clipboard task with the exact command.

## 4. Commit 4 — D3: no dialog opens on a destructive action

- **Enumerate every dialog and sheet by grep** (`surface(`, and every overlay's first-focus
  function). Paste the list, and give each one's first focus today.
- **The rule:** no dialog's first focus is a control drawn in the danger style. In the Resolve
  sheet, the first focus is the first file's first action; in "Ready to finish", Copy; otherwise
  Close.
- **One test enumerates every dialog** and fails when any opens on a danger control. Show it
  failing on the Resolve sheet as it is today, before your change.

## 5. Commit 5 — D4: what knotra did is shown

- `ConflictPhase::Done` carries the outcome (stopped, or failed with its result). The `success`
  field goes.
- **After a successful Stop:** `plain.resolve.stopped.<operation>`, the five sentences in D4,
  exact. **Never built from `GitOperation`'s `Display`:** that text is English, for logs only.
- **After a failure:** "We could not finish that action.", with Show details, as today.
- A successful Mark done shows no banner: the file leaves the list, and §2's row updates.
- **Tests:** each of the five Stopped sentences in both languages; a failure.

## 6. Commit 6 — D5: the guide

- `docs/src/guide/resolve_conflicts.md`, as D5 lists. Linked from `SUMMARY.md` and
  `docs/src/guide/dashboard.md`.
- **Grep `docs/` and `README.md`** for every sentence about conflicts, "resolution", "fix
  attempt" and "Needs a choice". Paste the hits, and say which this RFC makes false. Correct them
  in this commit.

## 7. Evidence (R6)

A same-script pair (`gui-session.sh`, or Task 146's single-fixture starter), settings A (English,
100 %, Light) and B (Japanese, 150 %, Dark). Fixtures under `/tmp` only, neutral names:

- **a rebase:** "Needs a choice"; after Mark done, "Ready to finish" on the row with no Refresh;
  the sheet's command; after Stop, "Stopped…" and the row has left Needs help;
- **a two-commit cherry-pick between steps (A1):** "Ready to finish", its command, Stop disabled
  with its reason;
- **the Resolve sheet opening:** where the focus is.

The baseline is `4cc00e0`, built in a scratch worktree with its own target folder. Put the images in
`.git-exclude/evidence/rfc-077/`, with an index. The privacy rules of Task 142 §5 apply: the
strict chunk check, and every path, name and time on screen, listed per image.

## 8. Gates, on Rust 1.95, before every push

```
cargo +1.95 fmt --all --check
cargo +1.95 clippy --workspace --all-targets -- -D warnings
cargo +1.95 test -p knotra
cargo +1.95 test -p knotra-ui --features test-support
cargo +1.95 test -p knotra-vcs
git diff --check
cargo +1.95 clippy -p knotra --bin knotra -- --force-warn dead_code     # must print no "never used"
cargo +1.95 deny --manifest-path Cargo.toml check
mdbook build docs
```

**Today's total is 705** (540 + 65 + 100). Paste every `test result` line, and add them up from
those lines.

## 9. Report

- Each commit, with its tests; §1's source citations; the public-API diff; §4's dialog list; §6's
  grep with verdicts.
- The evidence, with its index.
- Gates, pasted, with each crate's counts and their sum.
- **CI's result for each pushed commit, once each run has finished, with its id.**
- knotra's status, reflog (pasted) and `git worktree list`.
