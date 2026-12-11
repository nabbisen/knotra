# Amendment A9 to the footers-and-reasons handoff: the decision counts the gaps

To: `rfcs/handoffs/033-ui-ux-foundation-shell-and-overlay-contracts/footers-and-reasons.md`
(after Amendments A1 to A8). Read Review 367 (`.git-exclude/reviewed/367-rfc-033-a6-a7-a8-review.md`)
first. **Immutable.**

**Start now.** Baseline: `origin/main` (`1114527` or later). **One commit**, titled by what it
changes, with a message that says what the code does. Then the evidence, then one review
request. The checkout rules hold:
- no `git stash`, `git reset`, `commit --amend` or file moves in the shared checkout;
- every gate passes before the push, `cargo deny` with all four checks.

## 1. The decision measures what is drawn (L1)

- **Measure the gaps.** The mode decision must count everything the real column adds between and
  around its children: today, its `.spacing(4)`.
  - **Preferred:** measure the fixed pieces and the list's minimum as **one probe column**, built
    with the same spacing as the real column. Then nothing drawn is left out of the sum.
  - Adding `spacing × (children − 1)` by hand is acceptable only if the spacing comes from one
    named constant that both columns use.
- **The guard** (`measure_scroll_decision`) must not repeat the production formula.
  - Measure the real result instead. When not scrolling, read `list_scroll`'s rendered height
    from `app_view`.
  - **New assertion,** at every matrix point and at the transition: when not scrolling,
    `list_scroll`'s height ≥ the list's minimum, within 0.5 px.
- **The transition test** also checks 1 px and 15 px above the threshold. The 15 px point lies
  inside today's gap band. **Show it failing on `1114527`.**

## 2. One scrollable at a time (L2)

At every point the guard renders:
- exactly one of `list_scroll` and `body_scroll` exists;
- in scrolling mode, no other vertical scrollable lies inside `body_scroll`.

Show it failing on `1114527` with the list wrapped in its own scrollable inside the page
scrollable. Revert that mutation; it is not committed.

## 3. Tests render what the app draws (L5, L6)

- **Remove `dashboard::view` and `view_children`.** Every caller renders `app_view`:
  - `headless_probe.rs`;
  - `label_overflow_guard.rs:1540`;
  - `row.rs:810`;
  - `toolbar.rs:537` and `:601`;
  - `startup_banner.rs:455`.
- Each caller reaches its window size the way the app does: through `app::update` with the
  window-resize message, so `width_mode` follows the window. Never set `width_mode` by hand.
- If a test asserts something only one width mode can show, give it a window of that width.
- If any existing test fails once it renders the real layout, that is a finding, not a test to
  adjust. **Stop and report it.**
- **Regenerate** `measured-copy-b-ja-150-dark-after.png` from a state reached that way. Its header
  and toolbar must match the live B captures. Say so in the index.

## 4. A mode change during typing (L7)

Live, through `gui-session.sh` only. Japanese, 150 %, 1280 × 720:

1. Enter selection mode and select one project.
2. Focus the search field and type a filter that hides that project, one key at a time.
3. Capture before the first key and after the last.

Report:
- whether focus stayed in the field;
- whether every typed character is in it, in order;
- whether the mode changed during typing (read from the guard's numbers for that scene).

If focus or text is lost, **stop and report**. Do not build knotra's own focus repair before the
review answers.

## 5. Report

- **Each new assertion** failing on `1114527` and passing after, pasted from a run of **the
  committed code**:
  - its output and the command that produced it;
  - the commit id it ran on.
- **The pinned points and the transition, re-pasted from that run.** Request 233's numbers were
  not this code's.
- **§3:** the callers changed, and any test that changed its result.
- **§4:** the two captures, the key sequence, and the three answers.
- **Gates**, all of them, pasted, with each crate's counts and the sum (baseline 785).
- **CI's result** once the run has finished, with its id.
- **knotra's state:** status, reflog and `git worktree list`.
