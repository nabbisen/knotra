# Amendment A3 to the footers-and-reasons handoff: flush right, not "the right half"

To: `rfcs/handoffs/033-ui-ux-foundation-shell-and-overlay-contracts/footers-and-reasons-amendment-a2-right-side-and-exact-guards.md`
§1. Answers the dev team's stop, review request 227. **Immutable.**

## 1. The ruling

**The "right half" check was my wording, and it was wrong.**

- RFC-033 Amendment A1's rule is "`[Cancel] [Primary]` sit together on the right". The original
  handoff §1 and A2 §1 turned that into "both lie in the right half of the card". That is a stand-in
  for the rule, not the rule itself.
- It fails whenever the pair is wider than half the card, as "Keep" + "Remove from list" are in
  a 320 px Small card. Those dialogs follow the rule; the check does not.

**No label, width or wrap point changes.** The dev team was right not to pick one: each would
change what users see, to satisfy a check that was mistaken.

## 2. The check, restated in full

Replace A2 §1's list of checks with this. Every other part of A2 §1 stands:
- the cause;
- the fix in `dialog_footer`;
- the cases: every `dialog_footer(` site and state;
- the matrix: 100 % and 150 %, both languages, 800 × 600 and 1280 × 720, with and without a
  reason line;
- showing the guard failing on `1bcf41b`.

For each case, with the card found by `CARD_ID` and **inner right** = the card's right edge minus
its own padding:

- **When Cancel and Primary share a line** (their top edges within 1 px):
  - Primary's right edge lies within 1 px of inner right;
  - Cancel's right edge lies left of Primary's left edge, and the gap between them equals the
    footer's spacing, within 1 px. Nothing sits between them;
  - both lie wholly inside the card.
- **When they wrap onto two lines** (the narrowest widths):
  - Cancel is on the upper line and Primary on the lower;
  - **each** right edge lies within 1 px of inner right.
- **A dialog with Close alone** (no primary): Close's right edge lies within 1 px of inner right.
- **Leading actions**, if any, lie wholly left of Cancel on Cancel's line, or on a line above it.

This is stricter than the half check where it matters: a pair one pixel off the right edge, or
with a gap between Cancel and Primary, fails it. Show it failing on `1bcf41b` (the pair flush
left) and passing after the fix, for `remove_project` and `ConfirmStop` at 800 × 600 as well.

`knotra-ui`'s synthetic `dialog_footer_places_cancel_left_of_primary_both_in_the_right_half`
passed on `1bcf41b` only because its leading label was wide. Either rewrite it to these checks,
with a short leading label, or delete it. Say which.

## 3. The rest of A2

Unchanged:
- §2 to §6 in A2's order;
- one commit;
- one review request.

The two modified files in the checkout stay where they are; continue from them.
