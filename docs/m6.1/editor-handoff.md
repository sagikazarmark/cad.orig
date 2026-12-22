# M6.2 editor handoff

M6.1 leaves `solid-part` read-only in Studio. Start the next milestone
with the [plate commands](../../examples/solid/plate.edits.json), the
[session API](commands.md) and the [observed changes](evidence/replay.json).
Keep the editor opt-in by model and the viewport unchanged.

## What the UI needs to distinguish

|Event|Source and focus|Preview and actions|
|---|---|---|
|Open or switch|`Document::open`, then `Session::new`. Key selection by document and ID. Never reuse another document's undo stack.|Drop previous stock, pending downloads and transient acceptance. Request the selected Design.|
|Type `width /`|Keep the text and caret local. Show the syntax location. Preserve the committed expression.|Use `Scheduler::set_draft(true)` to block downloads, including late replies. Escape cancels.|
|Apply `120mm` to `width`|One `Formula` at revision 0. After success, show `width`, `x`, `px`, `blank`, `first`, `array` and `holes` as affected.|Commit the Design. The old preview is stale until the current reply. The +X tool offset moves from 42 to 52 mm.|
|Delete `tool` alone|Reject with `ref.missing`. Keep the old selection, revision, undo and redo. Offer a batch with explicit rewires.|No new build. A pending invalid draft keeps export blocked.|
|Suppress `holes`|Keep its operands and check them. Only `blank` and the bypass are active. Hide the cut's four construction frames.|One printable body, no drill inventory. Restore brings the holes back.|
|Move `tool` to row 0|Reorder by ID. Keep keyboard focus on that same row.|Same synchronous signature. A Studio job still needs the current source for export.|
|Set `shift` to `20mm` on `common`|Accept and back up the source. Show `build.empty` on `overlap` with input IDs. Provide Undo and repair to `5mm`.|Keep the last valid preview labeled. Block manufacturing until recovery. Restart CAD after a trap or timeout.|
|Undo to a previously placed shape|Restore the source on a new revision. Distinguish field undo, document undo and placement undo.|Retain the old saved plan for explicit review only. Never revive its authorization by equal volume or equal geometry signature.|

Use the [scheduler](../../crates/cad-runtime/src/lib.rs) for preview,
commit, export and restart. The session, project, storage and worker have
separate revision domains. Before publishing a staged batch, check the
active document and project budget together. Keep the existing durable
save and conflict flow: a failed storage write needs visible unsaved
status and a recoverable private backup. A new editor must add integrated
tests for this boundary.

## Acceptance before enabling interactive creation

Replay the table keyboard-only at narrow and wide sizes. Include IME
composition, Escape, Tab, focus after reorder and a status announcement
for failed builds. Verify that late replies after A → B → A, a project
switch, an export in progress and a worker restart cannot revive old
geometry. Compare every accepted edit to fresh CLI output with the
[independent readers](testing.md). Exercise Prepare review with width
edit, undo and changed inventory before enabling any export. Keep the
[assembly and frame work](evaluation.md#future-assembly-snapshots-m63)
for M6.3.
