# RFC-087 stage 2: the first screen asks for the theme

**RFC:** RFC-087 Amendment A1, accepted. **Starts when stage 1's commits are on `origin/main`**; it
does not wait for stage 1's review. Commit messages name "RFC-087". One commit, then one review request.

**This handoff is immutable.** A correction comes as an amendment.

## 1. The welcome screen

In `empty_workspace`, under "Add project folder":
- one line: `settings.theme_label`, then the Theme list;
- below it, in the quiet text colour, `plain.empty.theme_later`: "You can change this later in
  Settings." / 「あとから「設定」で変更できます。」 Text approved.

Rules:
- **It is Settings' own control.** One function builds the Theme list, and Settings and the welcome
  screen both call it: the same options, order, message and saved value.
- It has its own id in `ids::empty`. Settings and the dashboard are never drawn together, so the open
  flag Settings uses for Theme serves both. Leaving the screen closes the list.
- "Add project folder" stays the only filled button and comes first in Tab order. The theme is next.
- Escape closes an open list, as in Settings.
- It is drawn whenever the welcome screen is, and nowhere else on the Dashboard. knotra stores nothing
  about having asked.
- The toolbar stays off an empty dashboard (RFC-073 D1).

## 2. The default

- `ThemeChoice::default()` becomes `System`: for a new installation, a file with no theme, and an
  unknown value (which keeps its banner).
- `theme = "light"`, every other saved theme, and the older `dark_theme` load as they do today.
- Until the system answers, or if it never does, Light is drawn. Nothing is saved because of an answer.

## 3. Texts for people

- `docs/src/quickstart.md`: the first screen also lets you choose the theme.
- `docs/src/guide/settings.md` and `docs/src/reference/config.md`: the default is Same as system, and
  the example file shows `theme = "system"`.
- CHANGELOG `[Unreleased]`, under stage 1's entry:

```markdown
### Changed — the first screen lets you choose the theme

A new installation now starts with "Same as system", where it used to start light. The welcome screen
shows the same Theme list as Settings, so you can choose another straight away. If you already use
knotra, your theme is kept.
```

## 4. Tests

- The default, and each kind of settings file in §2, before and after a save.
- Welcome screen: Tab reaches "Add project folder", then the theme. Choosing by keyboard applies at
  once, saves, closes the list, and leaves focus on it.
- Starting, and receiving a system answer, writes no settings file.
- With a project in the workspace, the line is not drawn.
- The welcome screen joins the layout guard with the list closed and open, at 800 × 600 with zoom
  150 %, in both languages: nothing cut off, every option reachable.

## 5. Evidence

Through the session script, on stage 1's private settings service. The welcome screen, both languages:
- system light and system dark, at 1280 × 720;
- the list open, at 1280 × 720 and at 800 × 600 with zoom 150 %;
- after choosing Dark on a light system.

The usual privacy check applies. Stage 1's ground rules apply.

## 6. Report

Each test; the image index; the test totals before and after, copied from the output; CI's run ids.
**If stage 1 found a light frame at the start (D6), say how it looks on this screen,** and build no
remedy.
