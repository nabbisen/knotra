# RFC-082 handoff — Stage 3, Amendment A1: what the guard still lets through

To: `rfcs/handoffs/082-knotra-s-record-stands-on-its-own/stage-3-the-guard-reads-every-tracked-file.md`
§2. Issued 2026-12-29. **Immutable.**

Stage 3 (`b2f0463`, `baad887`) is approved. Two small holes remain, both found by running the
guard's own functions on planted files. **Start now,** from `origin/main`. One commit, one short
report. No CHANGELOG entry.

## 1. An unreadable file passes in silence

`violations_in_file` returns "no violations" for **every** read error. Stage 3 allows that only for
a file missing from the working tree.

- Skip only `ErrorKind::NotFound`.
- Any other read error is a violation that names the file and the error, as a non-UTF-8 file is now.
- **Planted test:** give the function the path of a folder. Reading a folder fails with another
  error on all three systems, so the test needs no file permissions.

## 2. Marks between the keyword and its number

Each of these passes today. `K` stands for a keyword and `NNN` for three digits:

| Where | Text |
|---|---|
| one line | ``K `NNN L1` `` |
| one line | `K #NNN`, `K **NNN**` |
| two lines | `/// (K`, then ``/// `NNN L1`).`` |
| two lines | `> > … K`, then `> > NNN` |
| two lines | `**K**`, then `NNN` |

The rule for both checks:

- after a keyword, ignore any run of spaces, backticks, `*` and `#` before the number;
- for a split citation, first ignore **every** leading comment or quote mark of the next line, not
  only the first;
- a keyword still ends its line when only backticks or `*` follow it.

The floor of three digits and the word boundary before the keyword stay as they are. I searched
all tracked text files with this rule: it finds nothing, so nothing else needs to change.

**Planted tests,** built from parts: every row of the table fails. The present passing cases still
pass, and so does ``K `word` ``.

## 3. Proof, checks and report

- Show each new test failing on the present code first. Paste its first failure line.
- Local: format, then clippy and tests of `knotra`. CI runs the full matrix.
- **For the baseline, do not use `git stash`, in a scratch worktree either.** All worktrees of a
  repository share one stash list, so a stash made in one shows up in the shared checkout. Check
  out the older commit there, or keep a patch file.
- Commit only your own paths. The message cites "RFC-082 stage 3 Amendment A1". No AI attribution.
- The report gives the commit, the proofs and the CI run's id. RFC-082 closes when it is approved.
