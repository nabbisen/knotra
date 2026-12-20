# RFC-082 handoff — Amendment A3: one rule for every label

**RFC:** RFC-082, Amendment A3 (at the end of the RFC). Read it first. **Start now,** from `main`
at `6ff0bfa` or later. Same scope, ground rules and commit-message form as A2 ("RFC-082 A3").

## 1. Backtick-quoted three-digit numbers

- **Enumerate** with ``git grep -n -E '`[0-9]{3}`'`` over the scope. Open every hit. Today there are
  six in comments: `atomic_write.rs`, `activity_strip.rs`, `conflict/tests.rs`,
  `shortcuts_overlay/tests.rs` and `notice.rs` (two).
- **Each is a private number.** Rewrite it to its reason in words, as in A2 §1.

## 2. Every capital-letter label is anchored

- **Enumerate** every comment block, and every file's module doc, that holds a standalone
  capital letter followed by one or two digits (`R22`, `S3`, `C1`, `A2` …). Keep the blocks that
  name no RFC and no `rfcs/` path, in the block or in the module doc. Today there are about 19 such
  blocks; the letters are R, A, S, C and F.
- **For each, as A1 §3:**
  - name the RFC that defines the label;
  - or rewrite it to its reason in words.
- **Check by hand** that the RFC you name defines that label.
  - RFC-081's S1–S6 are its safe operations.
  - RFC-035's R<n> are its requirements.
- **Paste the list,** each block before and after.

## 3. The guard

- **Replace the single-letter label shapes** (`D<n>`, `F<n>` after `A<m>`) with the general rule:
  a capital letter and one or two digits, standing alone as a word.
- **Exception:** `F1`–`F12` in a sentence that also has the word "key", "keys" or "bind". Show
  that `view.rs`'s "does not bind F6" still passes, in a file naming no RFC.
- **Add the backtick-quoted three-digit number** to the unconditional citations.
- **Plant and show failing:** an unanchored `S3`, an unanchored `R22`, and a backtick-quoted three-digit
  number (build it from parts, as the guard's own tests do).
- **Show passing:** an anchored `S3`, and a key `F6`.
- **Keep the guard's own source free** of what it looks for.

## 4. Proof and report

- **As in A2:**
  - the comment-stripped diff;
  - the unchanged test list, apart from the new guard tests;
  - §1's and §2's lists;
  - one review request, with the run id.
- **State in the report which commit each file was edited in.** A2's report listed two lines
  as edited that it had only checked. Name verified and edited lines separately.
