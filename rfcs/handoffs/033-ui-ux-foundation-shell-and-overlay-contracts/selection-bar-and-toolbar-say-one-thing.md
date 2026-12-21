# RFC-033 handoff: the selection bar and the toolbar say one thing at a time

**RFC:** RFC-033, Amendment A2 (at the end of the RFC). Read it, and the rules R1–R3 of
`footers-and-reasons.md`, first. **Start now:** the owner accepted Amendment A2 on 2026-12-21. Commit
messages name "RFC-033 A2". RFC-083 D1 applies: file as soon as the work is pushed, with the run
ids. The ground rules of the RFC-082 and RFC-083 handoffs hold: run `record_reference_guard`
before pushing a change in its scope, keep the scratch `CARGO_TARGET_DIR` outside the worktree, and
stage files by name.

## 1. The bar's first line (D1)

In `view/selection_bar.rs`:
- **With no shown project selected and some hidden,** the first line is the hidden-count line, and
  "No projects selected" is not drawn.
- **The hidden line is no longer drawn a second time** below in that case.
- **Test, through `app::update`:** tick one project, then filter it out. The bar's text contains the
  hidden line and not `plain.selection.none`, in both languages.

## 2. Each action's reason under that action (D2, D3)

- **The shared reason (busy, or choose at least one) is unchanged:** once, under the first line.
- **Each action-specific reason** is drawn under its own button, in that button's column, as the
  plain text of its key (`plain.selection.none_fetchable`, `plain.disabled.no_upstream`,
  `plain.selection.choose_one_work_area`), with no action-name prefix.
- **Do this for both layouts:**
  - the four-wide row at standard and wide width;
  - the two-by-two grid at compact width.
- **The buttons keep `Alignment::Start`,** so they share a top edge.
- **Update the module doc** to name RFC-033 A2 as replacing RFC-035 R14's single slot.

**Tests, headless, through the shared harness:**
- **Reach the state with all three reasons**: several projects selected, none of them checkable,
  none with a shared source.
- **Check, in both languages, at 100 % and 150 %, at 1280 × 720 and at the 800 × 600 minimum:**
  - the four buttons' top edges agree to within 1 px;
  - every control lies wholly inside the window;
  - the reasons below the actions are as tall as the tallest one, to within 1 px, not the sum.
- **Show that last test failing on the baseline.**
- **Paste the bar's height, before and after, for each case.** If any case is not lower than its
  baseline, stop and report it before going on: D3's purpose is a shorter bar.

## 3. The toolbar (D4, D5)

In `view/dashboard/toolbar.rs`:
- **`select_button_visible`** also returns false while `state.selection_mode` is on.
- **`get_latest_button_visible`** also returns false while the filter matches nothing. Use the same
  condition `select_button_visible` uses, through one shared predicate, so the two cannot
  disagree.
- **`view.rs`' `reserved` list** reads these same predicates already. Confirm that it still does.
- **Focus (D4):**
  - after `SelectionMessage::ModeEntered`, focus is on the first shown project's checkbox
    (`ids::row::checkbox`);
  - whenever selection mode ends (Exit selection, `Esc`, or anything else that clears it), focus
    is on Select. Find every way it ends by instrument, and paste the command and its output;
  - entering it any other way (such as ticking a row) keeps focus where it is.
- **Tests:**
  - in selection mode, the toolbar has no Select;
  - Tab order through `app::update`: press Select, and focus is on the first checkbox; press Exit
    selection, and focus is on Select; enter again, press `Esc`, and focus is on Select;
  - with a filter that matches nothing while a project has updates, the toolbar has no Get latest
    safely;
  - clearing the filter brings it back.

## 4. Change work area says it once (D6)

In `view/overlays/context_switch.rs`, `ConfirmSwitch`:
- **When `disabled_reason_key` is set,** the window's text does not draw it. The footer's reason is
  the one copy.
- **Otherwise the text is unchanged:** the uncommitted-work caution, or the no-next-step line.
- **Test:** in a disabled confirm state, the reason's text appears exactly once in the window.

## 5. The guide

`docs/src/guide/get_latest_safely.md` says the toolbar's button is "shown while any project has
updates available". Add: "and the list shows at least one project". Check `dashboard.md`'s
"Selecting projects" section against D1 and D4, and change it only if a sentence is now false.

## 6. Evidence

Real-window captures through the shared session script, same script before and after, isolated
directories, at 1280 × 720:

| Question | States | Languages |
|---|---|---|
| D1: one first line | one selected project, filtered out | en, ja |
| D3: reasons under their actions | the three-reason state, at 100 % and 150 % | en, ja |
| D4: no Select in selection mode, focus on the first checkbox | selection mode on, just entered by keyboard | en |
| D5: no Get latest safely | a filter that matches nothing, with updates available | en |
| D6: one reason | Change work area unavailable | en, ja |

The privacy check is the usual one: the strict chunk check by a script, then every path, name and
time shown on screen.

## 7. Report

- **Each test** failing on its baseline and passing after.
- **§2's heights,** pasted.
- **The evidence index,** each caption checked against its image.
- **One review request,** with the run id.
