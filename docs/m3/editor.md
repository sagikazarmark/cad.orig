# Assembly editor

Start at `/studio/?model=assembly&multi`. Open `examples/mount.json`
to use the original free positions, or `examples/attached.json` to
open with both relationships in place. The tree groups children under
their parent without changing the order used for scene IDs or export.
Click a row or pick a visible occurrence. Face numbers last one revision.
Visibility is per occurrence and temporary. Reference status is per
definition and persisted.

## Editing

* **Attach** on the child opens a Dioform editor. Choose the child
  anchor, parent occurrence and parent anchor. **Preview alignment**
  computes a coincident alignment and shows its frame. **Confirm
  attachment** records it. Cancel leaves the document alone. Reattach
  starts at identity offset. A cycle or missing anchor blocks confirmation.
* On an attached occurrence the numeric translation and extrinsic XYZ
  angles are the offset in its parent's anchor frame. **Detach in place**
  writes its resolved world pose. Free occurrences use world inputs.
  Apply submits all fields together. Escape cancels the draft.
* **Move / rotate** exposes axis handles on a visible free occurrence
  in the assembled view. Drag a shaft for translation or a ring for
  rotation around that occurrence's origin. Switch world/local axes;
  snap rounds displacement from the start to 1 mm or 15°. The numeric
  editor remains available for keyboard placement, including an axis
  viewed end-on. **Fit** or orbit to recover a handle outside the frame.
* **Duplicate** shares the definition and makes a free copy of the
  current world pose displaced by 20 mm along world X. It copies no
  descendants. **Make independent** splits the selected definition
  without changing its links. Referenced parents require explicit
  detach of direct children before removal. Undo steps through removal
  and each detach. Removing the last instance also drops its definition.
  **Reference only** excludes all copies from manufactured geometry.
  Hiding a parent leaves child placement intact.

## Transaction boundary

`studio/src/assembly/interaction.rs` captures the selected index,
document, revision, editor epoch, source geometry, world frames and
descendant membership. Each move evaluates the absolute displacement
from the starting frame. For world rotation it conjugates the rotation
by the pivot translation. Local displacement postmultiplies the start.
The same world delta premultiplies every descendant. No incremental
Euler updates or worker jobs are needed. Only panels and a short text
readout subscribe to pointer motion. Independent cameras keep their
framing fixed during manipulation; navigation and picking pause.

`Scene::reposition` updates bounds and the occurrence index, retaining
immutable local meshes and mesh indexes. The three pipelines retain
their own caches and coalesce scheduled frames. Disabling retention
with `&uncached` is a diagnostic control. Pending edits revoke download
eligibility, including any export already in flight.

Release rechecks the revision, epoch and original document. A changed
valid placement enters the ordinary validation and history path once.
The local frame bridges the trip to the worker. A worker rejection
leaves the previous accepted scene and disables export. Use Undo or
repair the rejected design. Cancellation discards the trial; no history
or CAD job is created. History retains up to 64 snapshots. Reload clears
history, temporary visibility and selection.
