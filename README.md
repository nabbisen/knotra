# knotra

[![License](https://img.shields.io/github/license/nabbisen/knotra)](https://github.com/nabbisen/knotra/blob/main/LICENSE)

A VCS-agnostic tool for inspecting, organizing, and visualizing changes. Git and Jujutsu supported.

![knotra's dashboard, grouping six repositories by what needs attention: one needing a merge resolution, three in progress with uncommitted changes, local commits, or an available update, and two up to date](https://raw.githubusercontent.com/nabbisen/knotra/main/docs/src/images/dashboard.png)

---

## Overview

knotra is a local-first GUI application for developers and release managers
who work across multiple Git and Jujutsu (jj) repositories simultaneously.

It solves the problem of keeping your multi-repo workspace coherent: knowing
which repos are behind, which have uncommitted changes, and performing bulk
operations — checking for updates, changing work area, saving release points —
safely, with release points saved to every repo or none.

---

## Why knotra?

| Situation | Without knotra | With knotra |
|---|---|---|
| "Are all my repos up to date?" | `cd` into each, run `git status` | Dashboard shows it instantly, row by row |
| "Update everything safely" | Manual loop, forget dirty repos | Get latest safely, with a dirty-state guard |
| "Tag v1.2.3 across 8 repos" | Run tag command 8 times, pray | Save release point validates, tags every repo or none, undoes on failure |
| "What went wrong during the last release?" | Search terminal history | History screen with per-project logs |

---

## Install

- **Windows:** the Microsoft Store (search for "knotra"), or the Windows zip from
  [GitHub Releases](https://github.com/nabbisen/knotra/releases).
- **Linux:** the Linux archive from [GitHub Releases](https://github.com/nabbisen/knotra/releases).
  It includes knotra's desktop entry and icon.
- **macOS:** the macOS zip from [GitHub Releases](https://github.com/nabbisen/knotra/releases).
  knotra is not signed by Apple, so macOS stops it the first time you open it. To allow it, try
  to open knotra once, then go to **System Settings → Privacy & Security** and click
  **Open Anyway** (Apple shows it for about an hour after the attempt). See Apple's
  [Open a Mac app from an unknown developer](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac).
- **Any system with Rust:** `cargo install knotra`. This builds knotra on your own computer, so
  macOS does not ask you to allow it.

---

## Quick Start

```sh
# Build from source (requires Rust 2024 edition / rustc ≥ 1.95)
cargo build --release -p knotra

# Run
./target/release/knotra

# The first run creates ~/.config/knotra/config.toml with defaults.
# Add your repositories via the Dashboard's "Add project folder" button — point it at one
# repository, or a folder of them, and choose which to add.
```

Dependencies are checked with `cargo-deny`: security advisories (the RustSec database),
licences, and sources.

---

## Features / Design Notes

- **Dashboard**: every registered project as a row — auto-grouped by how much attention they need (Needs help / In progress / All set).
- **Get latest safely**: one click, from the Dashboard's toolbar or the Command palette, opens a plan for every project — no selection needed. The plan shows what will happen, with a dirty-repo guard, before anything changes. Select a few projects instead to limit it to those.
- **Change work area**: switch branch / change-set across projects from a single modal (`Ctrl+K` or the selection bar).
- **Save release point**: cross-repo tag/bookmark creation that reaches every repo or none, undoing automatically on failure — opens as a modal from the selection bar (`Ctrl+T`).
- **History**: searchable operation log, times shown in your own time zone, with copy-paste-friendly command output.
- **Accessible by Default**: every control is reachable by keyboard, sufficient contrast, labels on all status indicators.
- **Transparent**: every operation logs the VCS commands it executed and their output.
- **Local-first**: no cloud sync, no telemetry, no required external services.

---

## For more detail, see our full documentation

> docs/ — mdBook source (run `mdbook serve docs` to browse locally)

Key chapters:
- [Introduction & Features](docs/src/introduction.md)
- [Quick Start Tutorial](docs/src/quickstart.md)
- [Architecture](docs/src/contributing/architecture.md)
- [Contributing](.github/CONTRIBUTING.md)
