# RFC-086 - Upgrade snora from 0.69 to 0.72

| Field | Value |
|---|---|
| Status | Done (`fcd5722`, `f9bbcd6`); 0.39.0 |
| Decided by | project owner, 2026-12-22 - "Accepted." |
| Priority | Medium - no defect waits on it, but following the system's look, next in 0.39.0, needs what 0.72 brings |
| Effort | Small - the version, one set of row ids, one live check |
| Target | 0.39.0 |
| Related files | `Cargo.toml`, `Cargo.lock`, `crates/knotra-app/src/view/ids.rs`, `crates/knotra-app/src/view/overlays/smart_pull.rs` |
| Related RFCs | RFC-078 (the last upgrade), RFC-075 (the keyboard model), RFC-081 (the retry that rebuilds the plan) |

## Summary

knotra is on snora 0.69. This RFC takes it to 0.72 in one move. A measurement on 2026-12-15 found
that no source change is needed, every test passes, and the compared pictures are identical, byte
for byte. Two things that measurement left open are settled here.

## Problem

- **P1. knotra is three minors behind.** 0.72 adds `system-appearance`, which reports the user's
  light or dark choice and their contrast setting. knotra needs that to follow the system's look.
- **P2. The rows of the Get latest plan are named by position.** `ids::smart_pull::check_only` and
  `get_anyway` take the row's index. A retry rebuilds the plan, so the same name can then mean a
  different project. Dashboard rows are already named by project.
- **P3. Whether focus stays put when rows arrive around it was not shown.** snora warns, in a debug
  build, when a focused control has no stable name and the controls around it change. The
  measurement saw no warning, but it never created that situation.

## Design

- **D1. The version:** `"0.69"` → `"0.72"`, the lockfile by `cargo update -p snora`. Every other
  package it moves is named, with its reason.
  - No source change is expected. 0.70 made snora's button and chip functions return their own
    types, and knotra calls none of them: it uses snora's style functions and `design::control`.
  - The optional `system-appearance` feature stays off. Following the system's look has its own RFC.
- **D2. The plan's rows are named by project,** as the Dashboard's are.
- **D3. P3's situation is created on purpose, in a debug build:** a control has keyboard focus while
  rows change around it, on the Dashboard, in the Get latest window and in History. Focus stays on
  the same control, and snora prints no warning.
- **D4. Nothing visible changes.** Any visible difference is reported, not accepted silently.

## Alternatives

- **Go straight to 0.74** (released 2026-12-22). Rejected for 0.39.0.
  - 0.74 draws an unavailable button with a slash beside its words. That is good for knotra's
    users: unavailable is then shown by shape, not only by colour.
  - It keeps room for that slash in every state, so every control with words becomes 44 px wider.
    knotra has 17 places that build one, and its layouts are checked down to 533 × 400.
  - Three of them are icon buttons with a fixed width of 44 px, which must be marked as icons first,
    or the room takes the icon's whole width.
  - That is a layout change with its own measurements and captures. It is proposed for 0.40.0, with
    0.73, whose unavailable checkboxes and selects get the same slash.
- **Stay on 0.69 until 0.74.** Rejected: following the system's look would wait too, and the next
  move would be five minors at once.

## Requirements

- R1. D1, with the lockfile's changes named.
- R2. D2, with a test that fails on position names: after a retry whose plan has different projects,
  no row's name belongs to another project.
- R3. D3's three cases, with the log pasted.
- R4. D4: the same pictures before and after, in both languages.
- R5. The gates, and CI green.

## Stages

One stage. Handoff: `rfcs/handoffs/086-upgrade-snora-from-0.69-to-0.72/`.
