# RFC-082 handoff — Amendment A2: a bare number, or a finding label, is a citation too

**RFC:** RFC-082, Amendment A2 (at the end of the RFC). Read it, and Amendment A1's handoff, first.
**Start now,** from `main` at `aa0231f` or later. The scope is the guard's scope: `crates/`,
`.github/`, `.cargo/config.toml`, `about.toml`, `deny.toml` and `.gitignore`. Commit messages name
"RFC-082 A2". The ground rules of A1's handoff, and of RFC-083's A1 handoff, hold.

## 1. Bare document numbers

- **Enumerate** with `git grep -n -E '\b[0-9]{3} (F[0-9]|Finding|§)|`[0-9]{3}` (F[0-9]|Finding|§)|[0-9]{3} correcting'`,
  then open every hit. The patterns are a starting point, not the list: read the surrounding
  comment for other numbers of the same kind.
- **Trace each number** with `git log -S`, as in A1.
  - **A knotra review or task:** rewrite the comment to its reason in words.
  - **A public document of another project,** such as a snora RFC: name it in full, for example
    "snora RFC-NNN §n" with its real number.
- **Paste the list,** each line before and after.

## 2. Finding labels

- **Every `F<n>` and `Finding <n>` in scope** is checked as A1 checked `Amendment A<n>`. It is kept
  only when an RFC or `rfcs/` path is named in its block or in the module doc, *and* that document
  defines the finding. Otherwise rewrite it to its reason in words.
- **Not a label:** a key name such as `F6` (a keyboard key, as in `view.rs`). Leave those as they
  are, and list them.
- **Paste the list of labels kept,** each with the RFC or handoff file that defines it.

## 3. The guard

- **Extend `record_reference_guard`:**
  - the bare-number shapes of §1;
  - `F<n>` and `Finding <n>` in A1's label check;
  - `DEC-` and `N-` followed by a number.
- **Key names are not labels.** A keyboard key such as `F6` beside the word "key", or in a list of
  keys, must not trip it. Show how the guard tells them apart.
- **Plant one of each** and show each failing. Also show an anchored `F2` passing, and a key `F6`
  passing.
- **Keep the guard's own source free** of what it looks for.

## 4. Proof and report

- The comment-stripped diff shows only comments and messages changed.
- The test list is unchanged, apart from the new guard tests.
- §1's list and §2's lists, pasted.
- One review request, filed as usual, with the run id.
