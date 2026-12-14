# RFC-073 A8 follow-up: a run with done projects reads Done

**Where this file lives, decided in writing:** it fixes a defect against RFC-073 D19, so it lives
in RFC-073's handoff folder. It also finishes Task 150's images 04 and 05, which show the defect.

**Start now.** Baseline: `origin/main` (`2a26d56` or later). **One commit**, then four images, one
review request. No version change, no CHANGELOG change, no catalog change.

**The checkout rules hold:** no `git stash`, `git reset`, `commit --amend` or file moves in the
shared checkout. To test against another commit, use a scratch worktree with its own
`CARGO_TARGET_DIR`.

**This handoff is immutable.**

## 1. The defect

D19: a whole run's result, in History, is **Done**, **Some failed**, **Failed**, **Rolled back** or
**Rollback failed**. `summarise_status` (`view/history.rs:763`) gives **Done** only when nothing was
skipped. So the most common Get latest run, where some projects are done and one is skipped (a
project that needs a choice), reads **Skipped** in History, with the info sign. The activity strip
shows the same sign through `aggregate_badge`, beside "Get latest: 5 done, 1 skipped".

Task 150's `en/04-freezer.png` (the strip) and `en/05-history.png` (the entry) both show it, and
the 0.38.0 CHANGELOG states D19's list.

## 2. The fix

`summarise_status`, after the two rollback arms, in this order:

| Done | Failed | Skipped | Result |
|---|---|---|---|
| ≥ 1 | 0 | any | **Done** (success) |
| any | ≥ 1 | at least one done or skipped | **Some failed** (as today) |
| 0 | 0 | ≥ 1 | **Skipped** (as today: nothing was attempted) |
| otherwise | | | **Failed** (as today) |

Only the first row changes. Nothing else maps a whole run to a word or a sign (`aggregate_badge`
and `export_text` call `summarise_status`); **confirm that by grep and say so.**

## 3. Tests, each shown failing first on `2a26d56`

1. `label_en_matches_the_english_catalog_for_every_status_arm` gains the case "done and skipped":
   one done and one skipped project → `history.status_success`.
2. **History, rendered, both languages:** an entry for a Get latest run with five done projects
   and one skipped shows "Done" / 「完了」 and the success sign, and never "Skipped" /
   「スキップ」 beside the operation's name. Check the whole text node, not a fragment.
3. **The strip, both languages:** the same run gives `aggregate_badge` the success tone and the
   all-set symbol.

## 4. Task 150's images 04 and 05, retaken in both languages

Task 150 §3's rules hold (live through `gui-session.sh` only, 1920 × 1080 measured, XDG isolated,
privacy read on screen, chunk check by script). Three changes from that round:

- **One sequence, both languages.** The English and Japanese 04 and 05 showed different states and
  different History. Run exactly the same steps in each language, from a fresh demo scene, and
  write the steps down in the report:
  1. Get latest safely from the toolbar, every choice at its default, start it, close the result;
  2. select `mobile-app` and `shared-ui`, open Save release point, run the ready check: **capture
     04** at the ready check;
  3. save the release point, close the result; Check for updates on the same two projects;
  4. open History: **capture 05**, every entry closed.
- **Click each language's own layout.** In request 379 the Japanese session's footer clicks
  "closed the dialog with no action". The Japanese footer is laid out differently, so a position
  taken from the English layout lands elsewhere: on Cancel, which does exactly that. Find each
  button's position in its own session's screen. No knotra defect has been shown here; if it still
  happens with positions read from the Japanese screen, stop and report with the image.
- **No focus ring from the keyboard** in 04: use the mouse only. If the dialog draws a ring on
  opening with no key pressed, say so.

05 must show the Get latest entry as **Done** / 「完了」. Save to
`.git-exclude/evidence/release-0.38.0/{en,ja}/`, replacing `04-freezer.png` and `05-history.png`.
The other six images and `readme-dashboard.png` stay.

## 5. Gates and report

```
cargo +1.95 fmt --all --check
cargo +1.95 clippy --locked --workspace --all-targets -- -D warnings
cargo +1.95 test -p knotra
cargo +1.95 test -p knotra-ui --features test-support
cargo +1.95 test -p knotra-vcs
git diff --check 2a26d56..HEAD
cargo +1.95 clippy -p knotra --bin knotra -- --force-warn dead_code     # must print no "never used"
cargo +1.95 deny --manifest-path Cargo.toml check
mdbook build docs
```

**Run each line as written**, not a substitute: request 379 ran a `RUSTFLAGS` build for the
dead-code line and `git status` for the diff check. The total is 826 at `2a26d56` (639 + 72 + 115).

Number the report one above the highest number in `.git-exclude/review-request/`. Report:

- the commit, with each test failing on `2a26d56`, then passing;
- the grep of §2;
- the four images: the steps, how 1920 × 1080 was set, and the privacy inspection per image;
- gates, pasted, with each crate's counts and their sum;
- **CI's result once the run has finished, with its id;**
- knotra's status, reflog (pasted) and `git worktree list`.
