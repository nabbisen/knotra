# Amendment A1 to the footers-and-reasons handoff: a phase change focuses the new entry

To: `rfcs/handoffs/033-ui-ux-foundation-shell-and-overlay-contracts/footers-and-reasons.md`, §1
(Commit 1). Answers the dev team's stop on Commit 1, 2026-12-09. **Immutable.**

## 1. The decision

**No new design is needed. The code departs from an accepted rule, and the fix is to follow the
rule.**

RFC-075's stage-3 handoff (`rfcs/handoffs/075-one-keyboard-model/stage-3-windows.md`, §3) says:

> The phase changes inside a window that holds keyboard focus: focus goes to the new phase's
> entry. A phase with no controls leaves focus nowhere until the next phase has one.

Stage-3 Amendment A1 adds: only in keyboard mode; in mouse mode nothing is focused.

`settle_layer_focus` (`app/focus_ops.rs:194-207`) adds a condition the rule does not have. It
moves focus to the new entry **only if nothing is focused**. iced's diffing matches widgets by
position, so after a phase change "something is focused" can mean "a different control now sits
where the focused one was". `FollowsId`'s check for a control that went away then hands that focus to a neighbour,
and the entry is skipped. Footer reordering did not create the defect; it moved Cancel to an index
where the defect shows. The defect is in the condition, so it holds for any window whose phases put
different controls at the same position.

## 2. The change

- **In `settle_layer_focus`'s same-layer branch:** in keyboard mode, when the layer's entry id has
  changed (`entry_now != before_entry`), **focus the new entry, unconditionally.** Remove the
  `focused_id()` query and its `is_none()` condition.
- **What stays exactly as it is:**
  - a new phase with no entry (`entry_now == None`) focuses nothing;
  - mouse mode focuses nothing;
  - an unchanged entry id (typing in a field, toggling a disposition) does nothing, so a later,
    unrelated message never refocuses anything. That protection comes from the id comparison,
    not from the removed query;
  - **`keyed.rs` is not touched.** Its check for a control that went away and its neighbour rule remain right for
    a pressed control that goes away (RFC-075 A1). The explicit focus here runs after it and
    settles the window case.
- Update `settle_layer_focus`'s doc comment to say why the query is gone. Cite this amendment.

## 3. Tests

- **The two tests that failed stay exactly as they are,** asserting
  `smart_pull.retry_failed_close`. They must pass. Refusing to loosen them was right.
- **A guard over the class, enumerated by instrument:** for each window, every pair of phases a
  background result moves it between (read from each window's `entry_id` phase arms and its
  handlers, not from a list typed into the test). For each pair:
  - start in keyboard mode, with focus on the **last** focusable control of the first phase;
  - deliver the result;
  - assert focus is on the second phase's entry, or on nothing when that phase has no entry.

  Paste the enumeration: its command and its output.
- **Show the guard failing** with the removed condition put back, on the reordered footers.
- **If any existing test fails** under the unconditional rule because it expects a surviving
  control to keep focus across a window's phase change: **stop and report it.** Do not change
  that test. It would mean an accepted rule and a test disagree, and that is mine to settle.

## 4. Commits, and the checkout

- **Fold this into Commit 1.** The working tree already holds Commit 1's footer changes. The fix
  and the guard join them, and Commit 1's message says the reorder exposed a defect in
  `settle_layer_focus`, citing this amendment. Commits 2–4 are unchanged.
- **Leave the 11 modified files where they are.** No stash, reset or file moves.
- **RFC-079 starts once Commit 1 is pushed** and the tree is clean. Do not start it on top of
  uncommitted work.
- Commit 1's evidence for this change: none beyond the tests. It changes where focus goes, not
  what is drawn.
