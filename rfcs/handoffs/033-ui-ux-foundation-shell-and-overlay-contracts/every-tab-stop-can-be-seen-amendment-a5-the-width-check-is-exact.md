# Amendment A5 to "Every Tab stop can be seen": the width check is exact

**Amends:** `every-tab-stop-can-be-seen-amendment-a4-words-follow-the-width.md`. **Baseline:** `origin/main` at `7ed5d50`
or later. **Start now.** What knotra shows does not change.

A4's header is right. One test is still too weak, and one line that A3 removed has come back.

## 1. The header test compares with the real width

`assert_not_squeezed` in `squeeze_guard/shell_name_budget.rs` still accepts any button that is at least as wide as it is
high. It is the only test that checks Settings, the palette and Refresh next to a long name: in `squeeze_guard/tests.rs`,
the scenes with a long name check the name alone.

Tried on a copy: with the name given 50 px too much room, Settings shrinks from 107 to about 62 px at 1000, 1100 and
1280 px. At those widths no test fails.

- Compare the width of each header button with its real width, to 0.5 px: 44 px for the three icons in the compact
  band, else the width of the same button at 3000 px in the same language. Dashboard and History always use the
  3000 px width.
- Do this in both tests that call `assert_not_squeezed`.
- Measure the widths at 3000 px once for each language, not once for each case.
- **Show that it can fail.** Give the name 50 px too much room in a scratch copy, and list the failing cases. Cases at
  1100 and 1280 px, 100 %, must be among them. Let the test collect its failures, so that one run shows them all.

## 2. The assertion goes

Remove the `debug_assert!` on the "…" candidate from `view/shell.rs`, and the comment above it. A3 asked for its removal.
It stops a debug build in a window narrower than about 480 px. knotra asks for 800 × 600 at least, but a tiling window
manager may ignore that. A release build only cuts the header there, which is right.

In the comment on the binary search, say what is true: when not even "…" fits, the search ends at "…".

Add a test: the header is drawn at 300 px, both languages, one workspace and two, without a panic.

## 3. Comments

Two comments in this code point to things a reader cannot open: "see the report" in `view/shell.rs`, and "this
amendment's own review found" in `squeeze_guard/tests.rs`. Remove those words. State the reason itself.

## 4. Report

The list from §1, the new test of §2 failing before and passing after, and the CI run with the jobs that ran. If any
part of this text was not done, or was done differently, say so at the top.
