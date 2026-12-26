# RFC-075 handoff: an open list can be used

**Rule it restores:** RFC-075's keyboard model: focus is where the person put it. **Baseline:**
`origin/main` at `3d9ded8` or later. **Start now, before any other open handoff.**

## The defect

In every list of choices (Theme, Zoom, Language, Group, Sort and the rest), ↓ never gets past the first
item. Pressing ↓ then Enter always chooses the first.

**The cause.** While a list is open, the focused item has no id that knotra knows. The wrapper that keeps
focus on its control (`crates/knotra-ui/src/widget/keyed.rs`) then finds "nothing focused" at the next
redraw, and puts focus back on the list's button. The next ↓ starts again from the top.

**Why the tests passed.** The `keys()` test helper sends several keys with no redraw between them. Its
comment says a real keyboard does that. It does not.

The code is the same kind in the released versions, so people have this today.

## 1. First: the mouse, on what people have now

A live click on an item was seen to do nothing. In headless tests a click chooses the right item, with a
redraw between press and release and without one, below the button and above it. So the cause is not known,
and it decides whether a fix must be released early.

- In a scratch worktree at tag `0.38.0`, and on `main`: open Settings → Theme and click "Dark". Ten times
  each, through the session script.
- Log in the scratch build what the window receives: pointer position, press, release, and the message
  produced.
- Click again with the script's window-activation steps left out, and with 100 ms between press and
  release. The script may be the cause.
- Check ↓ then Enter on `0.38.0` too.
- **File this result by itself, at once,** before the rest is finished.
  - If a real click fails in `0.38.0`: stop and report. That is a patch release.
  - If the script is the cause: correct the script, say so, and go on.

## 2. The fix

- **While a list is open and no control with an id has focus, the wrapper leaves focus alone.** The page
  tells the wrapper that a list is open, from the two states that already say so
  (`settings_select_open`, `arrange_select_open`).
- When the list closes, by a choice or by Escape, focus is on the list's button, as RFC-075 asks.
- Everything else the wrapper does stays: a control that moved keeps focus, and a control that is gone
  gives it to its neighbour.
- This was tried in a scratch copy: each ↓ moved one item, Enter chose it, focus returned to the button,
  and the app's tests passed.

If a list opens inside a window one day, the same must hold there. Today none does; say so in the comment.

## 3. Tests

- **One key, one redraw.** Every test that presses keys uses that. Remove the batching `keys()` helper from
  both files that have it, with its comment. A test that then fails has found something: report it.
- For **every** list (Language, Theme, Zoom, Refresh, Simultaneous reads, Log size, the watch delay, Group,
  Sort, and Theme on the welcome screen):
  - ↓ reaches each item in turn, ↑ goes back, Home and End go to the ends;
  - Enter chooses the item that has focus, and focus returns to the button;
  - Escape closes the list and changes nothing;
  - a click on each item chooses it, with a redraw between press and release.
- One table of lists drives these tests. A test fails if a list exists that is not in it.
- Prove that the ↓ test fails without the fix.

## 4. Live

Through the session script, separate key presses: Theme on the welcome screen, Zoom in Settings, Group on
the dashboard. One picture each after ↓ ↓, showing the third item focused. Replace the two
`welcome-chose-dark-*` pictures with ones made by a real choice.

## 5. CHANGELOG, under `[Unreleased]`

```markdown
### Fixed — the arrow keys reach every choice in a list

In a list such as Theme, Zoom or Sort, ↓ and ↑ now move through every choice. Before, they never got
past the first one.
```

If §1 finds that clicking was broken too, stop: this text changes.

## 6. Report

§1's own file first. Then the tests by list, the proof of failure, the pictures, and the CI run with the
jobs that ran, macOS included.
