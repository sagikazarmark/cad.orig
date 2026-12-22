# Decision · conditional go for a small private part authoring milestone

1. **Save the user's feature history with explicit typed links.** Each
   operation and named value has a stable ID. A separate list of root
   outputs states what the part contains. Derive a dependency graph,
   evaluation order, exact shapes, references to live topology, meshes
   and export jobs. Keep assembly and bed placements separate. No second
   persisted graph, source script or CAD database. [Alternatives and
   sensitivity](architecture-options.md).
2. **The pinned native and browser kernels made the parts.** Both executed
   box, cylinder, cone, sphere, placement, mirror, four-copy pattern, union,
   difference, common, extrusion, fillet, chamfer, STEP round trip and
   topology probes. Rely first on part-local planes, named outputs and
   explicitly constructed hole centers. A four-edge rule worked on a
   known box. General subshape naming is unsafe: the two extrusion caps
   actually shared an ID. There is no public general solid validity check
   on this pin. [Matrix](kernel-matrix.md) · [reference evidence](references.md).
3. **Invalidate along links; review manufacturing at document scope.**
   Width changes blank, center expressions, pattern cut and any consumers
   of moved frames. Diameter changes drill and cut. Editing the pilot
   leaves the clearance lug intact. Swapping independent definitions
   changes no geometry. Every accepted change including Undo makes that
   document's saved plan require review. Existing forks are snapshots.
   Never export a last-good result as current. [Boundary trace](evaluation.md).
4. **Evidence is bounded.** Fresh full builds and incremental runs agreed
   on this corpus on Linux and actual Chromium worker WASM, including
   recoverable failure. Both sets of exported files passed independent
   dimensional and topology checks. File restart and late-result simulation
   ran natively. Assembly, CLI registration, UI, project recovery and
   Prepare behavior for this new family are designs informed by earlier
   milestones. No production integration, general robustness, performance
   guarantee, physical or redistribution qualification. [Results](experiments.md).
5. **Ship a narrow path first.** Start with a centered box or analytic
   rounded blank, one reusable through cylinder and single/four-position
   subtraction, named dimensions, explicit output and existing placement
   and export paths. Use full replay until caching earns its cost. Keep
   free sketching and arbitrary face selections out of this milestone.
   [Implementation prompt](implementation-handoff.md).

## Gates for the next private milestone

|Area|Decision|Reason and smallest test to close remaining risk|
|---|---|---|
|Document semantics|**Go**, bounded vocabulary|Strict typed reads, round trips, rejection, shared values and roots worked. Before freezing a version run one registered payload through CLI, UI, project containing inactive and trashed copies and an old reader. Require unchanged older records after refusal.|
|Exact execution|**Conditional go** for allowlisted inputs; **hold** general solids|No general validator or universal exception boundary. Sweep minimum radius/clearance just below, at and above limits on both kernels with independent STEP analysis. Before widening, expose a checked analyzer in a disposable bridge and reject a known invalid shell; inject a worker trap and native child failure.|
|Reference stability|**Go** for IDs and formulas; **hold** arbitrary topology|Named role bindings survive replay by construction. Test a new hole frame with an attached rotated child through W120 and suppression refusal. Before arbitrary picking, demonstrate distinct cap joins, explicit split/merge/deletion and rejection of symmetric ties after restart on both targets.|
|Incremental caching|**Conditional go**, optional|Graph halves work on the two-lug edit; little gain on diameter. Run alternating preview/manufacturing quality, eviction, failed Boolean and rewire vs fresh jobs for 1,000 edits, compare live handles, worker capacity and RSS after warm-up and replacement. Disable on any mismatch or sustained growth.|
|UI feasibility|**Conditional go** for a history and inspector|Existing viewport and forms support body-level interaction. Have a keyboard and a pointer user make, reorder and repair a plate without a topology pick, including a narrow view. Verify focus, status and stale export lock. No user trial yet.|
|Implementation readiness|**Conditional go** for the vertical slice only|One new catalog entry must reach a fresh CLI and real worker with the same accepted input, then a linked-by-ID assembly snapshot and stale-plan rejection. Stop expansion if that requires a project migration, broader selection or uncontrolled kernel failures.|

The simpler runner-up is a tape of named instructions with prefix reuse.
It is a reasonable **execution fallback** under the same wire contract.
Prefer its stricter source order if typical histories are linear, user tests
strongly favor implicit sequence and its replay meets budgets, or if the
extra graph maintenance fails to buy branch savings on real documents.
The [score reversal](architecture-options.md) under a strong simplicity
preference matters. Reconsider the kernel only with a measured replacement
on both targets, including STEP, recovery, provenance and license review.
Silent wrong geometry, intent loss or nondeterministic semantic replay
veto a rollout regardless of measurements.
