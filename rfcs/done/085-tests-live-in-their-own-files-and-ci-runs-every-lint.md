# RFC-085 - Tests live in their own files, and CI runs every lint

| Field | Value |
|---|---|
| Status | Implemented (main, for 0.39.0: 87f67bf; 77f489f..1797be4; 943fd5b..c398e0d; 9a0359b), recorded after the fact |
| Priority | Medium - the project owner's development rules changed, and the code and CI did not yet follow them |
| Effort | Large - every inline test module in three crates moved, 22 guards changed, one new guard |
| Decided by | The project owner's development rules (2026-12-16), carried out by handed-over work. Recorded on 2026-12-21 under RFC-082 D1 |
| Related | RFC-083 (CI runs what a change needs, which reorganised these CI steps next); RFC-082 (why this record exists) |

**This RFC was written after the work was merged.** The decisions below were made when the work was
handed over, without an RFC. RFC-082 D1 asks for one, so that the reasons are in the project.

## Problem

- **The owner's rules for Rust development changed on 2026-12-16.**
  - Tests live in a sibling `foo/tests.rs`, never inline in the implementation file.
  - No `mod.rs`.
  - A test file stays under 1000 lines.
  - CI runs the full set of checks; a local machine runs only what a change needs, at low
    priority.
- **The code had inline test modules everywhere,** and each of knotra's 22 source guards walked
  the source tree in its own slightly different way.
- **CI did not run everything a reviewer relied on.** Clippy ran without `--locked`, the dead-code
  check ran only on a developer's machine, and so did `mdbook build`.

## Decisions

- **D1. Tests in their own files.**
  - Every inline `#[cfg(test)] mod` in the three crates moved to a sibling file, and every test
    module is named `tests`.
  - A test file over 1000 lines is split.
  - `mod.rs` files were renamed to the 2018 form.
- **D2. A guard keeps the layout.** `test_layout_guard` fails on an inline test module, a `mod.rs`,
  or a test file over 1000 lines, in every crate's `src/` and `tests/`.
- **D3. One rule for "an implementation source file".**
  - Every guard that scans source code uses one function: every `.rs` file except `tests.rs` and
    anything under a `tests/` directory.
  - `knotra-app` and `knotra-vcs` keep byte-identical copies of it, and a test checks that they
    match.
- **D4. CI runs every lint:**
  - `clippy --locked`;
  - the dead-code check (`--force-warn dead_code`, failing on any "never used");
  - `mdbook build docs`, with the mdbook download's SHA-256 checked before it is unpacked.

## Rejected

- **Keeping some inline test modules as exceptions.** The rule has none, and one exception would
  have needed its own guard clause.
- **Letting each guard keep its own file walk.** Two walks disagreed about which files were tests.
  One function cannot disagree with itself.

## What shipped

- On `main`, for 0.39.0:
  - `87f67bf`: D4's CI steps;
  - `77f489f`..`1797be4`: D1 and D2, nine commits;
  - `943fd5b`..`c398e0d`: the SHA-256 check, test modules named `tests`, and D3 across 22 guards,
    nineteen commits;
  - `9a0359b`: one clippy fix.
- There is no user-visible change. RFC-083 then moved the docs check into its own job.
