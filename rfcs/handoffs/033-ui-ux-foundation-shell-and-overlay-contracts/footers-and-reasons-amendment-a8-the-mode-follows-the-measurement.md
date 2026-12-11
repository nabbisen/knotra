# Amendment A8 to the footers-and-reasons handoff: the mode follows the measurement

To: `rfcs/handoffs/033-ui-ux-foundation-shell-and-overlay-contracts/footers-and-reasons-amendment-a7-the-body-scrolls-when-nothing-else-can-give.md`
§3. Answers the dev team's stop, request 232. Read Review 366
(`.git-exclude/reviewed/366-rfc-033-a7-853-stop-review.md`) first. **Immutable.**

## 1. The ruling

- **A7 §3's "853 × 480, the same scene: off" was my guess, not a measurement, and it is wrong.**
  - The full selection-bar scene's fixed parts are 555.2 px tall at 853 px wide, against 428 px
    available. 853 px is still Compact.
  - At 853 × 480 that scene scrolls.
- A7 §2's rules stand unchanged. Only the test's expected values in §3 change.

## 2. The mode test, restated in full

Replaces A7 §3's "Mode" bullet. The size and placement checks in A7 §3 stand.

1. **For every scene and every point** of the guard's matrix, scrolling mode is on **if and only
   if** the fixed parts' measured natural heights plus the list's minimum exceed the available
   body height. The heights are taken by the same probes the widget uses; the available height
   is the window minus the shell bar.

   Assert this on every point. Print each point's numbers when the test fails.
2. **Pinned points**, so that the rule above cannot be satisfied by a probe that is wrong in the
   same way on both sides:

   | Scene | Size | Mode |
   |---|---|---|
   | full selection bar | 533 × 400 (800 × 600, 150 %) | on |
   | full selection bar | 853 × 480 (1280 × 720, 150 %) | on |
   | full selection bar | 1280 × 720 (100 %), both languages | off |
   | selection mode, no selection-bar reasons, no strip | 853 × 480 | off, with the list at least one row tall |

   Find each pinned value by instrument before writing it, and paste the numbers.
   - If any pinned row disagrees with rule 1's measurement, **stop and report**.
   - Do not change the row to fit.
3. **The transition:** one scene, measured at two sizes on either side of its threshold. The
   threshold comes from the numbers. Show the mode changing between them.

## 3. The rest

Unchanged:
- **Rule 4** (keyboard reaches every control by scrolling into view), with its stop if it does
  not;
- **A7 §4's evidence**, at 800 × 600. A7 §4 runs at 800 × 600, where the scene scrolls by both the
  old and the new expectations;
- **one commit, titled by what it changes**, then one review request with A6 §4 and A7 §5's
  items.

Continue from the working tree as it stands.
