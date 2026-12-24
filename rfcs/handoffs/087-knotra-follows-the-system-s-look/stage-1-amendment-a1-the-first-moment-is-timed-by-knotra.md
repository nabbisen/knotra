# RFC-087 stage 1, Amendment A1: the first moment is timed by knotra itself

**Amends:** `stage-1-same-as-system.md` §6 and §8. **Baseline:** `origin/main` at `1d8a80e` or later.
**Start now.** A measurement and two facts. It commits nothing.

## 1. D6, measured from the inside

Pictures from outside came 1.4 s or more after the start. A short light flash would be over by then, so
the question is still open.

- In a **scratch worktree** with its own target directory, add temporary log lines with one clock:
  - each time the window is drawn, whether the theme is light or dark;
  - when `SystemAppearanceChanged` arrives, and with what.
- If "drawn" and "on screen" can differ, say which one is logged.
- Build it in **release** mode. Run it only through the session script, on the private settings service.
- Twenty starts with the system dark: ten on an empty workspace, ten on the demo scene.
- Report for each: the time from the first drawn frame to the first dark one, and how many light frames
  were drawn.

**Any light frame drawn before the first dark one is the finding.** Report it and build no remedy: the
RFC decides that.

## 2. The packages, by platform

The lockfile gained no package, because mundy was already in it for Linux. Say what is newly
**compiled** on macOS and on Windows: each package, its features and its licence. `cargo tree --target`
shows it without building.

## 3. A run that skipped its tests proves nothing about the code

A commit that changes only documentation runs only the documentation job. When a report says CI passed,
it names the run **and the jobs that ran**. For a code change, that includes the macOS job, or says that
it has not run.

## 4. Report

§1's table and §2's list. The scratch worktree and its target directory are removed.
