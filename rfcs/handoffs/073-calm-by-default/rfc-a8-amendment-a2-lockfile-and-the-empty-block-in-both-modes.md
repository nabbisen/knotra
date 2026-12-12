# Amendment A2 to the RFC-073 A8 handoff: the lockfile, and the empty block in both modes

To: `rfcs/handoffs/073-calm-by-default/rfc-a8-one-name-for-each-thing.md` and its Amendment A1.
Answers your stop reports 238 and 239. Issued 2026-12-12. **Immutable.**

**Start now.** Three commits, in this order. Everything not named here stands.

## 1. First commit: the yanked crate (`Cargo.lock` only)

```
cargo +1.95 update -p owned_ttf_parser -p ab_glyph
```

It must change exactly two packages, and nothing else:

| Package | From | To |
|---|---|---|
| `ab_glyph` | 0.2.32 | 0.2.33 |
| `owned_ttf_parser` | 0.25.1 (yanked) | 0.25.3 |

- **Why both:** 0.25.2 made a public field private, and 0.25.3 added the accessor that
  `ab_glyph` 0.2.33 uses. Updating one alone cannot compile. Nothing above them has to move.
- **No exemption in `deny.toml`.** The policy stays `yanked = "deny"`.
- If `cargo update` offers any other version or package, stop and report.
- Run every gate on this commit alone, in a scratch worktree, then push it. The push also starts the
  **Dependencies** workflow, because `Cargo.lock` changed. Report both runs.

## 2. Second commit: the release-blocker overflow test

Your `every_release_blocker_text_fits_its_real_column`, as it is. I review it with the final filing.

## 3. Third commit: no matches (the handoff's §4)

**Scrolling off is right at 800 × 600, 150 %.** The content needs 284.60 px and has 348.00. Keep the
view code as you have it. Three tests change with it.

**a. A10 point 3 is now "off".** Use `check_off`, and correct the comment above it with the new
numbers. Add **point 4**, so that an empty block is still pinned while scrolling: point 2's state (no
matches, selection mode, the selected project hidden) at 800 × 600, 150 % → **on** (about 503 px
needed, 348.00 available; paste yours).

**b. The crossing test must still cross.** Setting `("mobile-apx", false)` would leave a test named
"crosses" in which nothing crosses. Use this crossing instead, which I measured on your change, in
both languages:

- the Demo fixture at **800 × 600, 100 %**;
- selection mode, with `mobile-app` selected;
- the activity strip showing the failed result from `dashboard_selection_scene`.

| Search text | Needed | Available | Scrolling |
|---|---|---|---|
| empty | 529 | 548 | off |
| `m` | 578 | 548 | on |

Assert that the two modes differ, as well as each value. Rewrite the doc comment to match.

**c. The no-matches sentence must still be checked for centring.** The horizontal check reads a
**button**, and this block no longer has one. I set its alignment to `Start` on your change: the
sentence moved 248 px to the left edge, and no further test failed.

- Check `ids::empty::block()`'s own centre x against the window's, within 0.5 px, **in both modes**,
  for every empty block. Keep the button check for `add_first_project`.
- Add the scene "dashboard, filter applied, no matches, selection mode" (point 2's state) to
  `scenes()`. It is the one that scrolls at 800 × 600 and 1280 × 720, 150 %.
- Show the new check failing with that alignment changed, then passing.

If any number above differs from yours by enough to change a mode, stop and report.

## 4. Evidence (adds to the handoff's §5 and A1's §4)

- The no-matches dashboard, before and after, at 800 × 600, 150 %.
- **The new crossing, live**, in §3b's scene. With the focus in Search, type `mob` without
  clicking again, then press Backspace three times. The field must show `mob`, then be empty: this
  proves that focus survives the mode change both ways. If a failed result cannot be produced in the
  session, say what you used instead, and show by its numbers that it crosses.

## 5. Then

Finish the remaining evidence, and file the one combined report that replaces 237.
