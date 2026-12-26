# Amendment A1 to "Every Tab stop can be seen": text gives way, controls do not

**Amends:** `every-tab-stop-can-be-seen.md`. **Baseline:** `origin/main` at `3d9ded8` or later.
**Start after** RFC-075's `an-open-list-can-be-used.md`.

**The rule, for every case below:** when room runs out, text shortens or wraps. A control keeps its size.

## 1. The header

At 800 × 600, zoom 150 %, in Japanese, with no workspace, Settings was drawn 29 px wide.

- **The workspace name gives way first.** It stays on one line and is shortened, with "…" if the toolkit can
  draw it. The header does not grow taller.
- The full name is in the name's tooltip.
- With two or more workspaces the name is a button. Its text shortens the same way, and the button is never
  narrower than it is tall.
- The two tabs and the three icons keep their natural size.
- Test it with a workspace name of 60 letters, in both languages, with one workspace and with two.
- **Remove the exclusion** `is_the_one_known_reported_shell_bar_finding`.

## 2. A window's title

The close button now stays, but a long name with no spaces still runs past the window's edge.

- The title breaks inside a word when it must, and never reaches under the close button.
- Test it with a 60-letter project name without spaces, for every window that names a project.

## 3. The welcome screen at 800 × 600, zoom 150 %

- The text and the Theme line touch the window's left edge, and the focus ring of the list is cut on the
  right. The welcome content gets the page's own side padding.
- At 1280 px, "Theme" and its list stand almost 500 px apart. The line is at most 360 px wide, so that they
  read as one thing. It stays centred.

## 4. The guard

- The focus ring counts: a Tab stop **and its ring** lie inside the window. If other places fail, fix them
  the same way, and list them.
- A window's own close button does not scroll. It is checked for placement like any page control, not
  excused with the window's body.

## 5. Report

The three before-and-after pairs, the places §4 found, the number of stops walked, and the CI run with the
jobs that ran, macOS included. Pictures show fixture names only.
