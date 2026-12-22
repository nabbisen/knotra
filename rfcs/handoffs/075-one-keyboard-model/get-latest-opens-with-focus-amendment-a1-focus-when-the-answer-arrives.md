# Amendment A1 to "Get latest opens with focus": focus when the answer arrives

**Amends:** `get-latest-opens-with-focus.md`. **Baseline:** `origin/main` at `567fdac` or later.
**Start now.** One commit for §1, one for §2 and §3 together, then one review request. Commit
messages name "RFC-075". RFC-083 D1 and the handoff's ground rules apply.

**This handoff is immutable.** A correction comes as a further amendment.

## 1. Every window opened by keyboard gets its focus, from any control

**The defect:** press Enter on the selection bar's Get latest safely, or on a row's. The plan opens
with no focus. The palette's path was fixed; the general one was not.

**The cause:**
1. The window opens while the plan is being prepared, a step with no entry. That "no entry" is kept,
   and the page is asked whether the keyboard was in use.
2. The plan is ready before the answer. The entry is now Cancel, but the answer is not known, so
   nothing is focused.
3. The answer arrives, and focuses the entry kept in step 1, which is none.

**The rule:** when the answer is "keyboard", focus goes to the entry the window has **at that
moment**, not the one it had when it opened.
- In `Message::WindowFocusModeResolved`: if the mode was not yet Keyboard and becomes Keyboard,
  focus the top window's current entry.
- `settle_layer_focus` then no longer keeps an entry or focuses it itself. One place does it.
- If the mode is already Keyboard when the answer arrives, nothing moves: the person has pressed Tab
  or an arrow since.
- `Message::KeyboardDispatch` stays, for a result chosen by Enter in a palette opened by a click.

**Tests, failing on the baseline first, through real key presses and the tasks they return:**
- Enter on the selection bar's Get latest safely: focus is on Cancel.
- Enter on a row's Get latest safely, and on the toolbar's: the same.
- **Both orders, each its own test:** the answer before the plan, and the plan before the answer.
  Deliver the messages in a chosen order; do not rely on the order a helper drains them.
- The answer arrives after Tab has moved focus in the window: focus stays where Tab put it.
- **Every control on a page that opens a window,** pressed by Enter: focus is on that window's
  entry. List them by instrument.
- A click with no keyboard use before it: still no focus.

## 2. A comment names something that does not exist

`message.rs`, `PaletteMessage::EntrySubmitted`: it cites `AppState::keyboard_opens_next_window`. The
mechanism is `Message::KeyboardDispatch`. Correct it.

## 3. The session script delivers every key

Evidence depends on it, and three Enter presses were lost in one session.
- In one isolated session, with focus on a control whose press is visible and repeatable, send Enter
  50 times and count the presses that arrive. Do the same for Tab and Space.
- If any is lost, find why and fix the script, then measure again. A blind retry is not a fix: it
  can press twice.
- knotra's key listener sees only keys that no control has used, so count by what the control does,
  not by a log of key events.

The script is not part of the repository; report its change, and commit nothing for it.

## 4. Evidence

Live, by keyboard only, English, 1280 × 720:
- the plan opened from the selection bar, before and after;
- the plan opened from a row, before and after;
- **a plan with a choice in it,** after only: a project with uncommitted changes and a shared source,
  so its row shows "Only check for updates" and "Get anyway".

Name the ringed control in each. The usual privacy check applies.

## 5. Report

- each test failing, then passing;
- the list of controls that open a window;
- §3's counts;
- the test totals before and after, copied from the test output;
- CI's run ids.
