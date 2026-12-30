# knotra RFCs

This directory holds all Request for Comments documents for knotra.
Documents are organised by lifecycle state following
[RFC 000](./done/000-rfc-lifecycle-policy.md).

**Folder is the source of truth for state.**
A file's location determines its state; the Status field inside the file
must be kept consistent with its folder.

```
rfcs/
  README.md       ← this index
  proposed/       ← open for review; implementation should not yet start
  accepted/       ← owner signed off; implementation may start
  done/           ← shipped; historical record only
  archive/        ← withdrawn or superseded
  handoffs/       ← companion execution docs; status inherited from the RFC
```

knotra uses RFC 000's **5-folder variant** (without the optional `draft/`).
RFC 000 says to adopt it "only if the design and implementation roles are
genuinely separate" — in knotra they are, so "the owner accepted this" and
"the implementer finished" are distinct events that need distinct states.

`handoffs/` holds optional companion execution documents, one directory per RFC
(`handoffs/NNN-slug/`). A handoff records **how to implement and verify** a
decision; the RFC records **what was decided and why**. Handoffs have no
lifecycle of their own — status is inherited from the matching RFC — and they
never override an RFC decision. See
[RFC 000 § Companion handoffs](./done/000-rfc-lifecycle-policy.md).

**Earlier handoffs are not here.** They predate this folder and were never part of the
repository. Each RFC records what was decided and what shipped.

---

## Proposed

Open for review.  Design may still change.  Do not start implementation
until the RFC moves to `accepted/`.

| ID   | Title                                           | Target | Priority |
|------|-------------------------------------------------|--------|----------|
| [090](./proposed/090-jujutsu-is-tested-with-a-real-jujutsu.md) | Jujutsu is tested with a real Jujutsu | 0.39.0 | High |

---

## Accepted

Owner has signed off; the design is settled.  Implementation may start —
but the act that starts it is the owner handing over a Developer Handoff
path, not the RFC's presence here.

| ID   | Title                                           | Target | Priority |
|------|-------------------------------------------------|--------|----------|
| [089](./accepted/089-every-screen-says-what-is-true-now.md) | Every screen says what is true now | 0.39.0 | Medium |
| [073](./accepted/073-calm-by-default.md) | Calm by default | see its handoffs for what is open | High |
| [072](./accepted/072-remove-knotra-s-data-safely.md) | Remove knotra's data safely | stage 1 on branch `rfc-072/stage-1`, waiting on the owner's Windows check | High |
| [068](./accepted/068-in-a-flatpak-knotra-still-uses-the-user-s-own-git.md) | In a Flatpak, knotra still uses the user's own Git and Jujutsu | app side shipped in 0.35.0; Flathub submission after 0.39.0 | Medium |

---

## Done

Implemented and shipped.  These are historical records; the design decisions
they contain remain authoritative.

### v0.32.0 – 0.39.0

| ID   | Title                                           | Shipped    |
|------|-------------------------------------------------|------------|
| [088](./done/088-the-store-is-published-from-the-release-tag.md) | The Microsoft Store is published from the release tag | main (0.39.0) |
| [087](./done/087-knotra-follows-the-system-s-look.md) | knotra follows the system's look | main (0.39.0) |
| [086](./done/086-upgrade-snora-from-0.69-to-0.72.md) | Upgrade snora from 0.69 to 0.72 | main (0.39.0) |
| [085](./done/085-tests-live-in-their-own-files-and-ci-runs-every-lint.md) | Tests live in their own files, and CI runs every lint (recorded after the fact) | main (0.39.0) |
| [083](./done/083-ci-runs-what-a-change-needs-and-no-one-waits-on-it.md) | CI runs what a change needs, and no one waits on it | main (0.39.0) |
| [082](./done/082-knotra-s-record-stands-on-its-own.md) | knotra's record stands on its own | main (0.39.0) |
| [081](./done/081-every-problem-says-what-happened-and-what-to-do.md) | Every problem says what happened, and what to do | main (0.39.0) |
| [084](./done/084-headless-ui-tests-rendered-in-software.md) | Headless UI tests, rendered in software (recorded after the fact) | v0.34.0; completed v0.35.0 |
| [080](./done/080-a-command-knotra-shows-runs-where-you-paste-it.md) | A command knotra shows runs where you paste it | v0.38.0 |
| [079](./done/079-a-file-knotra-cannot-read-is-kept-and-explained.md) | A file knotra cannot read is kept, and explained | v0.38.0 |
| [078](./done/078-upgrade-snora-from-0.66-to-0.69.md) | Upgrade snora from 0.66 to 0.69 | v0.38.0 |
| [077](./done/077-a-conflict-always-shows-its-way-forward.md) | A conflict always shows its way forward | v0.38.0 |
| [076](./done/076-add-a-folder-of-projects.md) | Add a folder of projects in one step | v0.37.0 |
| [074](./done/074-one-step-not-three.md) | One step, not three | v0.36.0; completed v0.37.0 |
| [075](./done/075-one-keyboard-model.md) | One keyboard model: snora's | v0.35.0; completed v0.38.0 |
| [071](./done/071-every-screen-reads-at-a-glance.md) | Every screen reads at a glance | v0.33.0 |
| [070](./done/070-high-contrast-themes.md) | High-contrast themes | v0.33.0 |
| [067](./done/067-stopping-a-fix-attempt-asks-first.md) | Stopping a fix attempt asks first | v0.32.0 |
| [066](./done/066-keyboard-use-stays-inside-the-open-window.md) | Keyboard use stays inside the open window | v0.32.0 |

### main — Production Readiness Reset checkpoint

| ID   | Title                                           | Shipped    |
|------|-------------------------------------------------|------------|
| [065](./done/065-the-ready-check-lists-only-what-is-being-released.md) | The ready check lists only what is being released, and says why exactly | main: b02ba87 |
| [064](./done/064-the-store-manifest-carries-the-real-version.md) | The Store manifest carries the real version | main: 2eafe6f |
| [063](./done/063-publish-to-crates-io-from-the-release-pipeline.md) | Publish to crates.io from the release pipeline | main: ea041d5 |
| [062](./done/062-button-labels-are-centred.md) | Button labels are centred, and a disabled chip looks disabled | main: f09287a |
| [061](./done/061-microsoft-store-package.md) | Build a Microsoft Store package in the release pipeline | main: cac4af4 |
| [060](./done/060-ci-covers-what-we-ship.md) | CI covers what we ship | main: d51aac7 |
| [059](./done/059-upgrade-snora-from-0.38-to-0.49.md) | Upgrade snora from 0.38 to 0.50 (retargeted, A1) | main: 62d0800 |
| [058](./done/058-the-resolve-sheet-carries-its-own-boundary.md) | The resolve `Sheet` carries its own boundary | main: 03960b7 |
| [057](./done/057-adopt-snora-design-theme-as-the-base-theme.md) | Adopt `snora::design::theme()` as the base theme | main: 94d7412 |
| [056](./done/056-snora-0.37-typography-and-accessibility.md) | snora 0.25 to 0.38: typography and accessibility | main: 925d9fb |
| [055](./done/055-log-since-excludes-the-jj-working-copy.md) | `log_since` excludes the jj working copy | main: 8cd6396 |
| [039](./done/039-per-project-vcs-history.md) | Per-project VCS history | main: 1e86b9e |
| [054](./done/054-conflict-row-prose-gets-its-own-line.md) | The conflict row's prose gets its own line | main: 1cb9940 |
| [053](./done/053-three-suppressions-removed.md) | Three suppressions removed (eight to five) | main: 2c0b94d |
| [052](./done/052-suppressions-tracked-in-every-form.md) | Suppressions tracked in every form, not one spelling | main: 0ef3c34 |
| [051](./done/051-overlay-widths-scale-with-the-window.md) | Overlay widths scale with the window | main: cf2b53e |
| [050](./done/050-wording-accuracy-and-one-disclosure-vocabulary.md) | FS-watch hint accuracy; one disclosure vocabulary | main: ee763a6 |
| [049](./done/049-shortcuts-overlay-localisation.md) | Shortcuts overlay localisation; four stale keys removed | main: 9f5a069 |
| [048](./done/048-detail-panel-localisation.md) | Detail panel localisation; guard for text outside the catalog | main: ba9cf30 |
| [047](./done/047-unreadable-history-is-stated.md) | Unreadable history is stated, not swallowed | main: 95d07a3 |
| [045](./done/045-jujutsu-conflict-guidance.md) | Jujutsu conflict guidance | main: bf7aec9 |
| [046](./done/046-operation-logs-store-codes-not-text.md) | Operation logs store codes, not rendered text | main: 3102098 |
| [043](./done/043-eliminate-dead-code-suppressions.md) | Eliminate `#[allow(dead_code)]` (39 to 0) | main: 584b7b2 |
| [038](./done/038-settings-and-history.md) | Settings and History | main: 4d44366 |
| [044](./done/044-release-impact-warnings.md) | Release impact warnings | main: c3f044a |
| [035](./done/035-dashboard-and-selection-migration.md) | Dashboard and selection migration | main: f605834 |
| [040](./done/040-app-module-decomposition.md) | `app.rs` module decomposition | main: 54e5d5d |
| [042](./done/042-catalog-integrity.md) | Catalog integrity: missing keys render as their own names | main: f49cdec |
| [037](./done/037-mutating-workflow-overlays.md) | Mutating workflow overlays and remaining ad hoc layers | main: bb04df2 |
| [041](./done/041-background-module-decomposition.md) | `handle_background` decomposition | main: f3e69aa |
| [036](./done/036-keyboard-navigation-and-focus-traversal.md) | Keyboard navigation and focus traversal | main: d20c7be |
| [034](./done/034-design-foundation-shell-and-overlay-host.md) | Design foundation, application shell, and overlay host | main: ce05a44 |
| [033](./done/033-ui-ux-foundation-shell-and-overlay-contracts.md) | UI/UX foundation, shell, and overlay contracts (umbrella) | main: bf07f1c |
| [032](./done/032-dashboard-grouping-sorting-and-tier-density.md) | Dashboard grouping, sorting, and tier density | main: 43bace5 |
| [031](./done/031-activity-retry-semantics.md) | Activity retry semantics | main: 0936345 |
| [030](./done/030-changelog-modal-completion.md) | Changelog modal completion | main: fb551ae |
| [029](./done/029-typed-context-switching-and-context-switch-modal-completion.md) | Typed context switching and context switch modal completion | main: 9821bef |
| [028](./done/028-command-palette-action-completion.md) | Command palette action completion | main: 3699bad |
| [027](./done/027-selection-mode-and-bulk-selection-completion.md) | Selection mode and bulk-selection completion | main: 0fd1e22 |
| [026](./done/026-conflict-resolution-action-completion-and-editor-launch-hardening.md) | Conflict Resolution Action Completion and Editor-Launch Hardening | main: 1cde97d |
| [025](./done/025-freezer-release-point-execution-completion.md) | Freezer / Release Point Execution Completion | main: d9f687a |
| [024](./done/024-smart-pull-modal-execution-completion.md) | Smart Pull modal execution completion | main: 4362a2e |
| [023](./done/023-workspace-management-completion.md) | Workspace management completion | main: 02e1481 |

### v0.23.0 — snora 0.25.0 migration

| ID   | Title                                           | Shipped    |
|------|-------------------------------------------------|------------|
| [0022](./done/022-snora-0.25.0-migration.md) | Migrate to snora 0.25.0; evaluate + defer the Snora Design System | v0.23.0 |

### v0.22.0 — RFC-0021 Phase 6 (complete)

| ID   | Title                                           | Shipped    |
|------|-------------------------------------------------|------------|
| [0021](./done/021-plain-language-layer.md) | Accessibility hardening: contrast, focus, labels, modal width (Phase 6 — RFC complete) | v0.22.0 |

### v0.21.0 — RFC-0021 Phase 5

| ID   | Title                                           | Shipped    |
|------|-------------------------------------------------|------------|
| [0021](./done/021-plain-language-layer.md) | Guided setup, empty states, undo for removal (Phase 5) | v0.21.0 |

### v0.20.0 — RFC-0021 Phases 2–4

| ID   | Title                                           | Shipped    |
|------|-------------------------------------------------|------------|
| [0021](./done/021-plain-language-layer.md) | Guided modal flows, safe components, 72 i18n keys (Phases 2–4) | v0.20.0 |

### v0.19.0 — Plain-language layer

| ID   | Title                                           | Shipped    |
|------|-------------------------------------------------|------------|
| [0021](./done/021-plain-language-layer.md) | Plain-language first-level wording (Phase 1); expert terms behind "Show details" | v0.19.0 |

### v0.18.0 — endringer migration

| ID   | Title                                           | Shipped    |
|------|-------------------------------------------------|------------|
| [0020](./done/020-endringer-0.33.1-migration.md) | Migrate to endringer 0.33.1 (stable version; zero code changes) | v0.18.0 |

### v0.17.0 — Screen removal

| ID   | Title                                           | Shipped    |
|------|-------------------------------------------------|------------|
| [0017](./done/017-screen-removal.md) | Remove five legacy full-screen views; `Screen` enum trimmed to Dashboard/History/Settings | v0.17.0 |

### v0.16.0 — snora layout adoption

| ID   | Title                                           | Shipped    |
|------|-------------------------------------------------|------------|
| [0019](./done/019-snora-layout-adoption.md) | Adopt snora 0.18 layout engine: overlay re-layer, `app_tab_bar`, remove dead `nav_menu` | v0.16.0 |

### v0.15.0 — Crate migration

| ID   | Title                                           | Shipped    |
|------|-------------------------------------------------|------------|
| [0018](./done/018-published-crate-migration.md) | Re-layer onto published `endringer` 0.19.2; rename in-tree `snora` → `knotra-ui` | v0.15.0 |

### v0.12.0 — UI/UX Redesign

| ID   | Title                                           | Shipped    |
|------|-------------------------------------------------|------------|
| [0009](./done/009-selection-model.md)        | Selection model and selection bar               | v0.12.0 |
| [0010](./done/010-attention-tiers.md)        | Three-tier attention grouping                   | v0.12.0 |
| [0011](./done/011-activity-strip.md)         | Activity strip at bottom of window              | v0.12.0 |
| [0012](./done/012-command-palette.md)        | Command palette (⌘K)                            | v0.12.0 |
| [0013](./done/013-bulk-action-modals.md)     | Bulk action modals (replaces 5 screens)         | v0.12.0 |
| [0014](./done/014-project-detail-panel.md)   | Project detail side panel                       | v0.12.0 |
| [0015](./done/015-workspace-tabs.md)         | Workspace tabs                                  | v0.12.0 |
| [0016](./done/016-keyboard-shortcuts.md)     | Keyboard shortcuts and cheat sheet              | v0.12.0 |

### v0.11.0 — Technical correctness

| ID   | Title                                           | Shipped    |
|------|-------------------------------------------------|------------|
| [0001](./done/001-history-log-copy.md)        | Complete `HistoryMessage::LogCopyRequested`    | v0.11.0 |
| [0002](./done/002-stash-entry-commit-id.md)   | Add `commit_id` to `StashEntry`               | v0.11.0 |
| [0003](./done/003-jj-conflict-detection.md)   | jj conflict detection — documented CLI exception | v0.11.0 |
| [0004](./done/004-ahead-behind-gix.md)        | Ahead/Behind counts via gix                   | v0.11.0 |
| [0005](./done/005-annotated-tag-freezer.md)   | Annotated tag support in the Freezer          | v0.11.0 |
| [0006](./done/006-jj-log-since-range.md)      | Accurate `log_since` range for jj             | v0.11.0 |
| [0007](./done/007-topology-multi-manifest.md) | Topology scan: Cargo.toml-only scope          | v0.11.0 |
| [0008](./done/008-fspoller-prune-on-switch.md)| Prune `FsPoller` snapshots on workspace switch | v0.11.0 |

### Policy

| ID   | Title                                           | Shipped    |
|------|-------------------------------------------------|------------|
| [000](./done/000-rfc-lifecycle-policy.md) | RFC lifecycle policy (this directory's own rules) | v0.12.1 |

---

## Archive

No RFCs have been withdrawn or superseded yet.
See [archive/](.//archive/.gitkeep) for the placeholder.

---

## Commit-reference index

Commit messages from 0.24.0 to 0.39.0 cite developer tasks and internal reviews by number. Those
documents are not part of the repository, and the history is not rewritten (RFC-082 D2). Search a
number here to find the public record of that work. From RFC-082 on, commit messages cite RFCs
and handoffs instead.

<!-- commit-reference index -->

### Tasks

| Task | Release | What it was | Record |
|---|---|---|---|
| 081 | 0.29.0 | Deleting a workspace file reports a blocked directory the same way on every platform | [RFC-060](./done/060-ci-covers-what-we-ship.md); `CHANGELOG.md`, 0.29.0 |
| 082 | 0.29.0 | The loaders tell a blocked directory from a missing one | [RFC-060](./done/060-ci-covers-what-we-ship.md); `CHANGELOG.md`, 0.29.0 |
| 083 | 0.29.0 | Loading the configuration tells a blocked directory from a missing one | `CHANGELOG.md`, 0.29.0 |
| 085 | 0.29.1 | A dependency lifted past a security advisory | `CHANGELOG.md`, 0.29.1 |
| 090 | 0.31.0 | The crates.io dry run checks against a version above any published; one constructor for an unreadable entry | [RFC-063](./done/063-publish-to-crates-io-from-the-release-pipeline.md), [RFC-065](./done/065-the-ready-check-lists-only-what-is-being-released.md) |
| 092 | 0.31.1 | The release check names no internal feature on screen | `CHANGELOG.md`, 0.31.1 |
| 095 | 0.32.0–0.34.0 | Global shortcuts wait while a window is open; Escape closes a window as its Close does | [RFC-066](./done/066-keyboard-use-stays-inside-the-open-window.md); `CHANGELOG.md`, 0.32.0 |
| 096 | 0.32.0 | snora 0.53 | `CHANGELOG.md`, 0.32.0 |
| 097 | 0.32.0 | A conflicted file's name never shares a line with its buttons | `CHANGELOG.md`, 0.32.0 |
| 098 | 0.32.0–0.33.0 | Three windows get a surface and a dim | `CHANGELOG.md`, 0.32.0 |
| 100 | 0.32.1 | Three layout fixes | `CHANGELOG.md`, 0.32.1 |
| 102 | 0.33.0 | The folder picker starts where you last added a project; release archive names | `CHANGELOG.md`, 0.33.0 |
| 103 | 0.33.0 | History shows project names, and search finds the current name | `CHANGELOG.md`, 0.33.0 |
| 104 | 0.33.0 | A new installation starts in the light theme | `CHANGELOG.md`, 0.33.0 |
| 106 | 0.34.0 | Linux app ID, desktop entry and AppStream metainfo | `CHANGELOG.md`, 0.34.0 |
| 107 | 0.34.0 | snora 0.57 | `CHANGELOG.md`, 0.34.0 |
| 108 | 0.34.0 | A headless UI test level | [RFC-084](./done/084-headless-ui-tests-rendered-in-software.md) |
| 110 | 0.34.0 | The chip row wraps, the label guard is strict, Tab at the second level | [RFC-073](./accepted/073-calm-by-default.md) |
| 111 | 0.34.0 | Escape closes a window even from its field | [RFC-066](./done/066-keyboard-use-stays-inside-the-open-window.md); `CHANGELOG.md`, 0.34.0 |
| 112 | 0.34.0 | snora 0.65, and snora's own chip styles | `CHANGELOG.md`, 0.34.0 |
| 113 | 0.34.0 | Dates and times move from chrono to jiff | `CHANGELOG.md`, 0.34.0 |
| 115 | 0.34.0 | A project whose status cannot be read is never shown as all set; endringer 0.33.5 | `CHANGELOG.md`, 0.34.0 |
| 117 | 0.34.0 | The detail panel stands apart from the page | `CHANGELOG.md`, 0.34.0 |
| 118 | 0.35.0 | Get latest safely's notes get their own line | `CHANGELOG.md`, 0.35.0 |
| 119 | 0.35.0 | A catalog key is never a translated text | `CHANGELOG.md`, 0.35.0 |
| 120 | 0.35.0 | Times in your own time zone | `CHANGELOG.md`, 0.35.0 |
| 121 | 0.35.0 | The documentation says what knotra does now | `CHANGELOG.md`, 0.35.0 |
| 122 | 0.35.0 | No Japanese line ends in a stranded word | `CHANGELOG.md`, 0.35.0 |
| 123 | 0.35.0 | Headless tests render in software, never on the GPU | [RFC-084](./done/084-headless-ui-tests-rendered-in-software.md) |
| 124 | 0.35.0 | The owner's Japanese wording for four descriptions | `CHANGELOG.md`, 0.35.0 |
| 127 | 0.36.0 | An unreachable function removed | no user-visible change; this row is the record |
| 129 | 0.36.0 | endringer 0.34 and Rust 1.95 | `CHANGELOG.md`, 0.36.0 |
| 130 | 0.36.0 | The rest of RFC-074 stage 4 | [RFC-074](./done/074-one-step-not-three.md) |
| 131 | 0.36.0 | Release preparation | `CHANGELOG.md`, 0.36.0 |
| 132 | 0.37.0 | The guide says what 0.36.0 does | `CHANGELOG.md`, 0.37.0 |
| 134 | 0.37.0 | snora 0.66, and three guide fixes | `CHANGELOG.md`, 0.37.0 |
| 139 | 0.38.0 | Dependencies checked, and their licences shipped | `CHANGELOG.md`, 0.38.0 |
| 140 | 0.38.0 | Three small fixes to the dependency checks | `CHANGELOG.md`, 0.38.0 |
| 142 | 0.38.0 | Images of every screen, for the whole-app review | [RFC-033](./done/033-ui-ux-foundation-shell-and-overlay-contracts.md), [RFC-077](./done/077-a-conflict-always-shows-its-way-forward.md) |
| 143 | 0.38.0 | Every dialog shows its way forward | `CHANGELOG.md`, 0.38.0 |
| 144 | 0.38.0 | Every catalog sentence is one whole template | `CHANGELOG.md`, 0.38.0 |
| 145 | 0.38.0 | Dialogs fit their content; lists join in each language | `CHANGELOG.md`, 0.38.0 |
| 146 | 0.38.0–0.39.0 (unreleased) | Stop runs the command for the operation actually in progress | [RFC-077](./done/077-a-conflict-always-shows-its-way-forward.md) |
| 147 | 0.38.0 | The guide says what a conflict really shows | [RFC-077](./done/077-a-conflict-always-shows-its-way-forward.md) |
| 150 | 0.38.0 | Release preparation | `CHANGELOG.md`, 0.38.0 |
| 152 | 0.39.0 (unreleased) | Local runs follow the machine's resource rules; CI runs more checks | [RFC-085](./done/085-tests-live-in-their-own-files-and-ci-runs-every-lint.md) |
| 153 | 0.39.0 (unreleased) | Tests in their own files | [RFC-085](./done/085-tests-live-in-their-own-files-and-ci-runs-every-lint.md) |
| 154 | 0.39.0 (unreleased) | Fixes to the test-layout guard and test modules | [RFC-085](./done/085-tests-live-in-their-own-files-and-ci-runs-every-lint.md) |
| 155 | 0.39.0 (unreleased) | One clippy fix, and a test-harness scenario | [RFC-085](./done/085-tests-live-in-their-own-files-and-ci-runs-every-lint.md) |

### Reviews

| Review | Release | What it reviewed | Record |
|---|---|---|---|
| 044 | 0.24.0–0.25.0 | Preparation for the next Production Readiness Reset RFCs | [RFC-035](./done/035-dashboard-and-selection-migration.md), [RFC-036](./done/036-keyboard-navigation-and-focus-traversal.md), [RFC-040](./done/040-app-module-decomposition.md) |
| 062 | 0.24.0 | GUI audit, July 2026 | [RFC-033](./done/033-ui-ux-foundation-shell-and-overlay-contracts.md) |
| 075 | 0.24.0 | RFC-036, its draft | [RFC-036](./done/036-keyboard-navigation-and-focus-traversal.md) |
| 077 | 0.24.0 | RFC-036 stage 2 | [RFC-036](./done/036-keyboard-navigation-and-focus-traversal.md) |
| 080 | 0.24.0 | RFC-036 stage 5 | [RFC-036](./done/036-keyboard-navigation-and-focus-traversal.md) |
| 083 | 0.24.0 | RFC-036 stage 6 | [RFC-036](./done/036-keyboard-navigation-and-focus-traversal.md) |
| 086 | 0.25.0 | RFC-040 stage 1 | [RFC-040](./done/040-app-module-decomposition.md) |
| 087 | 0.25.0 | RFC-040 stage 2 | [RFC-040](./done/040-app-module-decomposition.md) |
| 089 | 0.25.0 | RFC-040 stage 3 | [RFC-040](./done/040-app-module-decomposition.md) |
| 096 | 0.25.0 | Git integration tests made hermetic | `ROADMAP.md`, operational hygiene track |
| 112 | 0.25.0 | RFC-035, complete | [RFC-035](./done/035-dashboard-and-selection-migration.md) |
| 132 | 0.28.0 | RFC-037 stage 2 | [RFC-037](./done/037-mutating-workflow-overlays.md) |
| 175 | 0.29.0 | RFC-058 | [RFC-058](./done/058-the-resolve-sheet-carries-its-own-boundary.md) |
| 191 | 0.29.0 | RFC-060 stage 1 | [RFC-060](./done/060-ci-covers-what-we-ship.md) |
| 192 | 0.29.0 | RFC-060 stage 2, a Windows defect | [RFC-060](./done/060-ci-covers-what-we-ship.md) |
| 201 | 0.29.0 | RFC-060 stage 3 | [RFC-060](./done/060-ci-covers-what-we-ship.md) |
| 202 | 0.29.0 | RFC-060 stage 3, follow-up | [RFC-060](./done/060-ci-covers-what-we-ship.md) |
| 216 | 0.30.0 | snora 0.52 | `CHANGELOG.md`, 0.30.0 |
| 224 | 0.31.1 | Task 092 | `CHANGELOG.md`, 0.31.1 |
| 261 | 0.33.0 | The Store listing for 0.33.0 | `packaging/windows/store-listing.md` |
| 268 | 0.34.0 | Jujutsu naming; Task 106 | `CHANGELOG.md`, 0.34.0 |
| 271 | 0.34.0 | RFC-073 stage 2 | [RFC-073](./accepted/073-calm-by-default.md) |
| 272 | 0.34.0 | snora 0.57, assessed | `CHANGELOG.md`, 0.34.0 |
| 280 | 0.34.0 | Tasks 107, 108 and 110 | [RFC-073](./accepted/073-calm-by-default.md); `CHANGELOG.md`, 0.34.0 |
| 299 | 0.35.0 | RFC-075 stage 2 | [RFC-075](./done/075-one-keyboard-model.md) |
| 300 | 0.35.0 | RFC-075 stage 2, Amendment A1 | [RFC-075](./done/075-one-keyboard-model.md) |
| 307 | 0.35.0 | RFC-075 stage 5; Task 120 | [RFC-075](./done/075-one-keyboard-model.md) |
| 310 | 0.35.0 | Tasks 121 and 123 | `CHANGELOG.md`, 0.35.0 |
| 311 | 0.35.0 | Tasks 122 and 123 | `CHANGELOG.md`, 0.35.0 |
| 312 | 0.35.0 | Tasks 122 and 124 | `CHANGELOG.md`, 0.35.0 |
| 316 | 0.36.0 | RFC-074 stage 1 | [RFC-074](./done/074-one-step-not-three.md) |
| 317 | 0.36.0 | RFC-074 stage 2 | [RFC-074](./done/074-one-step-not-three.md) |
| 323 | 0.36.0 | Open items decided for 0.36.0 | [RFC-074](./done/074-one-step-not-three.md) |
| 324 | 0.36.0 | RFC-074 stage 4, and the 0.36.0 plan | [RFC-074](./done/074-one-step-not-three.md) |
| 333 | 0.37.0 | RFC-076 stage 2 | [RFC-076](./done/076-add-a-folder-of-projects.md) |
| 334 | 0.37.0 | RFC-076 stage 3, and the 0.37.0 plan | [RFC-076](./done/076-add-a-folder-of-projects.md) |
| 340 | 0.38.0 | RFC-072 stage 1 | [RFC-072](./accepted/072-remove-knotra-s-data-safely.md) |
| 341 | 0.38.0 | RFC-072 stage 1, fixes | [RFC-072](./accepted/072-remove-knotra-s-data-safely.md) |
| 343 | 0.38.0 | Dependency checks and licences, designed | `CHANGELOG.md`, 0.38.0 |
| 344 | 0.38.0 | Tasks 139 and 140 | `CHANGELOG.md`, 0.38.0 |
| 347 | 0.38.0 | Whole-app review, part 1 | [RFC-073](./accepted/073-calm-by-default.md), [RFC-077](./done/077-a-conflict-always-shows-its-way-forward.md) |
| 349 | 0.38.0 | Task 146 | [RFC-077](./done/077-a-conflict-always-shows-its-way-forward.md) |
| 350 | 0.38.0 | RFC-077 | [RFC-077](./done/077-a-conflict-always-shows-its-way-forward.md) |
| 352 | 0.38.0 | RFC-078 | [RFC-078](./done/078-upgrade-snora-from-0.66-to-0.69.md) |
| 354 | 0.38.0 | RFC-075 Amendment A2 | [RFC-075](./done/075-one-keyboard-model.md) |
| 356 | 0.38.0 | Task 145 | [RFC-033](./done/033-ui-ux-foundation-shell-and-overlay-contracts.md); `CHANGELOG.md`, 0.38.0 |
| 357 | 0.38.0 | RFC-079 | [RFC-079](./done/079-a-file-knotra-cannot-read-is-kept-and-explained.md) |
| 358 | 0.38.0 | RFC-079 Amendment A1 | [RFC-079](./done/079-a-file-knotra-cannot-read-is-kept-and-explained.md) |
| 359 | 0.38.0 | RFC-079 Amendment A2 | [RFC-079](./done/079-a-file-knotra-cannot-read-is-kept-and-explained.md) |
| 360 | 0.38.0 | RFC-033 handoff amendments (dialog footers and widths) | [RFC-033](./done/033-ui-ux-foundation-shell-and-overlay-contracts.md) |
| 361 | 0.38.0 | RFC-033 handoff amendments (dialog footers and widths) | [RFC-033](./done/033-ui-ux-foundation-shell-and-overlay-contracts.md) |
| 362 | 0.38.0 | RFC-033 handoff amendments (dialog footers and widths) | [RFC-033](./done/033-ui-ux-foundation-shell-and-overlay-contracts.md) |
| 364 | 0.38.0 | RFC-033 handoff amendments (dialog footers and widths) | [RFC-033](./done/033-ui-ux-foundation-shell-and-overlay-contracts.md) |
| 367 | 0.38.0 | RFC-033 handoff amendments (dialog footers and widths) | [RFC-033](./done/033-ui-ux-foundation-shell-and-overlay-contracts.md) |
| 368 | 0.38.0 | RFC-033 handoff amendments (dialog footers and widths) | [RFC-033](./done/033-ui-ux-foundation-shell-and-overlay-contracts.md) |
| 369 | 0.38.0 | RFC-033 handoff amendments (dialog footers and widths) | [RFC-033](./done/033-ui-ux-foundation-shell-and-overlay-contracts.md) |
| 370 | 0.38.0 | RFC-033 handoff amendments (dialog footers and widths) | [RFC-033](./done/033-ui-ux-foundation-shell-and-overlay-contracts.md) |
| 371 | 0.38.0 | RFC-073 Amendment A8 | [RFC-073](./accepted/073-calm-by-default.md) |
| 372 | 0.38.0 | RFC-073 Amendment A8 | [RFC-073](./accepted/073-calm-by-default.md) |
| 373 | 0.38.0 | RFC-073 Amendment A8 | [RFC-073](./accepted/073-calm-by-default.md) |
| 374 | 0.38.0 | RFC-073 Amendment A8 | [RFC-073](./accepted/073-calm-by-default.md) |
| 375 | 0.38.0 | RFC-073 Amendment A8 | [RFC-073](./accepted/073-calm-by-default.md) |
| 378 | 0.38.0 | RFC-080 | [RFC-080](./done/080-a-command-knotra-shows-runs-where-you-paste-it.md) |
| 379 | 0.38.0 | RFC-080, its handoff amendment | [RFC-080](./done/080-a-command-knotra-shows-runs-where-you-paste-it.md) |
| 380 | 0.38.0 | Release preparation for 0.38.0 | `CHANGELOG.md`, 0.38.0 |
| 384 | 0.39.0 (unreleased) | RFC-081, a text and the plain-language guard | [RFC-081](./done/081-every-problem-says-what-happened-and-what-to-do.md) |
| 385 | 0.39.0 (unreleased) | RFC-081 | [RFC-081](./done/081-every-problem-says-what-happened-and-what-to-do.md) |
| 386 | 0.39.0 (unreleased) | RFC-081 Amendment A2 | [RFC-081](./done/081-every-problem-says-what-happened-and-what-to-do.md) |
| 387 | 0.39.0 (unreleased) | RFC-081 Amendment A3 | [RFC-081](./done/081-every-problem-says-what-happened-and-what-to-do.md) |
| 389 | 0.39.0 (unreleased) | Tasks 152 and 153 | [RFC-085](./done/085-tests-live-in-their-own-files-and-ci-runs-every-lint.md) |
| 390 | 0.39.0 (unreleased) | Task 154 | [RFC-085](./done/085-tests-live-in-their-own-files-and-ci-runs-every-lint.md) |
| 397 | 0.39.0 (unreleased) | RFC-083 stage 2 | [RFC-083](./done/083-ci-runs-what-a-change-needs-and-no-one-waits-on-it.md) |

<!-- end commit-reference index -->

---

## RFC template

### Lightweight (default — small changes)

```markdown
# RFC-NNNN — Title

| Field    | Value                              |
|----------|------------------------------------|
| Status   | Proposed                           |
| Priority | High / Medium / Low                |
| Effort   | Trivial / Small / Medium / Large   |
| Related  | file paths or prior RFC numbers    |

## Summary
One paragraph.

## Problem
What is wrong or missing today.

## Design
What to build and how.

## Test Plan
What tests to add or change.

## Security Considerations
Impact on security, or "None."
```

### Extended (medium-to-large changes)

Add as needed:

- **Background** — context for readers unfamiliar with the area
- **Requirements** — numbered R1…Rn must-have properties
- **External Design** — what the user sees (ASCII mockups, interaction flows)
- **Internal Design** — state shape, message variants, file boundaries
- **Alternatives considered** — options weighed and why they lost
- **Migration / rollout** — how existing users and data are affected

---

## Lifecycle reference

```
Draft → Proposed → Accepted → [Implemented → done/]
                 ↘          ↘ [Withdrawn   → archive/]
                             → [Superseded → archive/]
```

The Status field mirrors the folder:

- **Accepted** — `Accepted (YYYY-MM-DD, project owner)`
- **Implemented** — `Implemented (v1.2.3)` or `Implemented (main: <hash>)`
- **Superseded** — `Superseded by RFC NNNN`
- **Withdrawn** — `Withdrawn — <one-line reason>`

Full rules: [RFC 000](./done/000-rfc-lifecycle-policy.md).
