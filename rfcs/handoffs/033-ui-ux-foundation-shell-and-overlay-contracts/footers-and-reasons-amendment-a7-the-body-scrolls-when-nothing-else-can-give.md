# Amendment A7 to the footers-and-reasons handoff: when nothing else can give, the body scrolls

To: `rfcs/handoffs/033-ui-ux-foundation-shell-and-overlay-contracts/footers-and-reasons-amendment-a6-nothing-squeezed.md`
§2. Answers the dev team's stop, request 231. Read Review 365
(`.git-exclude/reviewed/365-rfc-033-a6-floor-stop-review.md`) first. **Immutable.**

## 1. The ruling

- **A6's rule could not be met at the floor, and that is my error.** At 800 × 600 and 150 %
  (533 × 400 logical), the dashboard's fixed parts alone are taller than the window:
  - the shell bar;
  - the title and toolbar;
  - the selection bar with every reason;
  - the strip with its reason.

  No order of them fits.
- **The dev team declined to drop reasons, reorder, or loosen the guard, rightly.** Each would
  hide something or move the squeeze elsewhere.
- **No text changes. No reason is removed. No control changes size.**

## 2. The rule, restated in full

Replaces A6 §2's rule. Every other part of A6 §2 stands: the cause, the flattened layout, the
guard and its scenes.

1. **A control is never drawn smaller than its natural size.**
2. **When room runs short, the scrollable area gives way first:** the project list (or a
   dialog's body) shrinks, down to the height of **one project row**. In the empty state, it
   shrinks down to its own natural height.
3. **When the fixed parts plus that minimum still do not fit**, everything below the shell bar
   scrolls **as one**: the page title, banner, toolbar, list, selection bar and strip.
   - The shell bar (workspace, tabs, Refresh, palette, Settings) stays fixed.
   - In this mode the list is laid out at its natural height inside the one scrollable. Never
     nest a second vertical scrollable.
4. **Keyboard:** moving focus to a control scrolls it into view. snora 0.69 does this at redraw
   (its RFC-147, `snora_interaction::into_view`).
   - Confirm that it reaches knotra's new scrollable.
   - If it does not, stop and report. Do not build knotra's own scroll-into-view.
5. **Mode switching:** the same layout decides at every size. A window resized taller leaves the
   scrolling mode, and the list fills again.

The no-matches empty state is covered by the same rule. Its centred block keeps its natural
size, and the body scrolls if it must.

## 3. The guard, restated

`no_control_is_drawn_smaller_than_its_natural_size` keeps its scenes and its matrix. For each
control still present:

- **Size:** natural width and height, within 0.5 px. Unchanged.
- **Placement:**
  - when the body does not scroll: wholly inside the window, as before;
  - when it scrolls: wholly inside the scrollable's **content** bounds, and wholly inside the
    window's width.
- **Mode:** a second test asserts that the scrolling mode is on **only** where rule 3 says.
  - 533 × 400 with the full selection-bar scene: on;
  - 853 × 480 with the same scene: off, the list keeping at least one row;
  - 1280 × 720 in both languages: off.

Show the first test failing on `6a0abdf` at the floor, then passing. Paste the output.

## 4. Evidence, in addition to A6 §3

Through `gui-session.sh` only, `--backend wayland` (keys), Japanese, 150 %, **800 × 600**,
after build only:

1. the full selection-bar scene at the top of the page;
2. after pressing Tab until focus reaches the strip's 詳細: the page scrolled, with 詳細 visible
   and focused.

If (2) does not scroll, that is rule 4's stop.

## 5. Report

As A6 §4, plus:
- the scrolling-mode test;
- the two captures above, each with its key sequence;
- one sentence per rule in §2, saying where the code does it.
