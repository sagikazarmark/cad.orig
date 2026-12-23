# A selection has a lifetime

## Trace today

1. In the [published scene core](https://github.com/sagikazarmark/dioxus-viewport/blob/v0.1.0/crates/dioxus-viewport-core/src/scene.rs), `Scene::trace`
   transforms the camera ray into body coordinates and tests local
   triangles. `Hit` carries mesh revision, part, instance, triangle, local
   face key, world point and distance. Match occurrence identity through
   that scene. A GPU buffer slot or highlighted face has no document life.
2. [Job generation](../../crates/cad-kit/src/lib.rs) uses a local mesh.
   [packet](../../crates/cad-kit/src/packet.rs) converts f64 positions and
   normals to f32, remaps Cadrum per-triangle face IDs by first encounter
   into dense u32s, then discards the map. Segments from NaN-delimited
   polylines have no edge identity. No inverse topology service exists.
3. [Worker JS](../../web/engine-worker.js) owns one `cad.Job`, frees the
   previous job before building and transfers bytes. [Runtime](../../crates/cad-runtime/src/lib.rs#L393)
   checks tickets and scene/manifest. A last-good visible mesh can thus
   outlive its exact solid. Mesh revision alone cannot distinguish
   replacement, document switch or worker restart. The host owns those
   lifetimes across [viewport updates](../viewport.md).
4. With a *future* same-job query, return `(epoch,request,revision,
   document,occurrence,root,mesh generation,triangle)` to the worker.
   Validate all fields, current ticket and triangle range; check that
   exact packet's local key, retain its original `mesh.face_ids[triangle]`,
   then collect **all** matching exact faces of that solid. Require a
   unique verified match with consistent surface and orientation or stop.
   Discard the join with the mesh. No global pointer map. This would
   recover a live entity only. Create a durable reference only when a
   supported design rule reproduces that selection exactly; show the rule
   and get consent. Whole-body and named-datum interaction needs no new
   query protocol.

## Evidence against an unconditional join

[Kernel probe](../../experiments/m6/src/kernel.rs) on both targets:
28/28 slot triangles mapped one-to-one **per lookup** to a unique face.
The rounded extrusion had **10 faces and 9 IDs**. Gathering triangles with
all three points at Z=0 and Z=5 gave the same singleton ID in each set.
`TShape` ignores location. A shallow translated box also reused face IDs.
Even within a single revision, a cap highlight can include the other
cap. Refuse ambiguous joins before attempting any subsequent naming.
See [known issue](upstream/issues.md).

The [native reorder control](experiments.md#cost-and-correctness) locates
the single cylinder analytically on STEP readback. A presentation move
preserved its axis, while exchanging transform order moved it from (0,11)
to (−5,16). Keeping a cached position would have identified the wrong place.

|Strategy|What persists|Change, evidence and limit|
|---|---|---|
|Semantic|Stable producer ID, output role, local frame version and key, e.g. `cut.hole.ne.top`|Compute `(w/2−inset,d/2−inset,h)`; moves from `(42,22,5)` to `(52,22,5)` independently of tessellation. Suppression removes the hole port, deletion breaks the producer link. Reorder preserves IDs. Hole positions measured; publishing these as anchors is proposed.|
|Analytic|Rule over a typed producer with a cardinality contract|Probe on 100 and 120 boxes: exactly four vertical edges; asking for one is ambiguous. On the 10 cube the vertical at `(0,0)` disappears after R1. A filleted box can have vertical seams, hence the rule is scoped to the unmodified box. The successful campaign swapped tool/base and undid without changing output.|
|Kernel history|Transient pairs scoped to operand generation and result; record user intent separately|Cut 10 cube with `[4,6]×[−1,11]×[6,11]`. Z10 top became two; both `[post,src]` pairs recovered. Fill with `[4,6]×[0,10]×[5,10]`, then clean: three top faces became one with three contributing pairs. Imported split STEP had zero pairs. R1 fillet reported six face pairs; no generated-edge lineage contract.|

OCCT can describe generated, modified, deleted and many-to-many results.
The [source trace and A8 example](research.md#a-split-followed-by-a-merge-can-hide-the-wrong-face)
show how a one-result selector can pass after a merge while changing
meaning. The pinned Boolean relay stores at most one source per post ID;
`clean` follows a separate path. No pair can mean unchanged, removed,
unsupported or lost. No deletion inference. Save/rebuild reproduces
operations, never history numbers. A new bridge would need generated and
deleted events, input roles, edge relations, placement-aware handles and
merge tests across multiple steps. OCAF alone cannot populate that record.

## Proposed reference contract

Examples (design sketch, outside the experimental serializer):

```json
{"producer":"cut","port":"hole.ne.top","kind":"frame","version":1}
```
```json
{"producer":"stock","port":"body","kind":"line_edge","rule":"outside_vertical","frame":"part","count":{"exactly":4},"epsilon_mm":0.000001,"axis_cos_min":0.999999999}
```

In the release allowlist derive the four expected lines from box dimensions.
Match both endpoints in either order to Z=0,h at each signed nominal corner
and require straightness by construction. The experiment checks deltas
and tangent only on known boxes. Order by signed X then Y in part space,
one match per slot, never by enumeration. To target a single corner add
signed slot `(+,+)` and require exactly one. For a planar predicate require
analytic plane, outward normal via `project` (surface axis alone can be
reversed), local plane offset within epsilon, known support and ownership.
Order display candidates by semantic slot then local centroid; ties remain
ties. A split of an exactly-one support fails even if the click fell on
the larger child. A many-result rule must specify intent and bounds;
four means four. No closest, largest, first, implicit tolerance widening
or arbitrary matching. Defer general predicates until support and
membership are verified on both targets.

|Code|Actual vs expected|Repair|
|---|---|---|
|`ref.missing`|0; feature deleted, suppressed, or edge gone|Undo, restore producer or replace with datum.|
|`ref.ambiguous`|2 vs 1 on slot, 4 vs 1 on symmetric box; merged ownership unknown also blocks|Highlight all candidates separately if reliable; otherwise list coordinates and owners. Narrow the rule or create an explicit plane.|
|`ref.stale`|Different ticket, occurrence, root or mesh generation|Discard hit, wait for the requested revision, select again. Never replay a stale click.|
|`ref.unverified`|No provenance, conflicting join, incomplete support check|Offer only named construction references.|

Use the [diagnostic envelope](document.md), include old rule, affected
features and proposed replacements. Re-evaluate the edited branch and its
dependents in a preview; commit all rewires as one undoable transaction.
Export remains blocked through ambiguity. Defer sketch-on-picked-face,
fillet/chamfer on arbitrary edges, tangent chains, projected topology,
face mates, persistent imported subshape edits and edge drag. Provide XY,
XZ, YZ, offset datums, named planes, hole frames and known primitive rules.
