# RFC-087 stage 1: "Same as system"

**RFC:** RFC-087, accepted. **Baseline:** `origin/main` with this file in it. **Start now.** Commit
messages name "RFC-087". One commit for §1, one for §2 to §4, one for §5, then one review request.

**This handoff is immutable.** A correction comes as an amendment.

**The default does not change in this stage.** A new installation, a file with no theme and an unknown
value all still give Light. What a new installation starts with is RFC-087's Amendment A1, not yet
accepted.

## 1. The dependency (D7)

- `system-appearance` joins snora's features in `Cargo.toml`.
- Name every package the lockfile gains, with its licence and platform. Nothing else moves.
- `cargo deny` passes. In `deny.toml`, the three zbus-family entries now have one more path: mundy
  through snora. Correct their reasons.
- If a new package needs a licence or an exception not already allowed, **stop and report**.

## 2. The choice and the drawn theme (D1, D2)

- `ThemeChoice::System`, saved as `"system"`.
- `KnotraTheme::from_choice` takes the choice **and** the system's last answer. It stays the only
  constructor the app calls. The mapping to the four themes lives there, through snora's `resolve`
  with a light default.
- Settings → Theme lists it first. Text, approved: `settings.theme_system`, "Same as system" /
  「システムに合わせる」.

## 3. Reading the system (D3, D5)

- `appearance_changes()` joins `app::subscription`, always on, mapped to one new message.
- `AppState` keeps the last answer, starting as "no preference". The message stores it and rebuilds the
  theme. It does nothing else: no save, no status read, no focus change.
- `config_applied` takes the answer too, so start-up and "Read again" cannot forget it.
- knotra does not read iced's system theme.

## 4. Tests

- Each cell of D2's table; and each of the other four choices under every answer.
- `"system"` round-trips. Every older form loads as before.
- A new answer changes the theme only when the choice is Same as system.
- Choosing Same as system applies the last answer at once.
- "Read again" keeps the answer.
- With a window open and text typed, a new answer leaves focus and text as they were.

## 5. Texts for people

- `docs/src/guide/settings.md` and `docs/src/reference/config.md` name the new option. The default they
  state stays Light.
- CHANGELOG `[Unreleased]`:

```markdown
### Added — knotra can follow your system's look

Settings → Theme has a new first option, "Same as system". knotra is then light or dark as your
system is, and uses its high-contrast theme when your system asks for more contrast. It changes when
your system does. Your current theme is kept until you choose it.
```

## 6. Live, on Linux

knotra runs only through the session script, on a **private session bus with its own settings
service**. The real desktop's setting is never read or changed. snora's own test
`tests/system_appearance_portal.rs` shows such a service.

- **Captures,** English, 1280 × 720, the Dashboard, theme Same as system: light; dark; more contrast on
  each; no service at all. And Settings with the list open, in both languages, at 1280 × 720 and at
  800 × 600 with zoom 150 %.
- **A change while knotra runs,** with a window open and a control focused: before and after.
- **D6, measured:** with the system dark, ten starts. The time from the first drawn frame to the first
  dark one, and whether a light frame reaches the screen. Report the numbers. **If one does, build no
  remedy:** the rest of the stage is finished and filed, and the remedy is decided in the RFC.

Existing scenes and scripts name their theme, so the machine they run on cannot change them. The usual
privacy check applies to every image.

## 7. Ground rules

- No stash, reset, or reverting of tracked files in the shared checkout; a baseline is a scratch
  worktree with its own target directory.
- No private document is cited in anything tracked.

## 8. Report

The lockfile's gains; each test; D6's numbers; the image index; what was not run on a real macOS or
Windows; the test totals before and after, copied from the output; CI's run ids.
