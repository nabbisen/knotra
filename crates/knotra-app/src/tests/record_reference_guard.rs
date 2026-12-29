//! RFC-082 D5: a tracked code, CI or config file cites no private
//! document — no developer-task number, no internal-review or -report
//! number, and no path naming the owner's private working folder or its
//! request folder. Each of those is a document the repository does not
//! contain; a comment that cites one sends the reader somewhere they
//! cannot open. The fix is either to drop the citation (the point already
//! stands on its own), restate it in plain words, or point at a public
//! RFC or handoff instead (RFC-082 D3).
//!
//! RFC-082 D5 exempts two things, each matched structurally rather than
//! by file name: the one block in `rfcs/README.md` that exists to record
//! these very numbers (D2), and the one line in `.gitignore` that keeps
//! the private folder out of the repository at all. Everything else in
//! either file, if either is ever brought into scope, is still checked.
//!
//! **Scope:** every file Git tracks, repository-wide — RFC-082 Order
//! step 4 (Amendment A4). The file list comes from `git ls-files`
//! itself, not a fixed set of folders, so a folder added after this
//! comment is covered the day it exists. The citation check (§1) reads
//! every tracked file's own text; the label check (§3) still only ever
//! looks at comment lines in `.rs`, `.toml` and `.yaml`/`.yml` files —
//! a label in a Markdown document normally belongs to the document
//! itself, readable by anyone who opens it.
//!
//! **Self-matching:** this guard's own source never spells out, as one
//! contiguous piece of text, any of the things it looks for — not the
//! keyword-plus-number shapes, and not the private folder's own name.
//! Every one of those is assembled at runtime from smaller pieces that do
//! not themselves look like a match, so a plain text search of this file
//! (which is itself in scope) finds nothing, and the planted-violation
//! tests that prove each shape is actually caught build their fixture
//! text the same way.
//!
//! **RFC-082 Amendment A1 (2026-12-20)** adds two more checks, both scoped
//! the same way:
//!
//! - **§2: an old, pre-`rfcs/handoffs/` numbered handoff citation**
//!   (`Handoff` plus a number) is exactly as private as a developer-task,
//!   internal-review or internal-report number, and is caught the same
//!   way, by the same function.
//! - **§3: a label names its document.** `Amendment A<n>`, `§<n>`, a bare
//!   `D<n>`, `Stage <n>`, and `Handoff §<n>` are shorthand for a specific
//!   RFC's own numbering — fine to use, but only once something in the
//!   same comment block, or the file's own module doc comment, actually
//!   names that RFC. This guard can only check that an RFC is named
//!   *somewhere* reachable; it cannot check that the label really belongs
//!   to the RFC named — that is why every label this amendment anchored
//!   was first traced to its real source (`git log -S`, then the RFC's
//!   own section headers) rather than anchored on proximity alone.
//!
//! **RFC-082 Amendment A2 (2026-12-21)** extends both checks: §1 gains a
//! bare document number (no keyword in front of it at all) immediately
//! followed by `correcting`, `Finding <n>`, `§<n>` or a bare `F<n>`, plus
//! the unresolvable `DEC-`/`N-` identifier prefixes; §3 gains the
//! spelled-out `Finding <n>` label.
//!
//! **RFC-082 Amendment A3 (2026-12-21)** generalizes §3's single-letter
//! shapes: rather than one special case per letter (`D<n>`, then a bare
//! `F<n>` only right after `A<m>`), any capital letter immediately
//! followed by one or two digits, standing alone as a word, is a label —
//! covering `D<n>`, `F<n>`, `R<n>`, `S<n>`, `C<n>` and any other letter
//! uniformly. The one exception is a function key, `F1`–`F12`, on a line
//! that also mentions "key"/"keys"/"bind" — the general rule's own way of
//! telling a real label apart from a keyboard key of the same shape, now
//! that the old adjacency rule is gone. §1 also gains a backtick-quoted
//! three-digit number, always a citation regardless of what follows it.
//!
//! **RFC-082 Amendment A4 (2026-12-29)** extends scope to every file
//! Git tracks (above), and the citation check (§1) to two more shapes:
//! a keyword that ends one line with its number starting the next (the
//! guard reads one line at a time, so this needed its own check), and
//! `Request` plus a number, alongside `Task`, `Review`, `Report` and
//! `Handoff`. A tracked file the working tree does not have (Git still
//! tracks it, but it is mid-deletion) is skipped; a file that is not
//! UTF-8 text fails the check and is named, unless it is a known image
//! type (`.png` today) — this guard cannot read either one's text, but
//! only one of those cases is expected.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests;
