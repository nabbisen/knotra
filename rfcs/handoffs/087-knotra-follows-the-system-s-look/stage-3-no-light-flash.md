# RFC-087 stage 3: no light flash at the start (Amendment A2)

**Baseline:** `origin/main` at `3d9ded8` or later. **Start after** RFC-075's `an-open-list-can-be-used.md`.

## 1. The change

- In `app::init`, after the settings are read: if the theme is **Same as system**, ask the system once, put
  the answer in the same state field the subscription fills, and build the theme from it. With any other
  theme, do not ask.
- `app::init` is the right place. iced calls it on the main thread, after the event loop exists and before the
  window. Not in `main`: on macOS that is too early.
- Use `mundy`'s `once_blocking`, for the colour scheme and the contrast only, with a limit of 100 ms.
  - On Linux the limit holds. On macOS and Windows `mundy` ignores it and answers directly.
  - `init` runs inside iced's runtime. Check that waiting there works, live, and with no session bus.
- One function turns `mundy`'s answer into snora's `SystemAppearance`. It gives what snora's own reader gives:
  light, dark, none; more contrast, or none. Read snora's `system.rs` and match it case by case.
- `mundy` becomes a direct dependency at the version in the lockfile, with the features already used there.
  The lockfile gains no package. The comment in `Cargo.toml` says it must move together with snora.
- The comments in `deny.toml` name the new path.

## 2. Tests

- The mapping, each case, and none for a value it does not know.
- Same as system asks; each of the four others does not. Put the question behind a function the test can
  replace.
- No answer: light, no banner, nothing saved. The later answer from the subscription then applies.
- The same answer twice changes nothing on screen.

## 3. Measure, as before

In a scratch worktree, release build, through the session script, with the private settings service:

| Case | Starts | Expected |
|---|---|---|
| dark system, empty workspace | 10 | no light frame |
| dark system, demo scene | 10 | no light frame |
| service that never answers | 10 | a light frame, at most about 100 ms later than today |
| no settings service | 10 | a light frame, no wait |

For each, the time from start to the first drawn frame, before and after the change. **If a light frame is
still drawn with a dark system, or the first frame comes much later than the limit explains, stop and
report.**

## 4. CHANGELOG

Nothing new: "Same as system" has not been released, so nobody has seen the flash.

## 5. Report

The table, the tests, `cargo deny`, the lockfile's difference, and the CI run with the jobs that ran, macOS and
Windows included. Say that the first frame was measured on Linux only.
