# RFC-082 handoff — Amendment A1: a label names its document

**RFC:** RFC-082, Amendment A1 (at the end of the RFC). Read it first.

**Start now.** It continues stage 1's scope (code, CI and config) on `main` at `f176041` or later.
Then **RFC-083 stage 2** follows, because this amendment also edits workflow comments.

Commit messages name "RFC-082 A1". The handoff's ground rules hold, and RFC-083 D1 applies: file as
soon as it is pushed, with the run id.

## 1. The 39 lines stage 1 left behind — first, by hand

- **List them:** in `git diff -U0 c57da0c bfdea51 -- crates .github`, every added line that holds
  `Amendment A<n>`, `§<n>`, `Handoff` or `Stage <n>` with no `RFC-` on it.
- **For each,** find the label's real document. It is in the removed line beside it, which you
  have.
  - **If it was a task's own amendment or section** ("Amendment A2 F1" of a task), it is private.
    Rewrite the comment to its reason in words, and drop the label.
  - **If it was a public RFC's** ("RFC-075 D2"), name the RFC.
- **Paste the list in the report,** each line as it was before stage 1 and as it is now.

## 2. Old numbered handoffs

- **Every "Handoff NNN"** (and "handoff NNN") in scope becomes the reason in words, or the RFC
  whose handoff it was (`RFC-NNN`), with the section dropped.
- **About 71 comment blocks.** Enumerate them with `git grep -i -E 'handoff 0?[0-9]{2,3}'`.

## 3. Every label is anchored

- **A comment block anchors its labels** (`Amendment A<n>`, `§<n>`, `D<n>`, `Stage <n>`,
  `Handoff §<n>`) when it, or the file's module doc (`//!`, or the leading `#` comments of a YAML or
  TOML file), names `RFC-NNN` or an `rfcs/` path.
- **Today about 189 blocks in 62 files are not anchored.** For each one, do one of:
  - name the RFC in the block (when the label is that RFC's);
  - add the RFC to the file's module doc (when the whole file follows one RFC);
  - rewrite it to its reason in words (when the label was private or cannot be traced).
- **Check by hand that each label belongs to the RFC that anchors it.** For example, a "D2" in a
  file whose module doc names RFC-075 must be RFC-075's D2. The guard cannot check that.
- **List the labels you could not trace.** I will supply the wording.

## 4. The guard learns the two forms

- **Extend `record_reference_guard`** with:
  - a numbered handoff, as one more pattern;
  - the anchoring rule of §3, checked per comment block and file module doc.
- **Plant one of each** and show it failing: an unanchored `Amendment A2` in a file with no RFC in
  its module doc, and a numbered handoff. Also show an anchored label passing.
- **Keep the guard's own source free** of what it looks for, as now.

## 5. Proof and report

- The comment-stripped diff shows only comments and messages changed, as in stage 1.
- The test list is unchanged.
- §1's list and §3's untraceable labels, pasted.
- One review request, filed as usual, with the run id.

## Also: tidy the checkout

The scratch worktree used for stages 1–2, and its branch `rfc-082/stages-1-2`, are still present
after the merge. Remove both with `git worktree remove` and `git branch -d`, and paste `git worktree list`.
**Leave `rfc-072/stage-1` and its worktree as they are.** It is parked on purpose (RFC-072's Target
says why).
