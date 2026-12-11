# Amendment A11 to the footers-and-reasons handoff: centred in both modes

To: `rfcs/handoffs/033-ui-ux-foundation-shell-and-overlay-contracts/footers-and-reasons.md`
(after Amendments A1 to A10). Read Review 369 (`.git-exclude/reviewed/369-rfc-033-a10-review.md`)
first. **Immutable.**

**Start now.** Baseline: `origin/main` (`09b053f` or later). **One commit**, titled by what it
changes. Then one review request. The checkout rules hold:
- no `git stash`, `git reset`, `commit --amend` or file moves in the shared checkout;
- every gate passes before the push, `cargo deny` with all four checks.

## 1. The fix

- **Give the no-matches block its width back, not its height.** It is horizontally centred in the
  full width again, and its height stays its content's (A10 §1).
- **Look at each empty block** (welcome, empty workspace, placeholder, no matches) and say which
  one centres itself and which one relies on the wrapper. One way for all of them is preferred.
- **Keep A10's class guard and pinned points passing unchanged.**

## 2. A guard

In `squeeze_guard.rs`, for every scene that shows an empty block, at every matrix point, in both
modes:
- the block's button is horizontally centred in the list's area, within 0.5 px;
- vertically, in list mode, the block is centred in the list's area, within 0.5 px;
- in scrolling mode, the block lies wholly inside the scrollable's content.

**Show the horizontal check failing on `09b053f`**: the no-matches scene at 1280 × 720 and 100 %.
Paste the output.

## 3. Evidence

Live, through `gui-session.sh` only, after build only:
- `s1-list-mode-no-matches-1280x720.png` again: the same scene as A10's, English and Japanese;
- the welcome block at the same size, in English.

Describe each capture's position from the guard's numbers, not by eye. Keep the pointer off the
page, and run the privacy check as before.

## 4. Report

- The new check failing on `09b053f` and passing after, pasted from the committed code, with the
  command and the commit id.
- §1's answer for each block.
- **Gates**, all of them, pasted, with each crate's counts and the sum (baseline 787).
- **CI's result** once the run has finished, with its id.
- **knotra's state:** status, reflog and `git worktree list`.
