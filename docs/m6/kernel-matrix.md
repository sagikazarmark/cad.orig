# Exact kernel boundary

**E** = executed here in release Rust (N: Linux; W: dedicated Chromium
module worker, actual C++ kernel). **S** = inspected only. **—** = no
public general operation found on the pin. An E covers the example in
the last column. It doesn't qualify the parameter domain. Both run the
same [Rust adapter](../../experiments/m6/src/kernel.rs); see
[probe data and tests](evidence/run.txt). Source links retrieved 2026-12-22.

|Operation|N|W|Cadrum 0.9.3 → OCCT path; failure / extension|
|---|---|---|---|
|Box|E|E|`Solid::cube` → `BRepPrimAPI_MakeBox`, 10³, two corners. Validate all spans first; returns Solid directly.|
|Cylinder|E|E|`cylinder` → MakeCylinder; bore D/2 along nonzero +Z. Positive radius and finite vector required; direct.|
|Sphere|E|E|`sphere(2)` → MakeSphere; volume 33.5103; direct.|
|Cone|E|E|`cone(2,1,5Z)` → MakeCone; 36.6519. Guard nonnegative unequal radii, nonzero axis; direct.|
|Transformed copies|E|E|`shallow().translate/rotate_z` → located shapes; 90° in radians. Shared subshape IDs; zero direction or invalid transform unsafe, rotation can panic.|
|Mirror|E|E|`mirror(0,Z)` rebuilt cone, center Z −1.9643. Rebuilt IDs; validate plane and orientation. Reflection belongs to modeling only.|
|Rectangular pattern|E|E|No pattern object required. Four located tool handles, one difference. Preflight span, clearance, multiplicity and bounded expansion.|
|Union|E|E|`(&a+&b).build()` → `BOPAlgo_CellsBuilder`, overlapping boxes 1600 mm³. Single-root contract rejects multiple pieces.|
|Difference|E|E|`Boolean::from(&a)` folded `- &tool`, `build()`; four open cuts and a partial slot. Empty/compound or kernel error rejected; disjoint subtraction can still succeed unchanged, so verify effect.|
|Intersection|E|E|`(&a*&b).build()` gives 400; [disjoint](../../experiments/m6/fixtures/empty.json) gives `NotOne(0)`; use `build_vec` only for explicit multiple outputs.|
|Profile extrusion|E|E|`Edge::line`, `arc_3pts`, `Solid::extrude` → wires, face, `BRepPrimAPI_MakePrism`; fallible. Closed analytic loop only. Cap ID alias, below.|
|Edge fillet|E|E|`fillet_edges(4,…)` → `BRepFilletAPI_MakeFillet`; require four vertical edges of the original box. `Error::Fillet` possible; empty input is a no-op in source. No general persistent edge picker.|
|Chamfer|E|E|`chamfer_edges(1,…)` → `BRepFilletAPI_MakeChamfer`; four edges, 980 mm³. Check set first and verify material removed; `Error::Chamfer` possible.|
|STEP|E|E|`write_step` → `read_step` via color streams; one slot solid, no history; errors mapped to I/O. Require expected count, source limits and validation. No imported editing.|
|Solid validity|—|—|`BRepCheck_Analyzer` exists in OCCT, used on a face internally. No general `Solid::is_valid` on this pin. A checked adapter or new vetted release required for in-process general validity; independent OCP checked **files** on both paths. Volume, `clean()` and meshing alone are insufficient.|
|Topology|E|E|`iter_face`, `iter_edge`, `Face::{surface,center,project}`, endpoints/tangents, `iter_history`, `Mesh::face_ids`; optional analytic surface, incomplete mapping. Need richer bridge for general ancestry, unique located IDs and full traversal.|

S for failure modes unless an executed example is given. Direct constructors
call C++ without a recoverable Rust return; don't probe invalid primitive
dimensions in a host editor. Fallible operations expose selected failures,
without universal exception containment. No production extension is needed
for the measured solids. The fillet and profile agree geometrically on the
checked plate. The profile constrains a planar outline before extrusion;
its radius belongs to that outline and propagates through the full depth.
A later 3D fillet acts on current edges, introduces blend faces and can
intersect earlier cuts or lose edges. It adds a selectable/suppressible
step and one retained intermediate. Moving it through a cut is a new
design. No topology equivalence follows from equal volume.

## What actually linked

* [Lock](../../Cargo.lock), [experimental lock](../../experiments/m6/Cargo.lock):
  MIT [Cadrum](https://docs.rs/cadrum/0.9.3/cadrum/) `=0.9.3`
  (crate SHA-256 `8d25d0d8f2fcd2f86064379c799ba260c82cf873a248b916282ea952282acc9e`,
  source `eec78062bae679cbf4b6645b507fda57005c6253`), cxx and cxx-build
  1.0.206, glam 0.33.12. [Rust solid wrapper](https://github.com/lzpel/cadrum/blob/eec78062bae679cbf4b6645b507fda57005c6253/src/occt/solid.rs),
  [C++ bridge](https://github.com/lzpel/cadrum/blob/eec78062bae679cbf4b6645b507fda57005c6253/src/ffi.cpp),
  [builder docs](https://dev.opencascade.org/doc/refman/html/class_b_rep_algo_a_p_i___builder_algo.html).
  `default-features=false` in M6 and workspace dependency (worker,
  cad-kit and kernel-enabled generators). CLI also depends directly with
  defaults, enabling `png`/tiny-skia there. Neither `pure` nor `source`
  used. No OCCT in the normal headless schema path.
* `occt-8_0_2_rev0`, upstream [V8_0_2](https://github.com/Open-Cascade-SAS/OCCT/tree/83f9abe9477af36e4ca218e1468068aed052779f).
  Use the [root verifier](../../scripts/occt.sh), [hashes](../../scripts/occt.sha256)
  and [worker SDK](../../scripts/worker.sh) unchanged. The manifest digest
  ends `4330a2a`; legacy-EH WASI sysroot, target `wasm32-unknown-unknown`.
  [Build script](https://github.com/lzpel/cadrum/blob/eec78062bae679cbf4b6645b507fda57005c6253/build.rs)
  lists 19 TK libraries including TKBO, TKBool, TKFeat, TKFillet, TKMesh,
  TKDESTEP; no linked OCAF driver stack. Supplier patches pr1–3 target
  `BRepFill_PipeShell`, `ChFi3d_Builder_C1`, `GeomFill_GuideTrihedronPlan`
  (see [patches](https://github.com/lzpel/cadrum/tree/eec78062bae679cbf4b6645b507fda57005c6253/patches));
  21 stubs including OS-dependent services, disabled `OCC_CONVERT_SIGNALS`
  and STEP rendering material dependency removal. M6 used verified binaries;
  [M1](../m1/distribution.md) reconstructed changes and explains provenance,
  LGPL/exception, commercial notice, relinking and private-use holds.
* [Upstream](research.md) and [issue ledger](upstream/issues.md): closed
  proposal #325 describes stronger behavior including validity and lineage.
  It was **unmerged** at lookup. Never count its description as a binding.
