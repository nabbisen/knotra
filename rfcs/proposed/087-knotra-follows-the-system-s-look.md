# RFC-087 - knotra follows the system's look

| Field | Value |
|---|---|
| Status | Proposed |
| Decided by | - |
| Priority | Medium - people set light, dark or more contrast once, in their system, and knotra ignores it |
| Effort | Small - one theme choice, one subscription, one text in two languages |
| Target | 0.39.0 |
| Related files | `Cargo.toml`, `Cargo.lock`, `deny.toml`, `crates/knotra-ui/src/{theme,i18n}.rs`, `crates/knotra-app/src/{app,config,message,state}.rs`, `crates/knotra-app/src/app/{misc,startup_banner}.rs`, `crates/knotra-app/src/view/settings.rs`, `docs/src/guide/settings.md`, `docs/src/reference/config.md` |
| Related RFCs | RFC-070 (the four themes; left this out of scope), RFC-079 (reading the settings file), RFC-086 (snora 0.72, which this needs) |

## Summary

Settings → Theme gains a first option, **Same as system**. With it, knotra is light or dark as the
system is, and uses its high-contrast theme when the system asks for more contrast. It changes when
the system changes, with no restart. New installations start with it. A theme already saved is kept.

## Problem

- **P1. knotra ignores a choice the person has already made.** Someone whose system is dark gets a
  bright window, and has to find the setting.
- **P2. The person who needs contrast most is helped least.** Their system already asks for more
  contrast. knotra has two themes for exactly that, and does not use them until they are found.
- **P3. A system that changes by time of day** leaves knotra bright at night.

## Design

### D1. One more choice, first in the list

- `ThemeChoice` gains `System`, saved as `theme = "system"`.
- Settings → Theme lists: **Same as system**, Light, Dark, High contrast light, High contrast dark.
- The other four mean what they mean today, whatever the system says.

### D2. What is drawn

With **Same as system**:

| The system says | No request for contrast | More contrast |
|---|---|---|
| light | Light | High contrast light |
| dark | Dark | High contrast dark |
| nothing, or no answer | Light | High contrast light |

- These are RFC-070's four themes. No new colours.
- **No answer is not an error.** Light is drawn, as in a new installation today, and nothing is shown.
- snora's `resolve` applies the system's answer to a light default. Its result is mapped to one of the
  four themes in `knotra-ui`, in one function, with a test for each cell above.

### D3. The system is read in one place

- `snora::system::appearance_changes()` is the only reader. knotra does not also read iced's.
- The subscription is always on, and `AppState` keeps the last answer. So choosing **Same as system**
  is right at once, with no wait. With any other choice the answer changes nothing on screen.
- The drawn theme is built from the choice **and** the last answer, in one function. Start-up, "Read
  again", a change in Settings and a change in the system all use it. "Read again" must not forget
  the answer.
- knotra changes nothing in the system, and sends nothing anywhere.

### D4. Who gets it

- **A new installation:** Same as system. This replaces 0.33.0's "a new installation starts in the
  light theme". Light remains what is drawn when the system does not say.
- **A settings file that names a theme:** that theme, unchanged. knotra writes every setting whenever
  one changes, so a saved "light" may never have been chosen. The file cannot tell. Keeping it means
  nobody's window changes colour because of an update.
- **A settings file with no theme, old or new:** Same as system. `dark_theme`, the older key, still
  means Dark or Light.
- **A value knotra does not know:** the default, with the existing banner.

### D5. While the window is open

- A change in the system changes the colours only. Focus, scroll position, an open window, typed text
  and a running operation are untouched.

### D6. The first moment

The system's answer arrives just after the window opens, so a person with a dark system could see a
light frame first. **This is measured before anything is built for it:** how long until the answer,
and whether a light frame is visible. If it is, the handoff stops and reports, and the remedy is
decided here as an amendment. No remedy is assumed.

### D7. Dependencies

- snora's `system-appearance` feature brings mundy. On Linux it is already in knotra's graph through
  iced. On macOS and Windows it is new.
- Every package the lockfile gains is named, with its licence. `cargo deny` passes. The three
  unmaintained-crate entries in `deny.toml` name every path that remains true.

## Texts (owner approval needed)

| Key | English | Japanese |
|---|---|---|
| `settings.theme_system` | Same as system | システムに合わせる |

CHANGELOG `[Unreleased]`:

```markdown
### Added — knotra follows your system's look

Settings → Theme has a new first option, "Same as system". knotra is then light or dark as your
system is, and uses its high-contrast theme when your system asks for more contrast. It changes when
your system does. New installations start with it. If you already use knotra, your theme is kept;
choose "Same as system" to follow your system.
```

The settings guide and the configuration reference name the new option and the new default, in the
same change.

## Alternatives

- **Follow the system for everyone, saved or not.** Rejected: an update would change the window of
  people who chose Light, and knotra cannot tell who did.
- **Follow light and dark, but not contrast.** Rejected: contrast is where following helps most.
- **A separate switch beside Theme.** Rejected: two controls for one thing, and one could contradict
  the other.
- **Say in Settings which theme is in use now.** Rejected: the window itself shows it.

## Requirements

- R1. A test for each cell of D2, and that each of the other four choices ignores every answer.
- R2. Tests for each case of D4, and a round trip of `"system"`.
- R3. Tests that a new answer changes the theme only when the choice is Same as system; that choosing
  it applies the last answer at once; and that "Read again" keeps the answer.
- R4. A test that a system change with a window open leaves focus and typed text as they were.
- R5. D6's measurement, on Linux.
- R6. Live on Linux, in an isolated session with its own settings service: light, dark, more contrast,
  no answer, and a change while knotra runs. The real desktop's setting is never touched.
- R7. macOS and Windows are covered by CI's build and tests. What was not run on a real system is said.
- R8. Existing captures and scripts name their theme, so the machine they run on cannot change them.
- R9. The gates, `cargo deny`, and CI green.

## Out of scope

- Following the system's language, text size, accent colour or reduced motion.
- New themes or colours.

## Owner inputs

1. **Accept**, with the text above.
2. **D4:** new installations follow the system, in place of always starting light.
