# RFC-084 - Headless UI tests, rendered in software

| Field | Value |
|---|---|
| Status | Implemented (v0.34.0: 44f13da, 278c4bd; v0.35.0: a0fe7fb), recorded after the fact |
| Priority | Medium - layout rules could be checked only by looking at a real window |
| Effort | Medium - one dev-dependency, one test harness, two guards, one Cargo setting |
| Decided by | The project owner, by handing over the work (2026-11-12 and 2026-11-26). Recorded on 2026-12-21 under RFC-082 D1 |
| Related | RFC-073 (calm by default, whose layout rules the first guard checks); RFC-082 (why this record exists) |

**This RFC was written after the work shipped.** The decisions below were made when the work was
handed over, without an RFC. RFC-082 D1 asks for one, so that the reasons are in the project.

## Problem

- **Whether a label fits its button could only be seen in a real window.** A capture needs a
  desktop session, takes minutes, and checks one language, theme, zoom and width at a time. Nothing
  ran it on every change.
- **Once the tests did render headlessly, they crashed on a developer's machine.** About one
  parallel run in four ended in `SIGSEGV`. iced's headless renderer, created with no backend named,
  tries wgpu first. wgpu starts a real Vulkan instance and touches the display, and many test
  threads doing that at once crash in the system's Vulkan loader. CI has no GPU, falls back to
  tiny-skia and never crashed. It therefore measured with a different renderer than a developer's
  machine did.

## Decisions

- **D1. A headless level, from iced's own simulator.** `iced_test` 0.14 (`Simulator`) is a
  dev-dependency of `knotra-app`. Tests build a view from an `AppState`, with no disk and no Git,
  then find, click and measure widgets in it.
- **D2. The harness draws with the application's fonts.** `Simulator`'s defaults use a font the
  application never uses and no icon font, so every width it measured was the wrong font's. The
  shared harness loads the system sans-serif (Noto Sans, which CI installs too) and knotra's icon
  font. It applies the zoom as the application does.
- **D3. The first guard: every label fits its control.** Every button and chip label, and every
  status count, lies inside its control with no clamping. This holds across both languages, zoom
  100 % and 150 %, window widths 800 and 1280, and selection mode. The simulator cannot enumerate
  every widget, so the guard checks the fixed list of catalog keys the view uses for those labels.
- **D4. Every headless renderer is tiny-skia, on every machine.**
  - Where knotra creates a renderer itself, it passes `Some("tiny-skia")`.
  - `Simulator` reads its backend from `ICED_TEST_BACKEND`. The workspace's `.cargo/config.toml`
    sets it under `[env]`. That reaches processes Cargo starts, not the `knotra` binary a user runs.
  - A guard fails if any renderer in `crates/` is created with `None`.
  - Local runs and CI now render, and measure, the same way.
- **D5. CI installs the fonts the guards measure with:** `fonts-noto-core` and `fonts-noto-cjk`.

## Rejected

- **Setting the variable with `std::env::set_var` at run time.** It is unsafe while other test
  threads run, which is exactly when it would be needed.
- **Letting tests use the GPU.** That brought the crash, and it measured differently from CI.
- **A pixel snapshot as a CI gate.** A hash of Japanese text depends on the installed CJK font, so
  it would differ on CI for reasons unrelated to knotra. That snapshot is an `#[ignore]`d test, run
  locally on demand.

## What shipped

- **v0.34.0:**
  - `44f13da`, the headless probe;
  - `278c4bd`, the font-faithful harness, the label guard and CI's fonts.
- **v0.35.0:** `a0fe7fb`, tiny-skia everywhere and the backend guard. No user-visible change, so
  neither release's CHANGELOG mentions it.
