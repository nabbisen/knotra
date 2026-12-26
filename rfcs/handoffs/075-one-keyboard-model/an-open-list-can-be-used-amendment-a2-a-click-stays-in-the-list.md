# Amendment A2 to "An open list can be used": a click stays in the list

**Amends:** `an-open-list-can-be-used.md`. **Baseline:** `origin/main` at `13d5883` or later. **Start now.**

## 1. What happens

The "Light" and "Dark" clicks that did nothing were not lost. In snora's list an item is only as wide as its own
words. The card is as wide as the longest item. A click to the right of "Dark" is on the card, but on no item.

It is worse than nothing. The empty part of the card does not hold the pointer, so **the click reaches the page
under the list**. Measured on `13d5883`, 1280 × 720, English, clicking a grid over each open list:

| Open list | What a click on its empty part did |
|---|---|
| Settings, Theme | opened Zoom, or Refresh automatically |
| Dashboard, Group and Sort | opened or closed the section "All set" |

The welcome screen is not special, and neither is Enter. The same clicks pass in every list, and released versions
use the same list code.

## 2. The rule

**While a list is open, nothing under its card can be pressed, hovered or scrolled through it.** Every item still
works, by mouse and by keyboard.

- Fix it once, in `select_control` (`crates/knotra-ui/src/widget/select.rs`), so that every list has it.
- What worked in a trial: a thin wrapper around the select that passes everything on, and wraps its overlay. Where
  the overlay answers `mouse::Interaction::None` and the pointer is over the overlay's bounds, it answers `Idle`.
  iced then takes the pointer away from the page. With it, the grid above reached no other control, and the keyboard
  tests passed.
- **Do not widen the items here.** An item as wide as the card is snora's to give. Until then a click on the empty
  part does nothing.

## 3. Tests

- For every list (Settings' seven, the welcome screen's Theme, Group, Sort): open it, click a grid over the whole
  card, and allow only that list's own messages. **It fails on today's code for Theme, Group and Sort.**
- The wheel over the empty part does not scroll the page.
- A click outside the card does what it does today.

## 4. Live

Through the session script, on the words of "Dark": Tab to Theme on the welcome screen, Enter, click. Ten times, a
fresh start each time. Then once on the empty part, right of "Dark": nothing changes and the list stays open.

## 5. The CHANGELOG

Add to the entry "the arrow keys reach every choice in a list":

```markdown
A click on the empty part of an open list no longer presses what is under it.
```

## 6. Report

The tests failing before and passing after, the live counts, and the CI run with the jobs that ran.
