# RFC-082 - knotra's record stands on its own

| Field | Value |
|---|---|
| Status | Implemented (main: `702bbfe`, `085d195`, `87ac2f3`, `2dfb295` for the record; `f176041`, `f4da5f8`, `6ff0bfa`, `757870f`, `baad887`, `e72b0da` for the code and the guard) |
| Decided by | The project owner, 2026-12-19: "Yes. Accepted." Scheduled ahead of the rest of 0.39.0 |
| Priority | High - the project's history, code comments and RFCs cite documents the project does not contain |
| Effort | Large - about 30 records, an index, the RFC index, two ROADMAP sections, the references in about 250 files, one guard |
| Target | 0.39.0, before its remaining features |
| Related | RFC 000 (lifecycle, companion handoffs, "Letting cross-references rot", "README integrity") |

## Summary

knotra's design record must be readable from the repository alone. Every decision has an RFC, and
every follow-up has a handoff beside its RFC. Code, CI files and RFCs cite only documents the
repository contains. A test keeps it that way.

## Problem

Measured on `main` at `9a0359b`:

- **P1. Commit messages cite documents outside the project.**
  - 107 commits cite 46 developer tasks (081–155).
  - 102 commit-message lines cite 59 internal reviews.
  - None of these documents is in the repository.
- **P2. Tracked files cite them too.** There are 484 "Task NNN" mentions in 170 files, 435
  "Review NNN" mentions in 176 files, and 212 private-folder paths in 101 files. Among them are 121
  source files, 30 of the 78 implemented RFCs, three workflows, `deny.toml`, `about.toml` and
  `.cargo/config.toml`. A comment that begins with a task number, then
  "a project's current name…", sends the reader to a document they cannot open.
- **P3. Work with no record.**
  - About 30 of those tasks either made decisions or followed up RFCs, and none has a tracked
    record. They cover library and toolchain upgrades, dependency and licence checks, the test
    layout, and product changes and fixes.
  - `ROADMAP.md` ends at v0.23.0.
  - `rfcs/README.md` lists no accepted RFC, though three are accepted, and stops its Done list at
    RFC-065.
- **P4. Nothing prevents a new private reference.**

## Design

### D1. The record is in the project

- **A decision gets an RFC.** Work recorded after the fact is filed in `rfcs/done/` with Status
  "Implemented (vX.Y.Z), recorded after the fact", and says so in its first paragraph. Related
  work shares one RFC.
- **A follow-up to an RFC** gets a handoff file in that RFC's `rfcs/handoffs/NNN-slug/` folder,
  named by its content.
- **A plain fix with no decision in it** needs only its CHANGELOG entry and an index row (D2).
- **Every record is written for the public.** It says what was decided, why, what was rejected, and
  what shipped (version and commits). It cites no private document and no personal detail.
- **`rfcs/README.md` lists every RFC in its folder's state** (RFC 000 "README integrity").

### D2. One index for what cannot change

- A table in `rfcs/README.md`, between the markers `<!-- commit-reference index -->` and
  `<!-- end commit-reference index -->`, maps each task and review number cited by a commit message
  to the tracked record.
- A reader of `git log` searches the number and finds the record. History is not rewritten.

### D3. Tracked files cite only tracked documents

A comment, workflow note or RFC states its reason in words, or names an RFC or handoff. It never
names a task, review, report, or private path.

### D4. The schedule is in `ROADMAP.md`

- Releases 0.24.0–0.38.0, each with its RFCs.
- The current release's plan: items in order, each with its status.

The fuller ROADMAP and CHANGELOG clean-up stays at the release cut.

### D5. A guard

- **A test in knotra-app** fails if any tracked text file contains:
  - the private folder's path, or the name of its request folder;
  - "Task NNN" / "Tasks NNN" / `task-NNN`;
  - "Review NNN" or "Report NNN" (any case, three digits).
- **Exempt:** the D2 index block, and `.gitignore`'s own entry that keeps the private folder out of
  the repository.
- **The guard's own source** builds these patterns from parts, so it never matches itself. No
  file is exempted by name; an exemption is a marked block or a stated line.
- **Scope:** it first covers code, CI and config. It is extended to `rfcs/`, `ROADMAP.md` and the
  rest once D1–D4 have cleaned them.

### D6. Commit messages cite the RFC and handoff

- Every handoff's checkout section says so.
- A commit message names, for example, "RFC-082 stage 1", never a private task.

## Order

1. This RFC; the D2 index and the 0.39.0 plan in `ROADMAP.md`; the RFC index made true.
2. Records (D1), newest release first, with `rfcs/` and `ROADMAP.md` cleaned (D3) as each release
   is recorded.
3. In parallel, the dev team's handoff: code, CI and config (D3), and the guard on that scope (D5).
4. The guard extended to everything (D5).
5. ROADMAP history (D4).

## Out of scope

- Rewriting git history.
- Publishing internal reviews or tasks.
- ROADMAP and CHANGELOG restructuring beyond D4.

## Security and privacy

- Removing the private paths also removes the names and titles of the owner's private files from
  the public repository.
- Every record gets the same privacy check as a published screenshot. Every path, name and time in
  it is read.

## Amendment A1 (2026-12-20): a label names its document

Found when reviewing stages 1–2. This applies D3 as written ("cites only tracked documents"), so it
needs no new decision. It makes the guard see two more forms of the same defect.

- **Old numbered handoffs.** 71 comment blocks cite "Handoff NNN". Those are the handoffs from
  before `rfcs/handoffs/` existed, and they are not in the repository either. Each becomes the
  reason in words, or the RFC it executed (`RFC-NNN`).
- **Labels without their document.** 189 comment blocks in 62 files cite `Amendment A<n>`, `§<n>`,
  `D<n>`, `Stage <n>` or `Handoff §<n>`, with no document named in the block or in the file's
  module doc.
  - Some were always ambiguous.
  - Some became wrong in stage 1: removing a task's name left its amendment's label behind, so it
    now reads like an amendment to whichever RFC the file names. 39 lines added in stage 1 are of
    this kind.
- **D3 now reads:** a label such as `D2`, `§3`, `Amendment A1` or `Stage 4` is anchored. That means
  an `RFC-NNN` or `rfcs/` path is named in the same comment block, or in the file's module doc, and
  the label belongs to that document.
- **D5 adds two checks:**
  - "Handoff" followed by a number fails;
  - a comment block holding a label fails unless that block, or the file's module doc, names an
    `RFC-NNN` or an `rfcs/` path.

  A guard cannot tell whether an anchored label belongs to the RFC it names. So the 39 lines from
  stage 1, and every label in the 62 files, are also checked by hand.

## Amendment A2 (2026-12-21): a bare number, or a finding label, is a citation too

Found while reviewing CI work, from a note by the dev team. Like A1, this applies D3 as written and
adds no decision.

- **Bare numbers.** Removing "Review" before a number left the number behind. About a dozen
  comments in code still cite private reviews this way: a three-digit number followed by `F<n>`,
  `Finding <n>` or `§<n>`, sometimes in backticks, or "NNN correcting NNN".
- **Finding labels.** `F<n>` and `Finding <n>` name a finding of a review. They are labels in A1's
  sense: anchored only when an RFC or `rfcs/` path is named in the block or module doc, *and* that
  document defines the finding.
- **Old decision identifiers.** `DEC-NNN` and `N-NN` name documents this repository does not hold.
- **D5's guard learns all three:**
  - a three-digit number directly followed by a section or finding label, or written
    `` `NNN` `` before one;
  - `F<n>` and `Finding <n>` join A1's label list;
  - `DEC-` and `N-` followed by a number.

## Amendment A3 (2026-12-21): one rule for every label, not one letter at a time

A1 listed label shapes (`D<n>`, `§<n>`, `Amendment A<n>`, `Stage <n>`). A2 added `F<n>` and
`Finding <n>`. Each time, the next letter stayed out: `S<n>`, `R<n>` and `C<n>` labels are still
unanchored in code, and so is a backtick-quoted three-digit number, the form a private review
number takes once its keyword is gone. Like A1 and A2, this applies D3 as written.

- **D5's label rule becomes general.** Any single capital letter followed by one or two digits,
  standing alone as a word in a comment, is a label. It is anchored as A1 says: an RFC or `rfcs/`
  path in its block or its module doc, and that document defines it.
- **The one exception is a function key** (`F1`–`F12`), in a sentence that names it as a key.
- **A backtick-quoted number of exactly three digits in a comment is a citation.**
- The enumerated single-letter shapes of A1 and A2 are replaced by this rule. The multi-word shapes
  (`Amendment A<n>`, `Stage <n>`, `§<n>`, `Handoff §<n>`, `Finding <n>`) stay.

## Amendment A4 (2026-12-29): the guard reads every tracked file, and across line ends

`rfcs/`, `ROADMAP.md` and the rest are clean, so Order step 4 is due. Like A1–A3, this applies D3
and D5 as written.

- **Scope:** every file Git tracks. The list comes from Git itself, not from a list of folders, so
  a new folder is covered the day it is added. The exemptions stay D5's two.
- **A citation split over two lines is a citation.** Three comments in code still cite a private
  review this way, and the guard reads one line at a time.
- **"Request NNN"** joins the keywords. One comment in code cites a private request.
- **A1–A3's label rule stays for comments in code and configuration.** In a Markdown document a
  label such as `D2` normally belongs to the document itself, and a reader can see which one it is.
