# Amendment A2 to the selection-bar handoff: the comments say what happened

**Amends:** `selection-bar-and-toolbar-say-one-thing-amendment-a1-focus-only-where-select-is.md`.
Baseline: `origin/main` at `38d498c` or later. **Start now. One commit, comments only, then one
review request.** Commit messages name "RFC-033 A2". RFC-083 D1 applies.

**This handoff is immutable.** A correction comes as a further amendment.

## 1. What was wrong

Amendment A1 said that focusing Select while it is not drawn leaves nothing focused. **That is only
half of what happens.** iced's `focus` operation does unfocus every control. knotra's own page
wrapper then finds nothing focused and moves focus to a surviving neighbour of the control it
remembers (`knotra_ui::widget::keyed`, `FollowsId::follow`). No user-visible loss of focus has been
shown, and the six tests pass on the old code too.

**The code change stays.** knotra no longer asks for focus on a control it knows is not there, and
the page's own rule decides alone.

## 2. Correct three comments

- **`tests/keyboard_acceptance/findings.rs`,
  `creating_an_empty_workspace_while_selecting_leaves_some_control_focused`:** remove "Seen failing
  first" and the claim that the test panics on `35665f0`. Say that the test holds the rule (some
  control is focused), and that it passed before the change as well, because of
  `FollowsId::follow`.
- **The same file, `switching_to_an_empty_workspace_while_selecting_leaves_some_control_focused`:**
  remove "Same failure shape … confirmed the same way".
- **`app/focus_ops.rs`, `settle_selection_mode_focus`:** remove "leaves nothing focused at all —
  the exact failure D4 exists to prevent". Say what happens: the operation unfocuses everything, and
  `FollowsId::follow` then picks a neighbour. Asking only when Select is drawn leaves that choice to
  one rule.

Then read the module's other comments, and correct any that say or imply that the old code failed.
`exit_selection_with_no_match_leaves_some_control_focused` calls itself "the sharpest version of the
defect"; that needs the same correction.

**No code and no assertion changes.**

## 3. Report

- the diff, pasted in full;
- `record_reference_guard`, and the `keyboard_acceptance` tests, passing;
- CI's run id.
