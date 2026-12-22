# Evaluation and M6.2 handoff

## Trust boundaries

Only the compiled registry selects a builder. `solid_part/compile.rs`
resolves the full source including suppressed and unused inputs.
It derives typed edges, a sorted topological schedule and the active
dependency closure. Full replay evaluates each active producer once.
The kernel owns local solids in one synchronous job. Transforms operate
on shallow located copies. Booleans borrow inputs, requiring one solid
from **each** binary operation. Mesh only the root after evaluation.
No per-feature cache or persistent handle. Separate part-local operations,
assembly poses and print poses. Interactive, preview and manufacturing
tessellation continue to use cad-kit settings. STEP uses the B-rep.

* `build.empty` and `build.multiple` are the two `NotOne` outcomes.
  `build.kernel` reports other fallible Cadrum errors. Check positive
  finite volume above 10⁻⁷ mm³, bounded coordinates and Boolean volume
  consistency. `build.overlap` rejects zero-volume union contact.
  Union and common may return a containing or contained operand when
  overlap is positive. Each subtraction must remove material
  (`build.cut`); union overlap and removed volume must exceed the larger
  of 10⁻⁷ mm³ and 10⁻¹⁰ of summed or target volume respectively.
  Through tools in the examples overrun both ends by 1 mm. The engine
  never perturbs geometry to make a cut succeed.
* No universal public validity analyzer in Cadrum 0.9.3. The independent
  checks qualify the exported cases only. The print guard checks the Core
  weld and paired directed edges and volume within 0.2% on manufacturing
  tessellation, including STL requests. It does not certify every curve,
  the eventual f32 rounding, vertex links, or printability. A native
  exception, memory exhaustion or synchronous hang may kill a job.
  Run untrusted native jobs in disposable processes with external limits.
* SHA-256 signature: domain `solid-part/1`, root, active ordered feature
  IDs with operation, ordered links and resolved value bits. On bypass
  include only the ID and target. Labels, display order and inactive
  geometry are excluded. Equal resolved operands can leave geometry
  unchanged. `affected` uses changed definitions and both old and new
  downstream edges. Root selection can change the signature without
  changing a feature definition. `--evaluate` traces actually evaluated
  features and modeling calls (primitives, profile edges, extrusions,
  placements and Booleans; inspection, shallow copies and mesh excluded).
  `Evaluation` drops its previous result before a different build and
  supports forced replay. A memoized volume never authorizes manufacturing.
* The private command session is synchronous. The production Studio
  path remains `cad-runtime → engine-worker.js → cad-worker::Job →
  generators::generate_cached`. No solid-part cache key. The worker
  frees the previous job before building. Keep matching document session,
  epoch, request, revision, kind, configuration, scene and inventory guards
  through export receipt. Restart after trap or timeout; discard late work.
  Do not feed stale previews to Prepare or geometry downloads.

## Next editor (M6.2, deferred)

Replace only the read-only Studio branch for `solid-part`. Keep drafts
local; parse text with `Document::parse_expression`. Show errors beside
the field by code, pointer and ID. Require Apply to commit one `Command`
at the expected revision. Stage the project change together with the
session change; do not advance either on conflict or budget failure.
Use stable IDs for focus and selection; offer keyboard reorder, explicit
rewire, suppress/restore and Undo. Keep the saved label, shown revision
and live build status separate. Invalid drafts block downloads. Display
the last good preview with a stale label after rejection; preserve accepted
intent for repair, save and private backup. A presentation-only edit
can keep its session result; never send an older job's manifest or
configuration for the new revision. Bind a fresh job before export.

After **every** accepted Design change (including undo back to the same
geometry) clear live stock and recentering acceptance. Require plan
document ID, revision, source digest and complete inventory. Reconcile
only on request; changed copies start unplaced. Do not repack automatically.
Keep locks, exclusions, scope, coupon and partial-export rules unchanged.
Test separate text/command/placement undo and narrow keyboard layouts.

## Future assembly snapshots (M6.3)

Embed one complete validated Design snapshot per definition in assembly
v2 after registering the component. Two occurrences can share it;
independence clones the definition. Resolve frames with the M3 rule
`parent_world × parent_anchor × offset × inverse(child_anchor)`.
Use `(definition, feature, role, element path, frame version)` bindings.
Current `explain` reports `datum.xy`, primitive and placed `.base` frames
and active Difference `.tool/<producer>` construction frames where
analytic placements are known. Element suffixes are zero-based `/x/y`,
inner pattern first. For example `holes.tool/array/1/1` is at (42,22,−1)
then (52,22,−1). Its Z axis follows the tool. A tool origin is distinct
from a stock-surface intersection. Require a separate verified surface
rule before offering a hole-top mate. Suppression removes the cut's frames.
`frame(key)` rejects a missing frame. A later assembly must refuse a
dangling attachment unless explicitly rebound or detached in that batch.
Never infer an axis from a tessellation or assume a kernel face ID is
unique. No linked projects, persistent geometry links or assembly
insertion UX in this increment.
