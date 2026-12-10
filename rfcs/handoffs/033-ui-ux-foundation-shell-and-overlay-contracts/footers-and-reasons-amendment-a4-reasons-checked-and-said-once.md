# Amendment A4 to the footers-and-reasons handoff: reasons checked, and said once

To: `rfcs/handoffs/033-ui-ux-foundation-shell-and-overlay-contracts/footers-and-reasons.md`
(after Amendments A1 to A3). Read Review 362 (`.git-exclude/reviewed/362-rfc-033-a2-a3-review.md`)
first. **Immutable.**

**Start now.** Baseline: `origin/main` (`a38f065` or later). **One commit**, then the evidence, then
one review request. The checkout rules hold:
- no `git stash`, `git reset`, `commit --amend` or file moves in the shared checkout;
- a pushed commit is never rewritten;
- the commit passes every gate in the handoff's §6 before it is pushed. Paste all of them.

**Title the commit by what it changes**, not as a handoff. For example: "Every reason is checked
at its call site, the switcher's Delete says why, and one reason is said once".

## 1. The reason guard checks the reason (J1)

This restates A2 §3's rule, with every clause:

- **A `reasoned_control_maybe(` site** passes only if its reason argument is **not the literal
  `None`**.
  - Find the argument by parsing the call's arguments: count brackets and split on top-level
    commas.
  - A site whose arguments the scan cannot parse **fails**, naming file and line.
- **A `reasoned-via-dialog-footer` entry** passes only if:
  - the control sits inside a `dialog_footer(` call;
  - that call's `reason` argument (its fifth) is not the literal `None`.

  A control whose footer passes `None`, or that is not inside a footer at all, fails.
- **Every other site:** an allow-list entry, with a recognised category, exactly as today. An
  entry that matches no site fails.

**Show each failing**, output pasted:
- freezer Share's reason set to `None` (Review 360's mutation);
- one `reasoned-via-dialog-footer` site's footer reason set to `None`;
- a `reasoned_control_maybe(` call with an argument list the scan cannot parse.

## 2. The switcher's Delete says why (J2)

- When the workspace switcher's Delete is unavailable because only one workspace is left, it
  shows the same catalog sentence Settings shows for that cause ("Keep at least one
  workspace."). Find its key by instrument, and use it. **No new text.**
- **The reason never moves or hides a neighbour** (R3):
  - one line under the switcher's list, not inside a row;
  - test it at 533 × 400 in Japanese: every switcher control lies wholly inside the window.
- Remove the `gap-not-in-scope` category and its entry. The site becomes reasoned. If it is a
  bare `*_maybe`, it is listed as `hand-rolled`, with the reason line beside it.

## 3. One reason, said once (J3)

- **Find both sources** of "These projects are no longer available in this workspace."
  (`plain.activity.none_available`, or whatever key it is). Enumerate every view that renders
  that key, with the command and its output.
- **Rule:** a reason appears once, next to the control it explains.
  - The strip's line explains why Retry is unavailable, so it stays with the strip.
  - The other copy explains nothing the strip does not. Remove it, or make it say the different
    thing it actually means, using an existing key only. Say which, and why.
- **Test:** in the no-eligible-targets state reached through `app::update` (as A2's headless
  evidence did), the sentence appears exactly once in the rendered tree.
- Show the test failing on the baseline.

## 4. Evidence

In `.git-exclude/evidence/rfc-033-a4/`, with an `INDEX.md`.

- **The window is 1280 × 720.** Check each capture's size with a script, and paste the output.
- **The switcher with one workspace** (Delete unavailable, with its reason), and **the
  no-eligible-targets dashboard**:
  - before = `a38f065`, after = this commit;
  - settings A (English, 100 %, Light) and B (Japanese, 150 %, Dark);
  - live. Headless only after three live attempts, each described.
- **Redo the two measured copies** of A2's remove-workspace dialog, from this commit's build:
  - draw every box from the guard's own bounds, found by id, at the capture's scale;
  - each box must sit on the drawn control, Cancel's label included. Look before writing.
- **Privacy:** the strict chunk check, by a script, pasted. Then, per image, every path, name and
  time on screen.

## 5. Report

- **The commit:** each new or changed test failing on its baseline and passing after.
- **§3:** the enumeration, and the decision made.
- **The evidence**, with its index.
- **Gates**, all of them, pasted, with each crate's counts and their sum (baseline 780).
- **CI's result** once the run has finished, with its id.
- **knotra's state:** status, reflog (pasted) and `git worktree list`.
