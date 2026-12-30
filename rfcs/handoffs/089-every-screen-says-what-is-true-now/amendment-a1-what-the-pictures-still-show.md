# RFC-089 — implementation handoff, Amendment A1: what the pictures still show

Amends [`implementation-handoff.md`](implementation-handoff.md). Issued 2026-12-30. **Immutable.**

**Start now,** from `origin/main`. One commit, one report. No new text on any screen.

D1, D3, D4, D5, D8 and D9 are right as shipped. This closes D2 and D6, corrects the changelog, and
corrects some pictures.

## 1. D2: the reason starts where the name starts

In both lists the reason still starts at the list's edge, left of the name (pictures
`change-work-area-list-with-candidates` and `workspace-menu`). The first handoff asked for this, and the
report does not mention it.

- Change work area: the reason gets the button's own left padding, from one shared value, as the
  palette does since this RFC.
- Workspace menu: `reasoned_control_maybe` puts its reason under the button's **edge**, which is right
  for a button with a border. A borderless menu row needs it under the **label**. Give the menu's rows
  that. Leave every bordered button as it is.
- Test: in a drawn window, the reason and the name have the same left edge, in both lists, at 100 % and
  150 %.

## 2. D6: signs are round, and the guard knows every sign

- Get latest's sign column is 20 px, and the sign is wider at the body size, so each sign is squeezed
  into an oval (`get-latest-pull-running` and the results). Use the release window's column and spacing,
  from one shared place, for the sign, the lines under it, and Change work area's commands.
- In the release window, a failed project's sentence starts 8 px left of the project's name and its
  command, because its row has no spacing. All three start at the same place.
- `SIGN_GLYPHS` also gets `✗`, `✔`, `↩` and `●`. Today a typed `✗` passes.
- Comments in `icon.rs` and `command_palette.rs` call a workspace "a work area". They are different
  things in knotra, and mixing them was P2.

## 3. The changelog says only what is true

It says that, from History or Settings, a project's details "could not be seen before". They were drawn
there, over the wrong screen. The comments in `app/shared.rs` and `app/detail_panel.rs`, and the one
above the tests, say the same ("invisible"). Correct all of them. Replace the two new sections with:

```
### Fixed — every screen says what is true now

A search for projects that stops before it finds any now says that it stopped, and lists the folders it
could not read. Before, it said "No projects found in this folder."

Change work area says what will change before you confirm, and reports a failure once. If an action in
Resolve fails, it says what to do next.

Settings is marked as the current screen while it is open. A project's details close when you leave the
dashboard. Choosing a project in the Command palette always opens it on the dashboard.

### Changed — plainer words for undoing

"Rolled back" is now "Undone", and "Rollback failed" is now "Undo failed". Copy log keeps the old words,
so that tools that read it still work.
```

## 4. Pictures

- Remove `detail-panel-open-over-history` and `detail-panel-open-over-settings`. D9 made them
  impossible. Say so where the catalogue explains states no user can reach.
- The palette with a project, a workspace and an action together, one of them unavailable. No picture
  shows the new icons.
- `release-point-done-details-open` says "Hide details" and shows none. Give the project the tool's
  message.
- `dialog: conflict resolve, ConfirmStop` still has an identifier for a name.
- A fixture in `dialog_footer_guard/fixtures.rs` names a real person as a commit's author. Use an
  invented name, such as "Alex". Look for others.

## 5. Checks and report

As in the first handoff's §6, with one change that matters: **read every picture that differs from the
last set, in both settings, and list each one.** The first report read a sample, and both misses in §1
are in pictures it did not list.
