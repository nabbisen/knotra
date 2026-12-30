# RFC-084 handoff — every screen, drawn on demand: Amendment A1, a picture shows what its name says

Amends [`every-screen-drawn-on-demand.md`](every-screen-drawn-on-demand.md). Issued 2026-12-30.
**Immutable.**

**Start now,** from `origin/main`. One commit of test code, then the images. One report.
**No change to the application, no text change, no CHANGELOG entry.**

## Why

The catalogue, its compiler-checked lists and the drawing are right, and stay as they are. But some
pictures do not show what their name says, and some states of §3 are neither drawn nor explained. The
same command serves every later release, so a wrong picture would be read as the truth each time.

## 1. The language is set before the state is built

`render_entry` builds the state, and then sets the catalog. Some texts are stored in the state when
it is built, so they stay English in setting B: `palette-highlighted`, `resolve-operating`, and the
four `workspace-*-error-*` pictures. The application sets the language first, and has no such defect.

Give each builder its language, theme and zoom before it builds, by the smallest change that reaches
the reused fixtures too. A fixture that writes a sentence by hand takes it from the catalog.

**Proof:** a test that fails when a text shown in setting B is an English catalog text whose Japanese
differs. Show it failing on today's order.

## 2. Pictures that do not show their name

| Picture | Today | It must show |
|---|---|---|
| `settings-advanced-open` | Advanced is below the window's end | the open Advanced part (scroll to the end) |
| `get-latest-done-details-open` | "Hide details", and no details | a failed project with its step, its reason and its commands |
| `get-latest-done-some-failed`, `-some-skipped` | a failed project with no step under it, which the application never produces | the step, as production gives it; the skipped project with its reason |
| `get-latest-pull-running` | "0 of 0 done" | a plan with projects done, running and waiting |
| `history-retry-exclusions` | the entry closed, so no reason is visible | the entry open, with the four reasons |
| the four `result-strip-retry-unavailable-*` | all named "Get latest" | the operation each reason belongs to |
| `dialog: conflict resolve, many files` | no project kind, so "available for Git projects only" under every file | a Git project |
| the other Resolve pictures | an identifier as the project's name | a project with a name |
| the three `dialog: changelog` pictures | no workspace, so no project list | a workspace with projects, some chosen |
| `release-point-done-rolled-back` | only the failed project | also a project that was saved and then undone |

`dialog: changelog Ready` also shows the time of the drawing. Every time on screen is a fixed time.

If a reused fixture must stay as it is for its own guard, add an entry and leave the guard's one out
of the catalogue.

## 3. States of §3 that are missing

Draw each, or say in the catalogue in one line why no user can reach it:

- Save a release point: the empty name; a name that is not allowed; the result with details open;
- Generate notes: nothing to say;
- Resolve: ready to finish;
- the start-up banner with details closed.

## 4. Checks and report

- Local: format, then clippy and tests of `knotra`. CI runs the full matrix.
- Draw both settings again into a new folder beside the first evidence folder. The first set stays as
  it is. The pictures are not committed.
- The chunk check on every picture, by script.
- **Compare each picture with its name, one by one,** and list in the report every pair of pictures
  that are byte for byte the same, with the reason.
- The first handoff asked for the time the ordinary test and the drawing take. Give both.
- The checkout is shared: no `git stash` in any worktree, no `git reset`, no file moves. Commit only
  your own paths. The message cites "RFC-084, every screen drawn on demand, Amendment A1". No AI
  attribution.
