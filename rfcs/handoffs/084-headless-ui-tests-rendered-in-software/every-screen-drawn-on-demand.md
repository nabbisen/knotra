# RFC-084 handoff — every screen, drawn on demand

RFC: `rfcs/done/084-headless-ui-tests-rendered-in-software.md` (D1, D2, D4, and its rejected pixel
snapshot in CI). For: `ROADMAP.md`, 0.39.0 item 8, the whole-app review, part 2.
Issued 2026-12-29. **Immutable.**

**Start now,** from `origin/main`. One commit of test code, then the images. One report.
**No change to the application, no text change, no CHANGELOG entry.**

## Why

The whole-app review reads every screen in every state a user can meet, against one question: can
the user tell what happened, why, and what to do next? The first part was drawn by code that was
thrown away, so nothing can draw the screens again. States were also missed, because the list of
states was made by hand.

This handoff keeps the drawing in the repository and lets the compiler keep the list complete. The
same command then serves every later release.

**You draw; the review judges.** Fix nothing you see. Write it down (§6).

## 1. The catalogue

A new test module in `crates/knotra-app/src/tests/`, laid out as the test-layout rules ask. Each
entry has a short file name (`get-latest-done-some-failed`) and a function that builds its
`AppState`.

- **Reuse what exists:** the builders behind `squeeze_guard::scenes()` and
  `dialog_footer_guard::cases_for_squeeze_check()`. Write a new builder only for a state none of
  them gives.
- **Do not add the new entries to `scenes()`.** Two guards run over that list on every change. What
  they would find is part of the review, not of this commit.
- **Build a state as the application does,** through `app::update` where a message leads there. Use
  direct assignment only for a state that a background result sets, with that result's real type.
- **Neutral content only:** invented project names, paths under `/tmp/knotra-demo`, fixed times.
  No disk, no Git, no environment is read into a picture.

## 2. The compiler keeps it complete

For each of these types, one `match` **with no `_` arm** maps every variant to the entry or entries
that show it, or to a written reason why no user can see it:

- `Screen`, `Layer`, `AddProjectStep`, `SearchPhase`, `SearchStopReason`;
- `SyncPhase`, `FreezerPhase`, `ContextPhase`, `ChangelogPhase`, `RecentCommitsPhase`,
  `ConflictPhase`, `ConflictOutcome`, `LoadPhase`, `TopologyPhase`;
- `WorkspaceNameError`, `RetryUnavailableReason`;
- in `knotra-vcs`: `ProjectOperationOutcome`, `RetryExclusionReason`, `SmartPullSkipReason`,
  `FreezeBlocker`, `FreezeOutcome`.

**Two types cannot be matched this way:** `RecoverySituation` and `GitOperation` are
`#[non_exhaustive]`, so a match outside `knotra-vcs` needs a `_` arm. Do not change them for this.
List their variants in the catalogue by hand, each with the picture that shows it, and say in a
comment that the compiler does not check these two lists. Every next-step sentence is in at least
one picture, in the window where a user meets it.

One picture may serve several variants: one Get latest plan can show every skip reason.

**An ordinary test, run on every change,** checks that every name the matches give is in the
catalogue, that every entry builds, and that no two entries share a name. It draws nothing, so it
stays fast.

## 3. The states that no type names

The catalogue also holds at least these:

| Where | States |
|---|---|
| First screen | no projects yet, with the theme list closed and open |
| Dashboard | several groups with one closed; every status at once; while refreshing; nothing matches the filter; the Arrange panel open; selection mode with nothing ticked, some ticked, and one ticked but hidden |
| Detail panel | a healthy project; a project in trouble; **open over History, and over Settings** |
| Get latest | the plan; the result with all done, some failed and some skipped, details closed and open |
| Save a release point | the empty name; a name that is not allowed; every blocker; ready; running; the four results; the result with details open |
| Change work area | the list; nothing found; the confirmation, with and without uncommitted changes; done; **failed, details closed and open** |
| Generate notes | collecting; ready; nothing to say |
| Resolve | files left; Git and Jujutsu; ready to finish; the stop confirmation; stopped; failed |
| History | empty; the list; one entry open with a failure, a next step whose sentence wraps, and its commands; a file that cannot be read |
| Settings | top; scrolled to the end; Advanced open; the theme list open |
| Palette | open with a highlighted result; a search with no result |
| Shortcuts | the sheet |
| Workspaces | the menu; create, rename and delete, with each name error |
| Projects | add, all three steps, with everything already added and with nothing found; remove |
| Strips and banners | the undo strip; each result strip; each start-up banner, details closed and open |

If a state in this table cannot be reached by a user, say so in the catalogue in one line.

## 4. The drawing

An `#[ignore]`d test, as RFC-084 has for its other picture:

- it draws the whole application view through the shared harness (`headless.rs`);
- **setting A:** English, 100 %, Light. **Setting B:** Japanese, 150 %, Dark. Both at 1280 × 720.
  The guards already cover the small window; B is the hardest case for reading;
- it writes to the folder named by one environment variable, `KNOTRA_SCREENS_DIR`. Without it the
  test fails with a sentence that says so. The path must be absolute, and the folder must exist and
  be empty. The test never deletes anything;
- files are `a/NN-<name>.png` and `b/NN-<name>.png`, and it writes `index.md`: number, name, which
  variants the picture shows;
- split it (by setting, for example) so the parts run side by side, within the machine's rules.

Put the command in the module's doc comment, in one line that can be copied.

## 5. Two pictures from the real window

**Question: does the drawn picture look like the window a user gets?** Two live captures with
`gui-session.sh`, setting B: the dashboard, and Get latest's plan. Place each beside the drawn
picture of the same screen, and say what differs. Content may differ; fonts, sizes, colours,
borders and spacing should not.

If they do differ, report it and stop before drawing the rest.

## 6. Proofs, checks and report

- **Show the ordinary test failing:** a name in a match with no entry; two entries with one name.
- **Show the compiler refusing** a new variant: add one to `ChangelogPhase` in a scratch worktree
  and paste the first error line.
- Local: format, then clippy and tests of `knotra`. CI runs the full matrix. Say how long the
  ordinary test takes, and how long the drawing takes.
- **Privacy, every picture:** the chunk check (`IHDR`, `IDAT`, `IEND` only, nothing after), by a
  script. Every path, name and time on screen, listed per picture. No home folder, no user name,
  no host name.
- **Look at every picture once** and check that it shows what its name says. A wrong picture is
  worse than a missing one.
- **Copy the pictures out of the scratch worktree** into the project's evidence folder before you
  remove it. They are not committed.
- The checkout is shared: no `git stash` in any worktree, no `git reset`, no file moves. Commit only
  your own paths. The message cites "RFC-084, every screen drawn on demand". No AI attribution.

The report gives the commit, the CI run's id, the folder and the index, §5's comparison, the states
no user can see with their reasons, and what looked wrong to you, with the picture's number.
