# RFC-087 - knotra follows the system's look

| Field | Value |
|---|---|
| Status | Done (`edfa869`, `25260ad`, `1d8a80e`, `3d9ded8`, `b263fb5`); 0.39.0. With Amendment A1 (the first screen asks for the theme), and Amendment A2 (no light flash at the start) |
| Decided by | project owner, 2026-12-23 - "Accepted on the others."; Amendment A1, the same day - "Yes. Accepted."; Amendment A2, 2026-12-26 - "RFC 087 amendment and 088 draft are accepted." |
| Priority | Medium - people set light, dark or more contrast once, in their system, and knotra ignores it |
| Effort | Small - one theme choice, one subscription, one text in two languages |
| Target | 0.39.0 |
| Related files | `Cargo.toml`, `Cargo.lock`, `deny.toml`, `crates/knotra-ui/src/{theme,i18n}.rs`, `crates/knotra-app/src/{app,config,message,state}.rs`, `crates/knotra-app/src/app/{misc,startup_banner}.rs`, `crates/knotra-app/src/view/settings.rs`, `docs/src/guide/settings.md`, `docs/src/reference/config.md` |
| Related RFCs | RFC-070 (the four themes; left this out of scope), RFC-079 (reading the settings file), RFC-086 (snora 0.72, which this needs) |

## Summary

Settings → Theme gains a first option, **Same as system**. With it, knotra is light or dark as the
system is, and uses its high-contrast theme when the system asks for more contrast. It changes when
the system changes, with no restart. A theme already saved is kept. What a new installation starts
with is Amendment A1.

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

- **A new installation:** Light, as since 0.33.0, until stage 2 (Amendment A1) changes it.
- **A settings file that names a theme:** that theme, unchanged. knotra writes every setting whenever
  one changes, so a saved "light" may never have been chosen. The file cannot tell. Keeping it means
  nobody's window changes colour because of an update.
- **A settings file with no theme:** the default, as a new installation. `dark_theme`, the older key,
  still means Dark or Light.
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
### Added — knotra can follow your system's look

Settings → Theme has a new first option, "Same as system". knotra is then light or dark as your
system is, and uses its high-contrast theme when your system asks for more contrast. It changes when
your system does. Your current theme is kept until you choose it.
```

The settings guide and the configuration reference name the new option, in the same change.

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

## Stages

1. "Same as system": D1 to D7. Handoff: `rfcs/handoffs/087-knotra-follows-the-system-s-look/`.
2. Amendment A1: the welcome screen, and the new default.
3. Amendment A2: the system is asked before the window opens.

## Amendment A1 - the first screen asks for the theme

**Status: Accepted** by the project owner, 2026-12-23. The owner had asked, 2026-12-23: "How about asking user to choose at the startup?"

### The problem

No default is right for everyone. Some people want dark, some light, and some have already told their
system. A new person should not have to find Settings to say so.

### The design

- **The welcome screen asks.** Under "Add project folder" stands one quiet line: **Theme**, with the
  same list as in Settings, and below it "You can change this later in Settings."
- **It starts as Same as system.** So the first window already matches the system where the system
  says, and is light where it does not. One choice changes it, at once, and it is saved.
- **It blocks nothing.** A person who ignores it can add a project straight away. "Add project folder"
  stays the only filled button and the control Tab reaches first.
- **It is the same setting,** not a second one: the same list, the same order, the same saved value.
- **It is there whenever the welcome screen is,** which is when the workspace has no projects. knotra
  keeps no record of having asked.
- **The default becomes Same as system** for a new installation and for a settings file that names no
  theme. A saved theme is kept (D4).
- RFC-073 D1 left the welcome screen with its message and its button alone, to keep the toolbar off an
  empty dashboard. The toolbar stays off. This one line is added on purpose.

### Texts (owner approval needed)

| Key | English | Japanese |
|---|---|---|
| `settings.theme_label` (exists) | Theme | テーマ |
| `plain.empty.theme_later` | You can change this later in Settings. | あとから「設定」で変更できます。 |

### Alternatives

- **A question that must be answered before knotra opens.** Rejected: it stands between a new person and
  the program, and asks before they have seen what they are choosing for.
- **Always start dark, or always light.** Rejected: either is wrong for many people, and most have
  already told their system.

### Requirements

- The welcome screen fits at 800 × 600 with zoom 150 %, with the list open, in both languages.
- By keyboard: Tab goes from "Add project folder" to the theme, and choosing leaves focus on it.
- A new installation that never touches it saves nothing for it by itself.
- The guide's first-start page shows it.

## Amendment A2 - no light flash at the start

**Status: Accepted** by the project owner, 2026-12-26.

### What was measured

D6 asked for a measurement first. In 20 of 20 starts with a dark system, knotra drew one light frame, then
turned dark 22 to 43 ms later. Measured on Linux, inside knotra. A person who chose dark sees a flash.

### The design

- With **Same as system**, knotra asks the system **before the window opens**, and draws the first frame with
  the answer.
- **It never waits long.** On Linux the wait ends after 100 ms; the first frame is then light, as today, and
  the answer applies when it comes. macOS and Windows answer directly.
- With any other theme, knotra does not ask first, and the start is unchanged.
- The one subscription (D3) stays the reader for everything after that. Both go through the same library, so
  they cannot disagree about what the system says.
- The question is asked in knotra's own start function, after the event loop exists. On macOS the
  application object must be the event loop's, so it may not be asked earlier.
- knotra names `mundy` as a direct dependency, at the version snora already brings. The lockfile gains no
  package.

### Alternatives

- **Accept the flash.** Rejected: it comes at every start, for exactly the people this feature is for.
- **Keep the last answer in a file.** Rejected: wrong on the first start and after every change, and knotra
  would save something nobody chose.
- **Open the window hidden.** Rejected: Wayland has no such thing.

### Requirements

- The same measurement again, 20 starts: no light frame when the system is dark.
- The time to the first frame, before and after, with an answer and with a service that never answers.
- A test that no other theme asks, and that no answer means light.

## Owner inputs

None open.
