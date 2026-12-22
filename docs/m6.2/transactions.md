# From a field to a manufactured file

|Event|Source and persistence|Preview and authority|
|---|---|---|
|New Part|Only an empty editor. The existing document stays in memory. Confirm one complete primitive, parameters and solid root together. Add a new document in an active project; otherwise start standalone.|No empty Design, dummy history or export. Cancel the form, then cancel the blank workspace to return.|
|Open, first confirmation or document switch|New session at zero; first create cannot be undone. Mount key and stable ID scope selection. Undo stops at this valid baseline.|`Scheduler::open` clears scene and manifest; web driver drops stock. Even identical documents receive distinct tickets.|
|Type|Text belongs to the field. Tab changes focus, Enter in a text field applies once, Escape cancels. No blur commit. Composing key events bypass shortcuts. Navigation controls are inert and unload warning is best effort.|`set_draft(true)` cancels queued exports and marks in-flight artifacts discarded, including after Escape.|
|Reject|Keep draft and diagnostic, or reject a direct action in place. Keep accepted source, allocation set, selection, counters and history.|No job. A rejected direct action with no outstanding draft leaves the original job usable.|
|Accept, undo or redo|Publish candidate and request ordinary project save. History is session-local (64 snapshots, 4,096 reserved IDs). Branch clears redo.|Commit through the same scheduler; previous preview is stale. No geometry cache. Even rename needs an updated manufacturing job.|
|Build fails|The accepted Design remains editable, saveable and eligible for private backup. Repair or undo.|Last valid preview for this document only, or an empty view. No export or Prepare. Restart after a worker fault.|
|Current success|Saving may still be pending or failed.|One matching root. Scheduler checks epoch, request, revision, kind, scene, configuration, target and returned artifact. Prepare checks current source and inventory before enabling export.|
|Save fails|Unsaved status, Save now, rescue backup and save-as-copy/reload on conflict.|Independent of geometry eligibility.|

`solid_part::editing::accept` clones the bounded Session and project.
It calls `Session::apply` with the expected revision, validates
`Design::new` through `project::checked`, stages `add` or `commit`, checks
serialized project bytes, and compares mount, project ID, active ID and
document revision before installing. The Studio desk holds exclusive
access synchronously; the handler installs the returned session before
yielding to any render, task or browser callback. Rejection discards
candidates. There is no compensating Undo. The first primitive uses
`Session::new`; existing sources enter via `Document::open`.

The session revision counts accepted commands. Project document revisions
start at one and count changed Designs. A separate serial tracks dirty
project snapshots. Storage CAS checks both saved body and storage revision;
one write at a time prevents reordered completions. A late successful write
acknowledges its own snapshot and queues another flush if the serial moved.
The existing 180 ms timer, recovery slot and conflict flow remain in place.
See [M4.5 recovery](../m4.5/recovery.md). Wait for **Saved locally**.
Session-only work can be lost when closing the tab. A private backup
contains every committed document including trash and embedded headers.

Worker tickets are transient. Geometry equality, volume and history
position have no authorization role. Prepare stock is ticket-scoped;
the saved plan needs document ID, revision, digest and complete inventory.
Reconcile explicitly. A changed recipe starts unplaced. Undoing back to
the old geometry still requires review. No automatic repack. Existing
lock, exclusion, partial-plate, coupon and [recentring](../m5-followups/compatibility.md)
rules apply. Text undo stays in the input; Ctrl/Command Z and Shift+Z
outside fields target the part session; Prepare has separate placement
history. Save plan can upgrade the private file to v2. Keep a v1 backup.
