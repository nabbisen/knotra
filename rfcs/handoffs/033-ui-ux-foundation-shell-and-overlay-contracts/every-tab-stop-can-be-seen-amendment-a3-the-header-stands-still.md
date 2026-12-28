# Amendment A3 to "Every Tab stop can be seen": the header stands still while knotra refreshes

**Amends:** `every-tab-stop-can-be-seen-amendment-a2-the-name-takes-the-room-left.md` §1. **Baseline:** `origin/main` at
`cbbcde5` or later. **Start now.**

A1, and A2's §2 and §3, are done. The measured name is right too, except while "Refreshing…" is shown
(`plain.status.checking`) and in the first frame.

## 1. What is left

**Refreshing.** Two workspaces, 800 × 600, 150 %, any name, even `Main`. Measured on `cbbcde5`:

| Interface | Short by | Settings button |
|---|---|---|
| English | 16 px | 28 px wide |
| Japanese | 38 px | **6 px wide** |

This is not the first frame. It is there for as long as every refresh lasts. `shell_name_budget.rs` leaves this case
out and says so. A2 asked to stop and report the case. The report called it a startup problem.

**The first frame.** The header still takes the window for 1100 px wide. A normal start at 1100 × 720 with 150 %
saved squeezes Settings to 31 px in English and 10 px in Japanese, and a debug build stops there.

**The cost.** Every letter of the name is one more text to measure, each time the page is rebuilt. In a test build:
5 ms for 60 letters, 18 ms for 120, 110 ms for 300. A name has no limit.

## 2. The rules

1. **The name never changes when a refresh starts or ends.** Its room is worked out as if "Refreshing…" were not there.
   This replaces A2's "the status text" in the list of what the name leaves room for.
2. **"Refreshing…" is shown only when it fits in the room then left,** its gap included. It is never cut.
3. **When it is not shown, the Refresh button says it:** the button is off, and its tooltip reads "Refreshing…"
   instead of its usual text. In the wider windows, where the button has no tooltip, it gets this one for that time.
4. **Icons or icons with words is decided from the width the header really has,** not from `state.width_mode`. Measure
   the three controls both ways; the closure picks. The band's limits stay where they are, in `WidthMode::from_width`.
5. **The number of texts measured does not grow with each letter.** Halve the range: about ten for any name. The
   widget may measure on demand instead of all at once.

With rules 1 and 4, "…" always fits in a window knotra allows. Remove the `debug_assert!`; the tests hold the rule.

Also start `window_width`, `window_height` and `width_mode` from the first window's size **divided by the saved zoom**
in `AppState::new…`, so that the rest of the page is right in the first frame too.

## 3. Tests

At 800 × 600, 1100 × 720 and 1280 × 720, all four zoom steps, both languages, one workspace and two, refreshing and
not, with `Main`, `customer-projects`, 60 × `W` and `請求書発行システム一覧`. **No case is left out.**

- Every header control keeps its natural size. Fails today for the two rows of §1.
- The same with a state that has had no `WindowResized` yet. Fails today.
- The name shown is the same text, in the same place, refreshing and not.
- Where "Refreshing…" is not shown, the Refresh tooltip says it.
- 300 letters measure at most a dozen names. Count them, do not time them.

Replace `checking_state_fits_at_every_window_except_the_known_narrowest_one` with these, and put the refreshing scene
into `scenes()`. Correct the comments that describe the gap as known, and the one in `fixtures.rs` that names
`avg_glyph_width_px`, which is gone.

## 4. Report

The tests failing before and passing after; one pair of pictures at 800 × 600, 150 %, Japanese, two workspaces, while
refreshing, if the session script can hold that state, else a headless pair; the CI run with the jobs that ran.
If a case cannot pass, stop and file that case with its numbers. Do not leave it out of a test.
