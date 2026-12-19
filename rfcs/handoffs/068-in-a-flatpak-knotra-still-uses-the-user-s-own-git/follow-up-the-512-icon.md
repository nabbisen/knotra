# RFC-068 handoff — follow-up: the 512×512 icon

**RFC:** `rfcs/accepted/068-in-a-flatpak-knotra-still-uses-the-user-s-own-git.md`, D5 ("Icon: the
SVG, or a PNG of at least 256×256, from the owner's artwork"). This follow-up adds the PNG. It does
not change the RFC: D5 already allows it.

**Why:**
- The owner's Flatpak manifest installs one icon:
  `packaging/linux/icons/hicolor/512x512/apps/io.github.nabbisen.knotra.png`.
- The repository has only the owner's SVG, `packaging/linux/icons/io.github.nabbisen.knotra.svg`,
  so a build from the 0.39.0 tag would fail at that step.

**Start now.** It shares no files with the RFC-082 handoff, so either may go first. Commit messages
name "RFC-068 follow-up: the 512 icon".

## What to do

1. **Render the PNG from the SVG** with `rsvg-convert -w 512 -h 512`, to exactly the path above.
   Do not edit the SVG, and do not draw anything by hand.
2. **The file carries the image only:**
   - PNG chunks `IHDR`, then `IDAT`(s), then `IEND`, with nothing after `IEND`;
   - no text, time or colour-profile chunks.

   Strip them if the renderer adds any, and say how.
3. **A test** in knotra-app, beside the other packaging tests:
   - the file exists;
   - it is a PNG of exactly 512×512;
   - its chunks are only `IHDR`, `IDAT` and `IEND`, in order, with nothing after `IEND`.

   Plant each failure once in a scratch worktree (a 256×256 copy, and an added text chunk), and
   paste the first line of each failure.
4. **Keep the SVG.** It is the source artwork, and the Windows tiles are made from it.

## Proof

- The rendered PNG, opened and compared with the SVG by eye at the same size. Paste the image
  path.
- `desktop-file-validate` and `appstreamcli validate --strict --no-net` still pass. CI runs both.
- CI's run id for the final commit.

## Report

One review request, filed and numbered as usual.
