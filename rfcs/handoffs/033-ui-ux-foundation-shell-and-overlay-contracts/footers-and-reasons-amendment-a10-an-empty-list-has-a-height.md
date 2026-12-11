# Amendment A10 to the footers-and-reasons handoff: an empty list has a height

To: `rfcs/handoffs/033-ui-ux-foundation-shell-and-overlay-contracts/footers-and-reasons.md`
(after Amendments A1 to A9). Read Review 368 (`.git-exclude/reviewed/368-rfc-033-a9-review.md`)
first. **Immutable.**

**Start now.** Baseline: `origin/main` (`0fbec93` or later). **One commit**, titled by what it
changes. Then the evidence, then one review request. The checkout rules hold:
- no `git stash`, `git reset`, `commit --amend` or file moves in the shared checkout;
- every gate passes before the push, `cargo deny` with all four checks.

## 1. The empty block's minimum is its natural height (N1)

**The rule.** When the list shows an empty block (welcome, empty workspace, or no matches), the
list's minimum is the height the block's content needs: its text and its button, with its own
padding. It is never the height it is offered.

- **Fix it at the piece**, so that production and the guard measure the same right thing. For
  example, the block's `list_min` probe is built at `Shrink` height, and the centring is done by
  the slot that holds it.
- Say what you changed and why it now measures as content.
- **What users see must not change:** in list mode, the block stays centred in the list's area,
  as today.

**A guard for the class**, in `squeeze_guard.rs`: at every matrix point, no measured piece may be
as tall as the space it was measured in (within 0.5 px).
- This covers every probe in `measure_scroll_decision`.
- A piece that fills its probe window was measured wrong. Print the piece's name when it fails.

**Pinned points, added**, each found by instrument first:

| Scene | Window | Mode |
|---|---|---|
| Filter with no matches, no selection mode | 1280 × 720 at 100 %, both languages | off |
| The same, in selection mode, with the selected project hidden | 1280 × 720 at 100 % | off |
| Filter with no matches | 800 × 600 at 150 % | whatever the numbers say; paste them |

**Show the class guard and the first two pinned points failing on `0fbec93`**, then passing.

## 2. A mode change during typing, crossed for real (N2)

- **Choose the sequence from the numbers.** Using the guard's own measurement, find a scene and
  a window from the matrix (Japanese, 150 %, preferred) where typing a filter one key at a time
  takes the page from list mode to scrolling mode.
  - Paste the numbers for each prefix typed.
  - If no matrix point crosses after §1's fix, say so with the numbers, and skip the live run.
- **Live, through `gui-session.sh` only:** type that sequence one key at a time. Capture before
  the first key, just after the key that changes the mode, and after the last.
- **Report:**
  - whether focus stayed in the field;
  - whether every typed character is there, in order;
  - whether the list's place and the selection bar ended up where the numbers say.
- If focus or text is lost, **stop and report**.
- Move the pointer off the page before every capture (N3).

## 3. Report

- **Each new assertion** failing on `0fbec93` and passing after, pasted from a run of the
  committed code, with the command and the commit id.
- **The pinned points and the transition**, re-pasted from that run.
- **§1:** what changed and why the block now measures as content.
- **§2:**
  - the per-prefix numbers;
  - the three captures with their key sequence;
  - the three answers.
- **Gates**, all of them, pasted, with each crate's counts and the sum (baseline 785).
- **CI's result** once the run has finished, with its id.
- **knotra's state:** status, reflog and `git worktree list`.
