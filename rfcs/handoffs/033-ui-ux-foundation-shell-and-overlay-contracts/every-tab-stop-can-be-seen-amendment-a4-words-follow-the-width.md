# Amendment A4 to "Every Tab stop can be seen": icons or words follow the width

**Amends:** `every-tab-stop-can-be-seen-amendment-a3-the-header-stands-still.md`. **Baseline:** `origin/main` at `7889365`
or later. **Start now.**

A3's rules 1, 2, 3 and 5 are in place and right. Rule 4 was built differently, and two tests cannot catch what they
are for.

## 1. Icons or words

A3 rule 4 said: the band's limits stay where they are, in `WidthMode::from_width`. RFC-071 D10 says: icons only in the
compact band. The header instead shows words whenever at least "…" is left for the name. So the name gives way to the
words:

| Header width | How to get it | Name | Shown |
|---|---|---|---|
| 733 px | 1100 × 720 at 150 % | `Main`, two workspaces | **cut** |
| 696 px | 800 × 600 at 115 % | `customer-projects` | 38 px of it |
| 800 px | 800 × 600 at 100 % | `customer-projects`, two workspaces | cut |

With the band's limit, all three are shown in full.

- **Decide with `WidthMode::from_width(available.width)`:** compact shows icons, the others show icons and words.
  Nothing else decides it. Tried on a copy, at 16 widths from 533 to 1280 px, both languages, three names, refreshing
  and not: no control is squeezed, and the names are cut only below 696 px.
- The words then also stay the same when the name changes.
- If you see a reason to leave a handoff's rule, stop and file it. Do not build the other rule.

## 2. Tests

- **The first frame.** Today's test draws the page at `state.window_width`, the value it is meant to check. With the
  old code that is 1100, and the test passes. Check the values instead: for each zoom step, a new state has 1100 and
  720 divided by the zoom, and the band that goes with that width. Then draw the header at that size, computed in the
  test. **Show that it fails without the change in `state.rs`.**
- **Natural size.** Today a button passes when it is as wide as it is high, so 107 px squeezed to 50 passes. Compare
  with the real width: the icon's 44 px in the compact band, else the width of the button with its words at 3000 px.
  Put Refresh, the palette and Settings back into the width check of `squeeze_guard/tests.rs` in the same way.
- **The name.** At 733 px `Main` is shown in full, and at 696 and 800 px `customer-projects`, one workspace and two.
- **The tooltip.** Hover Refresh at 800 × 600, 150 %, Japanese, two workspaces, while refreshing: the tooltip reads
  "再読み込み中…". Today only the decision is tested, not what is drawn.

## 3. The CHANGELOG

The entry names words that are not on the screen: the button is "Refresh", and the text is "Refreshing…". Replace the
whole entry with:

```markdown
### Fixed — the header keeps its shape while knotra refreshes

In a small window, Settings and the workspace name could shrink while knotra refreshed. They now keep their size.
"Refreshing…" is shown where there is room. Where there is none, point at Refresh to read it.

A long workspace name is shortened only when there is no room for all of it. Point at it to read the whole name.
```

Use "Refreshing…" in the comments of this code too, where they say "Checking…".

## 4. Report

Each new test failing before and passing after, the first-frame one included; the CI run with the jobs that ran. **Any
rule built differently from this text stands at the top of the report.**
