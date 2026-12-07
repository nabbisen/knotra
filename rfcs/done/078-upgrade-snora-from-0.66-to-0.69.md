# RFC-078 - Upgrade snora from 0.66 to 0.69

| Field | Value |
|---|---|
| Status | Implemented (main: 928a3f1, c01aeec). D4: knotra shows one kind of keyboard focus ring, snora's (Review 352 §2) |
| Decided by | project owner, 2026-12-07 - "Accepted." |
| Priority | Medium - no defect of knotra's waits on it, but each minor left behind makes the next move larger, and 0.70 breaks compiling for some callers |
| Effort | Small - the version, one match arm and its guard, a test-harness check, measurements and captures |
| Target | 0.38.0 |
| Related files | `Cargo.toml`, `Cargo.lock`, `crates/knotra-ui/src/widget/icon.rs` (`colored_icon_element`), a new `crates/knotra-app/src/icon_variant_guard.rs`, `crates/knotra-ui/src/test_support.rs`, `crates/knotra-ui/src/widget/{buttons,chip}.rs` |
| Related RFCs | RFC-059 (the last upgrade done as an RFC), RFC-075 (the keyboard model the test harness checks), RFC-070 (the high-contrast presets) |
| Replaces | Developer Task 141 (snora 0.67), which has not landed |

## Summary

knotra is on snora **0.66**. The latest is **0.69.0** (2026-12-07). snora's guides for each step
say "No code change is required", except one: in 0.67, `Icon` became `#[non_exhaustive]`, so
knotra's one `match` on it needs a wildcard arm.

This RFC takes knotra straight to 0.69, in one move. It also measures the one visible change that
touches knotra: the focus ring.

## Problem

Read from snora's guides, 0.66 → 0.67, 0.67 → 0.68 and 0.68 → 0.69, and checked against knotra's
code:

- **P1. `Icon` is `#[non_exhaustive]`** (0.67). `colored_icon_element` matches `Text` and `Lucide`
  and must gain a wildcard. A spike (`spike/snora-0.67`, `d47890c`, not merged) holds the
  wildcard and a guard, `icon_variant_guard`. That guard reads its "handled" set from the whole of
  `icon.rs`, so a variant spelled elsewhere in that file would count as handled.
- **P2. Two kinds of focus ring.** Since 0.68, snora draws its ring 4 px off the control (5 px in
  high contrast). knotra draws some rings itself, as a flush border (`buttons.rs`, `with_focus_ring`;
  `chip.rs`). After the upgrade, the app may show two kinds.
- **P3. The keyboard test harness.** `test_support.rs` takes apart the task that
  `snora::keyboard::traverse` returns. In 0.69 that task has two actions: the focus operation, then a
  redraw.
- **P4. Smaller visible changes:**
  - a tab that switches the view keeps focus (0.69);
  - the tick, chevron and × come from snora's own font, about 3 px wider (0.69);
  - the high-contrast presets draw no shadow under a raised card or tooltip (0.69);
  - a dropdown with no room below opens above (0.68).

**Changes that do not touch knotra:** the toast stack (knotra draws no toasts), `Keyed` deprecated
(not used), `Tokens::presets()` listing eight (not used), focus scrolled into view (knotra scrolls
nothing itself, and its ids are named, not `Id::unique`).

## Design

- **D1. The version:** `"0.66"` → `"0.69"`, the lockfile by `cargo update -p snora`. Every other
  package it moves is named, with its reason.
- **D2. `colored_icon_element`:** a `_ => text("?")` arm: a visible mark, not a blank, and no
  guessed meaning. Taken from the spike, with its guard corrected: the "handled" set is read from
  that function's body only, and the guard is shown failing on a variant spelled elsewhere in
  `icon.rs`. The spike branch and worktree are then removed.
- **D3. The test harness** says what it does with the redraw action. If it relies on the order of
  the two actions, it asserts that order.
- **D4. The rings are measured, not changed.** Every ring knotra draws and every kind snora draws,
  enumerated and captured side by side, with offsets and widths in pixels. If there are two kinds,
  making them one is its own decision, taken from those measurements.
- **D5. P4's changes** are checked by test and capture; only what fails is fixed here.

## Alternatives

- **0.67 first, then 0.69.** Two rounds of review and evidence for one move. Rejected.
- **Wait for 0.70.** 0.70 changes `design::button` and the design chips to return builders, which
  breaks compiling where code needs an `Element`. knotra calls snora's style functions, not those
  constructors, so it expects no change. But waiting would make 0.70 a jump of four minors, with
  that check inside it. Rejected: 0.69 now, and 0.70 on its own.

## Requirements

- R1. D1–D3, with the guard's failures shown.
- R2. D4's enumeration and measurements, in settings A (English, 100 %, Light) and C (English,
  100 %, High contrast dark).
- R3. D5: `label_overflow_guard` and the dialog tests; captures of the chips and the Arrange menu
  (Japanese, 150 %, Dark), and of a tooltip and the Resolve sheet in setting C.
- R4. The gates, and CI green, on every pushed commit.

## Stages

One stage. Handoff: `rfcs/handoffs/078-upgrade-snora-from-0.66-to-0.69/`.

## Owner decision

Accepted on 2026-12-07 ("Accepted."). The ring fix, if one is needed, is a separate decision.
