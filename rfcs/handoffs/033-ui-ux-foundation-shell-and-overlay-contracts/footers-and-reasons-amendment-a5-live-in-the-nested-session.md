# Amendment A5 to the footers-and-reasons handoff: live evidence runs in the nested session

To: `rfcs/handoffs/033-ui-ux-foundation-shell-and-overlay-contracts/footers-and-reasons-amendment-a4-reasons-checked-and-said-once.md`
§4. Answers request 229. Read Review 363 (`.git-exclude/reviewed/363-rfc-033-a4-live-evidence-note-review.md`)
first. **Immutable.**

**Continue now** from the current state:
- J1 to J3 are committed in `3ee758c`;
- the uncommitted evidence probe stays where it is.

The checkout rules hold:
- no `git stash`, `git reset`, `commit --amend` or file moves in the shared checkout;
- a pushed commit is never rewritten.

## 1. The rule

- **knotra is never launched, resized, driven or captured on the host display.** Every live
  session goes through `.git-exclude/tools/gui-session.sh` (`.git-exclude/tools/README.md`).
  That means its own nested niri, its size set at launch, the fixtures, and isolated XDG
  folders.
- This is the owner's rule (`.git-exclude/rules/project-instructions-gui-common.md`, lines 10
  and 22).

## 2. The J4 captures, live

A4 §4 stands. Only how the captures are made changes:

- **Each state starts from `gui-session.sh start`**, with the build's binary (before =
  `a38f065`, after = `3ee758c`). Settings A and B are set through its `--locale`, `--theme` and
  `--zoom` options, at `--width 1280 --height 720`.
- **Backends:**
  - `--backend x11` for anything that needs the mouse;
  - `--backend wayland` for anything typed. `wtype` reaches only native Wayland windows.

  Name the backend for each file.
- **The two states:**
  - **The switcher with one workspace:** the fixture scene's own workspace list, with any extra
    workspace removed through the UI.
  - **No eligible targets:** one of request 228's three reproductions (path moved, `.git`
    deleted, or removed from the workspace), applied to the **session's own copy** of the
    fixtures under `$SESSION_DIR/fixtures/`, never the originals.
- **Size:** check each capture's size with a script and paste the output. 1280 × 720 is expected.
- **Fallback:** if a state still cannot be reached after **three attempts in the nested
  session**, each described, the headless captures already made may stand for it. Label them
  `-headless`.

## 3. The two measured copies

As A4 §4: boxes come from the guard's bounds by id, drawn on the capture, and looked at.

## 4. Report

As A4 §5, plus:
- every `gui-session.sh` command run, with its backend;
- the `stop` output for each session (knotra's status and reflog);
- **`.git-exclude/evidence/rfc-033-a4/bin/` deleted** once the captures are done.
