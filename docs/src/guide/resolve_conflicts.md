# Resolve conflicts

A project shows **Needs a choice** while a merge, rebase, cherry-pick, revert, or `git am` has
left at least one file unmerged. Once every file is marked done, the same project shows
**Ready to finish** instead — nothing left to choose, just one command away from done. Both sit
in the **Needs help** group, and the project's row offers the same action either way: click it to
open the Resolve sheet.

## While a choice is still needed

Each unmerged file is listed. Open it in your editor, or compare it in your merge tool, directly
from its row. Edit the file until it holds the version you want, save it, then click
**Mark done** on that row.

Once every file is marked done, the sheet moves on its own to Ready to finish — no refresh
needed.

## Once it is ready to finish

The sheet shows the one command that finishes the operation (for example `git -C <your project
folder> rebase --continue`). Click **Copy**, then run it in a terminal or your own Git tool —
knotra does not run it for you.

Between two steps of a multi-step operation (a cherry-pick or revert of more than one commit),
the sheet still shows the command and Copy — the next step continues the same way. Stop is
disabled there, since the steps already committed cannot be undone.

## Stopping

**Stop resolving** discards your edits to the conflicted files and returns the project to
how it was before the operation started. It cannot be undone, and knotra confirms before it runs.

Stop is always shown. It works only while exactly one operation is at its own step; otherwise
it is disabled and says why — part way through a multi-step operation, with more than one
operation in progress, or with nothing in progress to stop. Finish or stop a disabled case in
your own Git tool instead.

## Jujutsu's difference

A jj project has no Mark done button, no finish command, and no Stop. Each conflicted file's row
shows **Finish with:** and its own command, with Copy beside it — click Copy, then run it in a
terminal. jj clears the conflict on its own once every file is resolved, with no separate
finishing step.
