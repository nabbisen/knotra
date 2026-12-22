# RFC-075 handoff: Get latest opens with focus, and Enter works in it

**RFC:** RFC-075, D3 (a window opened from the keyboard puts focus on its entry; a control that
starts a change is never the entry) and its acceptance rule (every control is operable by Enter and
Space). These are defects against rules already accepted. **Baseline:** `origin/main` at `f9bbcd6` or
later. **Start now.** One commit per section, then one review request. Commit messages name
"RFC-075". RFC-083 D1 applies.

**Ground rules:**
- Never change a tracked file in the shared checkout to get a baseline. Use a scratch worktree at the
  baseline commit, with its own `CARGO_TARGET_DIR` outside that worktree.
- The knotra binary runs only through `gui-session.sh`, with any arguments, for any reason.
- Run `record_reference_guard` before pushing.

## 1. Opened from the Command palette by keyboard, the window has no focus

**Seen live:** open the Command palette by keyboard, choose Get latest safely, press Enter. The plan
appears with no ring on any of its controls. The palette button behind it keeps its ring.

**Find the cause first, by instrument, and report it with the message order.** Leads:
- `PaletteMessage::EntryClicked` closes the palette, then sends the command as a separate message. In
  between, no window is open, and `settle_layer_focus` clears `window_focus_mode`.
- The mode is then decided again by asking the page what is focused, just after the palette closed.
- The entry is computed when the window opens. If the plan arrives before the mode is known, the
  mode arrives too late to focus Cancel.

**The rule:** a window opened by a command that was chosen by keyboard counts as opened from the
keyboard, in whatever order the messages arrive. Chosen by mouse, it counts as opened by mouse.

**Every command that opens a window goes this way.** List them by instrument, and test each one.

**Tests, failing first:** through the real messages and the tasks they return. **Never send
`WindowFocusModeResolved` by hand** in these tests: that is why the existing palette test passes.
Cover both orders of the plan and the mode arriving. If the test rig cannot run the returned tasks,
stop and report what it would need.

## 2. The entry is never a disabled control

**The defect:** when a project in the plan needs a choice, `entry_id` names its "Only check for
updates". That choice is already selected, so its button is disabled, and focus goes nowhere.

**The rule:** while the plan is shown, the entry is **Cancel**, whether or not there are choices.
Changing a choice does not move focus.

- Update `entry_id` and its comment, and the tests that name the old entry.
- Replace `entry_is_the_already_selected_and_so_unreachable_disposition_toggle`. It asserts the
  defect. The new test asserts the rule: the plan opens with focus on Cancel, and stays on the
  pressed row after a choice changes.
- **A guard for every window:** in each window and phase that names an entry, Tab can reach that
  entry. If another window fails it, stop and report which.

## 3. Enter presses the focused control

**Seen live:** with focus on "Start getting latest", Enter did nothing, twice. Space worked.

- **First find out whether it is knotra or the session script.** With focus on the same button, press
  the main Enter key and the keypad's Enter, and log the key events knotra receives.
- If knotra is at fault, find the cause, fix it, and test it for a primary button in every window.
- If the script sent something other than Enter, say what, and fix the script so later evidence is
  right.

## 4. Evidence

Live, by keyboard only, before and after, in English at 1280 × 720:
- the plan opened from the palette, with no choice in it;
- the plan opened from the palette, with a choice in it;
- the plan opened from the selection bar.

In each, name the ringed control in the index. The usual privacy check applies.

## 5. Report

- §1's cause and message order, and the list of commands that open a window;
- each test failing on the baseline, then passing;
- §3's key log;
- the tests changed, counted from the diff;
- CI's run ids.
