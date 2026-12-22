# Evaluation and integration record

## From source to geometry

1. Validate the [whole input](document.md). Use immutable source snapshots.
   Resolve parameter expressions by ID with memoization. Lower explicit
   typed inputs to a DAG; ready nodes break ties lexicographically by
   stable ID; preserve operand order inside a node. Never depend on hash
   iteration or face traversal order. Full builds and cached builds use
   the same deterministic plan. Lab tape instead obeys authored order.
   Lab scans all remaining steps for readiness and validates missing links
   by scan: quadratic worst case at fixed arity. A sorted ready set plus
   adjacency lists would avoid repeated scanning if it matters.
2. Evaluate once per required producer; fan out immutable result handles
   to consumers. The lab builds all steps, even unused tools. Later skip
   unreachable kernel work after structural validation and mark unbuilt
   results explicitly. `pair` builds one blank and reads it twice.
   IDs distinguish left/right even with equal dimensions. A mechanism for
   identical downstream operations to share by content was **not** tested.
3. Emit only explicit final bodies. Keep part-local f64 B-reps in a single
   worker/job context. Do not equate exact representation with mathematically
   exact floating-point arithmetic. Keep OCCT's pinned internal tolerances;
   no silent retry with shifted inputs or relaxed fuzzy Boolean. Lab
   dimensions and 1 mm end overrun are independent of selection tolerances
   and [reader thresholds](plan.md). Check count, finite measurements,
   expected cuts, bounds, positive volume and generation diagnostics; for
   general solids require validated kernel analysis before enabling them.
4. Mesh per quality in local coordinates; [cad-kit](../../crates/cad-kit/src/lib.rs)
   uses absolute linear mm/angular radians: interactive 0.35/0.65,
   preview 0.1/0.3, manufacturing 0.025/0.12. Convert to f32 only after
   validation for GPU/packet or format requirements. At 1,000 mm a binary32
   step is about 0.000061 mm; never derive exact anchors, distances or
   Booleans from picks. STEP uses exact solids. The lab meshes **only**
   manufacturing quality. OCCT can attach triangulations to a shared
   TShape. Don't mesh shallow aliases concurrently. Compare coarse→fine,
   fine→coarse and fresh meshes on both targets; use a deep copy for
   isolation if needed, rebuilding any live join. See
   [references](references.md) and [kernel matrix](kernel-matrix.md).

## Invalidation, reuse and cost

Revalidate after every accepted edit. Seed the changed parameter/feature
IDs, compute old **and** new downstream closures including removed edges,
dirty roots, datum consumers, poses and reports. Reuse unchanged computed
values after equality and type checks. Lab `graph` checks per-ID typed op,
resolved f64 arguments and generation equality of every ordered parent
(`Rc::ptr_eq` on live internal entries). A rewire changes the op even
when the numeric inputs happen to match. `tape` retains only the longest
identical prefix. Both replace the cache transactionally after success.
No hash of user JSON, kernel address or saved cache. A valid cached output
still needs a fresh revision-bound scene. These caches live for a single
scenario/process, with one entry per step and at most one mesh per
published entry; staging can temporarily retain both old and new.

|Edit|Graph work in lab|Other consequences in proposed product|
|---|---|---|
|w 100→120|`hw,x`; rebuild `base,cut` (fillet: `stock,base,cut`). Reuse `tool`.|Hole frames shift ±10; attached children move. Stock geometry changes.|
|dia 4.5→6|`tool,cut`; keep blank.|Same anchor centers, changed bore clearance and recipe.|
|Suppress/restore|`cut` each; no modeling call on bypass, one new root mesh.|Lose/restore named hole ports. Refuse an attached consumer without repair in the same edit.|
|Independent swap and undo|No kernel work; order persists.|Rebuild timeline view, new revision even on undo.|
|Rename|No geometry changes.|Refresh labels, diff by IDs; preserve links.|
|Pilot Ø4→5|`pilot,left` only; keep `blank,ream,right`.|Only changed definition and its occurrences need new local meshes.|
|Blank height|Both drills and both cuts plus blank by dependency (inferred).|Both output recipes change.|
|Off-axis X 11→10|`off,key`.|Same extents and volume; print geometry still changes.|
|Bad parameter / empty common|No accepted draft / rejected kernel result; prior cache retained.|Block export, preserve last good display.|

In production start with a fresh evaluation option. Bound per-worker
geometry and mesh LRUs; existing [BuildCache](../../crates/cad-kit/src/cache.rs)
limits are 16 parts, 4,096 key bytes and 16 MiB mesh bytes. Don't assign
every feature a global part slot. Prefer one active revision's node table
with explicit cap, evict unneeded tools then fall back to replay. Count
live wrappers, meshes, capacity and high water under sustained edits and
document switches; drop prior cache on switch, restart, version change or
pressure. Never put kernel handles in undo, JS, project or renderer.

For wider reuse encode a domain-separated versioned tuple: operation
discriminant and revision, normalized typed operands (f64 bits, canonical
zero, reject nonfinite), frame, selector contract and resolved semantics,
ordered parent content keys and any placement **inside** the modeling
operation, tolerance policy, evaluator revision and Cadrum/OCCT/SDK build
and target. Use bounded exact comparison on hits or verify equal tuples
after a digest match. Scope separate logical bindings to document and
feature/role. Key meshes additionally by tessellator and effective quality.
Two identical definition instances can reference one local mesh under
two poses; occurrence visibility, camera, assembly placement and print
translation are excluded. Neither a content key nor approximate vertex
equality authorizes export.

## Walk one accepted width edit through Part Studio (proposal)

* **Source.** A custom Rust editor changes `w` on Apply (or completed
  drag). The headless `Parameters → Spec → Design` validator and compiled
  [generator catalog](../../crates/generators/src/lib.rs) accept one new
  revision. A separate invalid text buffer never updates saved input.
  CLI validate/describe/presets use the same schema; generate builds the
  same job with no UI. Structured clients submit checked edits. No script
  or callback crosses the file boundary.
* **Persistence.** Keep [M4.5](../m4.5/recovery.md) local consent,
  session-only option, 180 ms coalescing, strict multi-store transaction,
  exact expected body **and** storage revision, acknowledgement on
  completion, one previous distinct body and conflict rescue. A design
  revision, storage revision and transient runtime revision are different.
  Keep invalid-in-kernel intent recoverable. Project v1 without plans,
  v2 while any saved plan exists including trash. Older clients reject
  unknown models even inactive; preserve a compatible private backup.
  Compare features by ID, order separately (extend the M5 ordered-list
  normalization). Keep STEP text, project, labels, trash, manifest and
  bundles private; no automatic reads from paths or URLs, logging of
  user parameters or cloud persistence.
* **Execution.** Only the active design enters
  [cad-runtime](../../crates/cad-runtime/src/lib.rs) → worker → generator
  `Build` under `kernel` → `cad_kit::Job`. Schedule a new request,
  invalidate pending exports immediately and coalesce drafts. Commit
  the W120 build only for the matching document session, epoch, request,
  revision, operation and manifest; discard late W100. Cooperative cancel
  between features where possible. If a synchronous kernel call hangs or
  traps, terminate the worker, advance epoch and replay from input without
  the cache. Limit retries. Use a disposable child process for untrusted
  native jobs; `catch_unwind` cannot recover all C++ failures. No worker
  protocol change is required for whole-body interaction. Fine-grained
  trace queries would need a separate version review.
* **Presentation.** Show `draft`/`building`/`failed` separately from
  `shown revision` and `saved revision`. Invalid draft, superseded
  ticket, failed dependency, timeout or wrong inventory blocks all
  geometry downloads, stock generation and Prepare. Keep the prior
  preview grey and labeled; it cannot resolve live picks. A failed
  Boolean marks its step and downstream consumers blocked. Allow an
  independent step to be inspected separately; don't silently export it
  as the finished body. Retry/Undo creates a new revision. Gate transfer
  again on receipt and disable overlapping exports.
* **Assembly and BOM.** Register a single-root part as a compiled
  [component](../../crates/generators/src/assembly.rs) with `Anchored`
  frames derived from validated dimensions. Insert a self-contained
  recipe snapshot; if offering a materialized fork, use the existing
  layout/`Expansion` path and include quantities and historical origin.
  No live project links: a variant, existing fork or other assembly is
  unchanged. To propagate there explicitly replace the definition in
  that document. Two instances share one definition; BOM quantity two,
  no drill/tool line. Make independent clones the definition and rebinds
  one occurrence. Recompute children from `parent_world × parent_anchor
  × offset × inverse(child_anchor)` ([M3](../m3/relationships.md)).
  Local STEP stays local; assembled STEP uses world poses, GLB Y-up
  metres, ordinary printable output its existing print layout.
* **Prepare.** For the edited document discard live stock and risk
  acceptance. Even order-only, rename and A→B→A revisions require review;
  untouched documents keep their plans. [Material](../../crates/generators/src/prepare/kernel.rs)
  remeasures manufacturing vertices and hashes job design and `print-v1`
  (recipe when available, sorted rounded unique vertices, outward µm
  size, print pose). Keep these existing conservative checks separate
  from the node cache. Check ID/revision, digest and complete root
  inventory. W120 supersedes W100 copies **including extras**: on
  explicit reconciliation rebind matching occurrence+geometry, drop
  vanished/changed copies, seed new unplaced roots. No automatic repack.
  Use definition print rotation, allowed Z turn and lower-left minus
  rotated minimum, independent of assembly transforms. Revalidate bed,
  gaps, locks, exclusions, height, restrictions, orientation and current
  production triangles; preserve [import risk](../m5-followups/compatibility.md)
  acknowledgement and named Core items per copy. Digest collisions or
  matching boxes alone cannot prove equivalent intent. No plan, project,
  vendor metadata or construction geometry in geometry-only files.

Preserve the application-private registry, editor adapters, lowering IR,
cache, diagnostic extensions, kernel selection tables and worker messages.
Version the accepted source and supported command behavior. No plugin ABI.
