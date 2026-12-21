# Prepare architecture

The [plan](plan.md), [solver comparison](packing-research.md) and
[importer review](3mf-compatibility.md) preceded integration.

## Boundaries and identity

* `generators::prepare` owns the serializable model and pure Rust packing,
  validation and reconciliation. The `kernel` adapter measures the retained
  job. Studio and `cad prepare` use the same implementation. No renderer,
  storage or kernel dependency in the solver. No new JS runtime or production
  packing dependency. The comparison crates have a separate lockfile.
* A design defines reusable solids and assembled occurrences. **Stock**
  expands printable occurrences, even those hidden in Design, skipping
  every reference. Manifest occurrence ID is preferred. Where unavailable,
  the fallback is the definition ID and its one-based occurrence ordinal;
  that fallback cannot track arbitrary reordering of identical anonymous
  occurrences. Never use a display label as a geometry key.
* A **copy** requests one physical object. Initially each printable occurrence
  has one root. Duplicates are independent extras; Remove excludes a root
  or deletes an extra. Included copies may remain unplaced. Record identity,
  inclusion, source occurrence and definition, geometry digest, current
  plate, lower-left XY, turn, permitted turn mask and lock. IDs increment
  within a plan. Repeated recipes can share the underlying mesh. The example
  has four definitions, five occurrences, five requests, five build items.
* Each plan carries its document ID, committed revision and SHA-256 of
  the serialized job design. A second digest per definition covers
  `print-v1`, the component recipe where available (including materialized
  layouts), sorted unique print-oriented vertices rounded to 0.00001 mm,
  outward dimensions and print transform. This is a conservative matching
  aid, **not an authenticity check**. It does not encode face connectivity.
  A new tessellator may require review even for an equivalent solid.
  Export always uses the current manufacturing mesh.
* The active document and revision are checked by Studio or CLI, separately
  from the worker ticket. An A → B → A edit still requires review. Stored
  plans also need an exact set of root occurrences and matching definitions
  and geometry for all copies. A changed label, assembly translation or
  reordering can invalidate the design digest without changing a recipe.
  On explicit review keep matches by occurrence **and** geometry, rebind
  definition IDs, drop vanished or superseded copies (including extras)
  and seed new roots unplaced. This is undoable in Studio. The CLI writes
  a separate project after repacking. Neither guesses by size or list index.

## Profile and placement contract

All distances in plan/profile v1 are signed integer µm. UI and CLI show
mm. Physical bed width, depth and height are positive and bounded at
2,000 mm. The printable rectangle and up to 16 rectangular exclusions
are `[x,y,width,depth]` inside the bed. The edge inset applies inside
the printable rectangle; the gap applies between copies. A1 is a nominal
256 mm cube. Generic starts at 220 × 220 × 250 mm. Selecting a preset
resets its constraints; Custom exposes the editable rectangle and exclusions.
All plates in one plan share this profile.

The bed origin is front left. X goes right, Y away, +Z up. Start with
local manufacturing vertices. Apply the definition's print rotation
without assembly or row translations. Then rotate by the allowed multiple
of +90° about Z. Translate by `(X,Y,0) − rotated_min`, including negative
local minima. For each axis take min/max **after** the print rotation;
the additional quarter turns only permute and negate axes. Core stores
the three transformed axes followed by translation as 12 row-vector
coefficients. The f32 preview receives the same basis and translation.
No arbitrary tilt, reflection, unit conversion or scaling. Size is ceil
of the measured extent in µm; even a tiny positive roundoff can add
1 µm, e.g. the 6.25 mm plate displays 6.251 mm clearance height.

The [solver](../../crates/generators/src/packing.rs) operates on half-open
rectangles. Descending area, descending long side, occurrence, then numeric
copy ID determine processing order. Extend the positive X/Y sides of
each copy and the usable bed by exactly one gap. Insert locked copies
first. Exclusions are hard obstacles; the inflation can also leave extra
space on their low sides. For each allowed turn and supported X (left
edge or obstacle right edge), scan by increasing obstacle Y to the first
free interval. Minimize enclosing area, then longest side, Y, X and
turn. With no fixed obstacle, center the group using remaining whole µm.
Existing plates are visited in order. **Arrange all** creates a plate
only when something fits; empty existing plates remain editable.
**Arrange current** considers that plate and unplaced copies, preserving
placements on other plates. There is no random seed or unbounded retry.
At most 64 copies and 64 plates, IDs below 1,000,000; i64 area arithmetic
is bounded by the profile and manufacturing coordinate limits.

The [independent placement predicate](../../crates/generators/src/prepare.rs)
checks actual uninflated extents against inset, obstacles and height,
then every pair on a plate: separation in X **or** Y must reach the gap.
Equality passes. Rectangles can reject feasible nesting. A heuristic
miss isn't proof of impossibility. Missing copies, disallowed turns,
invalid pins, collisions, exclusions and stale inputs block complete
export. A deliberately selected nonempty plate is checked separately;
its partial status remains visible. Empty plates have no file. Field
subrack and forked subrack components stay restricted. The nominal
coupon requires the four approved specimens together, no extras or
exclusions, even in a selected export.

## Studio and persistence

`Operation::Export` carries the private stock request and prepared
exports. Epoch, request, design revision, format and payload must match.
The stock cache is scoped to the current epoch and revision. Prepared
payloads do not become filenames or artifact metrics. While transferring,
editing and a second export are inhibited. A failed transfer allows
plan recovery; return to Design to restart CAD.

The bed is a scaled DOM diagram of conservative rectangles. Pointer
capture converts CSS deltas to µm. Drag updates only the draft; release
creates one undo entry. Escape, capture loss and pointer cancellation
restore the prior state. The local 64-entry history is independent of
Design. Perspective reuses `dioxus-viewport` and shared preview bodies
with per-copy instance IDs. Selection maps back to the same copy list.
No change to the viewport project, camera contract, CAD assembly, Design
export menu or the original row arrangement.

Without plans the [M4.5 format](../m4.5/format.md) remains v1. The first
explicit plan commit writes **project v2**, with at least one per-document
`plan` and the same design revision. Parsing checks version, sizes,
identity and structural validity, including inactive documents and trash.
This intentionally permits a stale or colliding working plan. Export has
stronger requirements. Variants and assembly forks start without a plan;
trash/restore retains plans. Existing 8-document, 1 MiB design and
9 MiB project ceilings remain. No mesh, preview buffers or undo stack in
the project. The existing IndexedDB bridge, compare-and-swap, previous
save, consent, session-only and private backup paths apply. No database
upgrade. Until Save plan, edits are local to the workspace. Older readers
refuse v2; use a separate v1 backup for rollback.

## File boundary

Re-measure on worker export. Native commands build a fresh job and
measure once per invocation. Check transformed production vertices against
the plan (1e-8 mm numerical tolerance), proper rigid matrix, triangle
indices, nondegeneracy and positive signed volume. The separate test
reader checks topology and OPC. Each `part-NNN` is a plate-local
sequential name. Each Core file has just `[Content_Types].xml`,
`_rels/.rels`, `3D/3dmodel.model`. The outer ZIP contains only
`plate-NNN.3mf`. Never put plan JSON, filenames from input, recipes,
paths, STEP, labels, diagnostics, hashes, thumbnails or vendor settings
in these outputs. The geometry itself can be sensitive. All files remain
private under the [distribution decision](../m1/distribution.md).
