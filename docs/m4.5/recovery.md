# Recover your work

**Before closing:** finish the form, press **Save now** in Projects
or **Ctrl/⌘ S**, and wait for **Saved locally** without a draft warning.
Download a private backup to keep a separate copy. In session mode the
shortcut downloads a backup. **Save JSON** saves only the current design.
In a project, **Open JSON** and selecting a different generator add
documents. Direct model links and standalone forks retain their original
tab-only behavior. Returning from a standalone fork discards its changes;
save both JSON files or create a project before forking.

| What you see | What to do |
|---|---|
| Browser closed after Saved locally | Open `/studio/` with the original protocol, hostname, port and browser profile. Projects lists the local copies. The most recently saved/opened project is the startup choice. Explicit `?model=` links bypass restore. |
| Unsaved or Saving | Leave the tab open. A crash can lose everything since the last completed transaction. An unload warning is best effort. A new accepted edit while saving needs another acknowledgement. |
| Invalid or unfinished draft | Apply, correct or cancel it. A backup contains only accepted revisions. Do not rely on a warning during a crash, forced close or mobile suspension. |
| Geometry error | The committed editor input can still be saved. Correct it or use Undo before switching. Manufacturing downloads require the matching successful build. |
| Conflict | A different writer changed or removed this copy. Download a rescue backup first. **Save as copy** creates an independent local project. **Reload saved** discards your changes after confirmation if the saved project is available. There is no merge. |
| Quota exceeded or storage unavailable | Download a private backup immediately. Retry Save now after freeing space or continue in session. A session disappears on reload. Import later as a new project. |
| Damaged or future version | Leave the record intact. Choose **Previous save** next to its name, if available. Confirm, inspect the recovered session and download or save it as a new copy. Otherwise use a known backup or compatible version. |
| Wrong document removed | Use **Restore** in Projects. Removing the active document selects the first remaining live document. The last one cannot be trashed. Trash counts toward eight slots and is included in backups. |

## What survives

The generated rack commits Apply and successful discrete actions. Assembly
placement commits Apply or a completed validated drag; attachment commits
confirmation. Valid definition edits, undo and redo commit immediately.
Other generators accept each valid Schemaform update, including valid
intermediate values. Invalid form text, live poses, attachment previews,
selection, camera, temporary visibility, render state and editor undo
are excluded. Switching clears the current editor history and selection.
Fork recipes have fixed dimensions. The recorded source revision is
historical; Open current source opens today's document.

IndexedDB `part-studio` uses `projects` for the current body, a positive
storage revision and **one previous distinct body**, and `index` for names
and the last project ID. Editing changes only the active in-memory document.
The 180 ms timer coalesces writes. Metadata actions including switching
flush a snapshot, so even switching can rotate recovery. Save now and
backup request a flush. Download can finish before local persistence.
The complete compact body is written once per flush; larger projects cost
more. The read/write transaction checks the expected revision and body,
writes all records together and acknowledges on completion. Selection
changes within a project retain all accepted inputs in memory during the
write. Reopening identical content updates only the launcher. A browser
can evict data, and site data removal, storage corruption or device loss
can destroy both copies.

**Remove local project and recovery** after saving removes the indexed
project, trash and previous body. The tab keeps a separate session copy.
Other tabs, downloads, browser backups and warm caches can still contain
source. Close tabs and clear site data to remove all local projects,
including unreadable records. No secure erasure claim. Browser storage
is readable by scripts on the origin. No account, telemetry or network
sync. Keep names, designs, backups, manifests and full ZIPs private;
even hidden references retain original text and headers. See
[sharing rules](../m3.5/references.md) and [distribution restrictions](../m1/distribution.md).
