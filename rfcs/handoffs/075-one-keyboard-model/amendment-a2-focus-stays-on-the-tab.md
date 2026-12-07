# RFC-075 handoff — Amendment A2: focus stays on the tab

RFC: `rfcs/done/075-one-keyboard-model.md`, Amendment A2. Read it first, then Review 352 §2 F3.

**Start now.** Baseline: `origin/main` (`c01aeec` or later). **One commit,** one review request. No
version change. No CHANGELOG entry: I word it at release preparation.

**The checkout rules hold:** no `git stash`, `git reset`, `commit --amend` or file moves in the
shared checkout; a pushed commit is never rewritten; the commit passes all the gates in §4 before
it is pushed.

**This handoff is immutable.**

## 1. The defect

`view/shell.rs`'s `nav_control` gives the current tab no press action
(`.on_press_maybe((!active).then_some(…))`), so it is not a focus stop. Enter on History makes
History current, focus falls to its neighbour, Refresh, and a second Enter refreshes every project.
The test `enter_on_the_history_tab_switches_the_screen_and_moves_focus_to_its_neighbour` asserts
that as correct.

## 2. The change

**After a tab switches the screen, focus stays on that tab.**

- **Choose the mechanism:** either the current tab stays pressable and pressing it does nothing,
  or snora 0.69's `Control::keeps_focus`. Read snora's source for `keeps_focus` first
  (`snora-0.69.0/src/control.rs`, and `snora-interaction`'s `inert.rs`), and say what it does when
  the control it keeps becomes unpressable. **Pick the one that holds the rule with less code, and
  say why.**
- **The current tab still looks current** (RFC-012 R12): its style does not change.
- **Pressing the current tab does nothing:** no message that changes state, no refresh.
- **Tab order is unchanged.** `tab_sequence_follows_reading_order_and_wraps_both_ways` passes as it
  is.
- **A mouse click** on a tab behaves as today: nothing in RFC-075 D4 c changes.

## 3. Tests (`keyboard_acceptance.rs`, through the real key path)

- **Replace** `enter_on_the_history_tab_switches_the_screen_and_moves_focus_to_its_neighbour`. It
  pins the defect, so it is not kept.
- Tab to History, Enter: the screen is History, and **focus is on History**. Enter again: the
  screen is still History, and no other message was published.
- The same from History back to Dashboard.
- **Show the first new test failing** on `c01aeec`, in a scratch worktree with its own target
  folder. Paste the failure.

## 4. Gates, on Rust 1.95, before the push

```
cargo +1.95 fmt --all --check
cargo +1.95 clippy --workspace --all-targets -- -D warnings
cargo +1.95 test -p knotra
cargo +1.95 test -p knotra-ui --features test-support
cargo +1.95 test -p knotra-vcs
git diff --check
cargo +1.95 clippy -p knotra --bin knotra -- --force-warn dead_code     # must print no "never used"
```

**Run each line as written.** Today's total is 734 (564 + 65 + 105). Paste every `test result`
line, and add them up.

## 5. Evidence

One same-script pair (`gui-session.sh`), settings A (English, 100 %, Light) and B (Japanese,
150 %, Dark): Tab to History, Enter, capture. The question: **where is the focus ring after the
switch?** Before is `c01aeec`, each build in a scratch worktree with its own target folder. Put the
images in `.git-exclude/evidence/rfc-075-a2/`, with an index. The privacy rules of Task 142 §5
apply.

**A pixel claim needs a measurement:** a difference count from decoding both images, not a reading
by eye (Review 352 F1).

## 6. Report

- The mechanism chosen, with snora's source read; the tests, and the first one failing on
  `c01aeec`.
- The evidence, with its index.
- Gates, pasted, with each crate's counts and their sum.
- **CI's result once the run has finished, with its id.**
- knotra's status, reflog (pasted) and `git worktree list`.
