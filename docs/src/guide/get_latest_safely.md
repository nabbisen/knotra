# Get latest safely

Bulk, safe updates across multiple repositories, with a plan you can check before anything
changes: Plan → Confirm → Execute → Result.

**Get latest safely**:

- With nothing selected, click **Get latest safely** on the Dashboard's toolbar (shown while any
  project has updates available) or in the **Command palette**. The plan covers every project.
- A project offers its own **Get latest safely** button on its row when it would really get the
  latest — no unsaved work, a source to get updates from, and nothing that needs your choice. The
  plan covers that one project.
- Select a few projects (see [Dashboard](dashboard.md#selecting-projects)) and click
  **Get latest safely** on the selection bar to cover just those.

The plan counts what will happen before you start: how many have updates known and will get the
latest, how many have none known yet and will check first, then get anything new, how many will
only check for updates, and how many are skipped. Dirty repos default to
**Only check for updates**; choose **Get anyway** to stash → pull → pop instead. Conflicted
repos are always excluded. Projects run sequentially, to avoid stacked conflict states. Recovery
hints are shown inline when stash-pop fails.

**Check for updates** — select projects and click **Check for updates** on the selection bar to
check just those, or click **Check all projects for updates** in the **Command palette** with
nothing selected to check every project. A concurrent, read-only check with a configurable
parallelism cap; results stream in per repository. Retry failed repositories individually.
Nothing on disk changes.
