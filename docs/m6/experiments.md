# Reproduction and observations

## Run from the repository root

Private local study, Linux x86-64. Follow the [root setup](../../README.md)
for `devenv`, Docker or Podman, Chromium and Node. Use Python 3.13
with the existing independent OCP reader environment (or create one
below). On NixOS expose the reader's libstdc++, expat, X11, libGL and
zlib directories via `OCP_LIBS` if necessary. Allow several GiB scratch
on the build volume. No shared production build or running server needed.

```sh
devenv shell
npm ci
export ENGINE=podman CHROME="$(command -v chromium)"
python3 -m venv experiments/m6/target/reader
experiments/m6/target/reader/bin/pip install cadquery-ocp-novtk==8.0.1.1.0
export PYTHON="$PWD/experiments/m6/target/reader/bin/python"
just -f experiments/m6/justfile ci
just -f experiments/m6/justfile summary
```

In `experiments/m6`, `just native`, `just tests`, `just bench`,
`just wasm`, `just check`, `python3 summary.py results` are individual
gates. `just ci` runs tests then both campaigns then readers and live
summary sequentially. Run `just summary` alone for the offline archive
(Python stdlib 3.13 only). `target/native/release/m6 check fixtures/plate.json`
prints the typed round trip; try `fixtures/invalid/units.json`. `probe`
exercises the matrix. `check fixtures/empty.json` **should** succeed:
the subsequent common fails at build time. Never use unwrapped Cargo for
kernel builds. First run needs verified archives, Cargo dependencies and
SDK image or network access. Set `CARGO_NET_OFFLINE=true` with populated
caches. [worker.sh](../../experiments/m6/worker.sh) seeds a separate
registry cache from existing worker archives if available, uses the root
verifier and image pin, and writes under the experiment only. Native and
worker Cargo targets are distinct. Common verifier staging is temporary.
Use disposable `results/` and `target/`; do not run two recipes against
the same target concurrently. No hosted CI or root workflow was changed.

## Baseline and evidence

All lab cases, negative controls and probes: [predeclared plan](plan.md),
clean main `b198b3eb05c6ce83bce57303c3f70d6c493c6ca2` before M6, no
AGENTS.md found. Since reviewed M5.5 `a331d95db6c013589f27c3e85e5a3f763465f60a`
the active follow-ups include packing, plan deletion and import-risk
review. Reviewed README, root/member manifests and locks, just recipes,
M1 distribution, M3 relationships/transforms/geometry, M3.5 memory and
references, M4.25 extraction and parameters, M4.5 format and recovery,
M5 adapters/storage, M5.5 Prepare and [follow-ups](../m5-followups/decision.md).
The isolated workspace has 95 registry entries matching root versions
and checksums plus the disposable crate. No product dependency or file,
database, viewport or staged project edits. Ignored inputs preserved.

2026-12-22, NixOS Linux 7.3.5 x86-64, Ryzen 5 5500. Native release
rustc 1.100.1 `20ddd0171` LLVM 23.1.5, cargo 1.100.1 `3acc79c0c`;
worker release rustc 1.97.0 `2d8144b78` LLVM 22.1.6 in
`ghcr.io/lzpel/cross-wasm32-unknown-unknown@sha256:8bc32f6a81d6e5dfef37d46c8f5a74b315fa528604a7aa140d073eeef4330a2a`,
rootless Podman, wasm-bindgen 0.2.130. just 1.59.0, Node 24.22.3,
Chromium 157.0.8103.78, Python 3.13.18, OCP 8.0.1.1.
See [pins and bindings](kernel-matrix.md). The final run used offline caches.

* [Sanitized log and full table](evidence/run.txt), [native samples](evidence/native.json),
  [browser samples](evidence/wasm.json), [geometry readings](evidence/geometry.json),
  [64 original STEP/STL files](evidence/geometry.zip), [SHA-256](evidence/SHA256SUMS).
  Check from `docs/m6/evidence` with `sha256sum -c SHA256SUMS`.
  From `experiments/m6`, `sha256sum -c ../../docs/m6/evidence/sources.sha256`
  checks the final [lab sources](evidence/sources.sha256), including the
  supplemental native tests added after the timed run.
  Raw row = `[case,zero_based_cycle,edit,mode,microseconds,compact_bytes,
  {hits,evaluated,calls,meshes,handles},error_or_null]`. `evaluated`
  includes misses attempted before failure and suppressed pass-through.
  `calls` counts modeling operations (edges, primitive, extrusion, blend,
  rigid placements, Boolean), excluding shallow copies, inspection,
  meshing, implicit OCCT internals and export. `meshes` counts root
  tessellations. `handles` counts cache-owned solid wrappers after a
  transaction, including old entries after rejection. It excludes
  transient tools, subshapes and OCCT allocations.
* The empty initial bindgen scaffold lacked exported intrinsics. With
  real exports but missing C++ initialization Chromium threw `null
  function` in `Standard_Type::Register` during the first line. Repeating
  with `WASM_NAMES=1` isolated the failure. Mirroring `cad-worker`'s
  single `__wasm_call_ctors` at startup fixed it. Native retries hit
  ENOSPC in clang; the serialized suite succeeded with the verifier.
  For tight disks, copy the lab sources, fixtures, manifest, lock and
  justfile under `experiments/m6` on a fresh executable scratch volume,
  plus root `scripts/{verified.sh,occt.sh,occt.sha256}`. Set `OCCT_CACHE`
  to the existing verified archive directory and run `just tests` there.
  The first mesh reader included nearby hole vertices on a corner's extended
  circle. Restricting the corner to its outward quadrant fixed that
  classification without changing the registered tolerances.

## Cost and correctness

[Campaign](../../experiments/m6/src/campaign.rs) rotates mode order by
cycle. Each edit times validation/lowering of an in-memory Doc (including
pretty size check), geometry and required manufacturing meshes. No
serialization of outputs, oracle comparison, UI, IPC, rendering or saving
inside these timers. First `start` per case is cache-empty; repeated
starts reset inputs, omitted from the table. Median / nearest-rank p95
in **ms**, 20 repeats per primary edit. Browser clock quantized near
0.1 ms; zeros are below resolution. Single host, serial campaigns, no
claim of click-to-paint timing or power/performance isolation.

|Edit|Native full|Native tape|Native graph|Worker full|Worker tape|Worker graph|
|---|---:|---:|---:|---:|---:|---:|
|W120|31.20/35.93|31.76/42.76|30.85/35.29|31.60/33.00|31.65/33.10|31.45/32.80|
|Ø6|31.37/34.91|30.18/32.81|30.86/35.15|31.20/32.40|30.20/31.80|30.30/31.70|
|Suppress|3.06/3.36|2.34/2.45|2.33/2.47|3.50/3.80|2.50/2.70|2.50/2.70|
|Restore|30.50/33.45|30.08/33.09|29.94/37.05|31.20/32.30|30.25/31.60|30.25/32.70|
|Swap|30.89/33.95|31.01/35.20|0.019/0.028|31.10/33.20|31.35/32.80|0/0.1|
|Undo|30.92/33.51|30.34/33.90|0.020/0.023|31.30/33.00|31.10/32.20|0.05/0.1|
|W120 via fillet|33.34/35.25|32.41/34.57|32.54/34.84|33.25/34.20|33.10/34.80|33.20/34.30|
|Key offset|5.46/5.67|5.41/5.51|5.44/5.56|6.00/6.20|5.90/6.00|5.90/6.00|
|Pilot branch|10.99/11.25|10.87/11.12|5.53/5.61|11.80/12.10|11.70/11.90|5.80/6.20|

Cold plate to STL: native 20 fresh subprocesses including process exit
40.03/41.27 ms. Five fresh worker modules to first size reply
313.6/319.1 ms, same browser session and loopback server; caches may
warm, no fresh-browser or network estimate. RSS and HWM both 35,168 KiB
at native sample end. Worker linear capacity **76,677,120 bytes**
after encoding rows and geometry (large JSON transfer unique to harness).
These are different metrics, not live-kernel memory or leak tests. Three
caches run together. Per-mode retained handles: plate 3, fillet 4, pair
5, largest fan 27, longest chain 100. No per-edit allocator census.

* Compact plate 656 bytes, fillet 711, key 527, pair 606 for both
  strategies. Plate width graph hits 1, misses `base,cut`, 14 modeling
  calls vs tape 16; diameter both miss `tool,cut`, 7 calls. Swap graph
  hits all 3, zero meshes vs tape 1. Branch graph hits 3, misses
  `pilot,left`, 4 calls and one mesh vs tape 1 hit, 4 misses, 8 calls
  and two meshes. An independent edit is genuinely skipped.
* Three exploratory cycles each: 8/24 consumers (1,110/2,482 bytes)
  graph rebuilt two nodes, worker medians 5.8/6.1 ms vs tape 46.5/139.1.
  At 24, native medians 5.97 vs 128.47. Repeated siblings here deliberately
  have equivalent recipes under distinct IDs; content interning could
  narrow that gap. Append 16/96 turns to the key (20/100 nodes,
  1,563/6,843 bytes): changing the bore offset dirtied 18/98 nodes in
  both; worker graph 5.9/6.6 ms vs tape 6.0/6.6. Turns are cheap.
  No asymptotic conclusion.
* Per target 467 states × 3 strategies = 1,401 samples. For each,
  both cached outcomes matched fresh execution on ordered root IDs,
  rounded volume, face count and oriented triangle multiset (cyclic
  normalization, coordinates rounded to 10⁻⁶ mm), or exact error string.
  Cross-target work and error rows agreed excluding time. Shared compiler
  and kernel can share bugs. Independent file checks below supply separate
  dimensional oracles. No equivalence proof for arbitrary B-reps.
* `empty`: 10 mm cubes with ΔX 5 → 20 → 5. `build.kernel overlap
  NotOne(0)` returned normally; previous three entries survived and both
  caches recovered on three hits, zero modeling calls. This is a real
  empty Boolean rejected by the single-solid contract, not an internal
  OCCT crash. The diameter 60 draft failed before modeling. Native tests
  also exercise atomic rejection, late completions and stable-ID rewiring.
  Native process two replayed the saved baseline through all 99 one-cycle
  rows and compared all emitted STLs bytewise; another process reopened
  the saved edited document and reproduced the undo STL. Worker startup
  and the full sequence ran separately, without IndexedDB.
* [Final native tests](evidence/native-tests.txt) passed 8/8 in a fresh
  memory-backed scratch copy with identical Rust source and verified SDK.
  Two supplemental controls extend the six tests in the timed suite.
  Changing the shared width 32→34 rebuilt `blank,left,right` and both
  meshes while retaining the two drills. In the key, rotating then
  shifting +5 X gave the measured STEP bore axis at (0,11). Swapping the
  two display rows preserved it. Rewiring to shift before rotating gave
  (−5,16). Both cached outputs matched full replay.

## File checks

[Reader](../../experiments/m6/inspect_outputs.py) uses existing
[verify1](../../scripts/verify1.py) STEP millimetre reader,
`BRepCheck_Analyzer`, optimal bounds, mass properties and cylinder
extraction plus binary STL length, normals, connected oriented vertex
links and positive volume. OCP is separately packaged but shares OCCT
ancestry. Fit circles on both Z rims, check full vs quarter coverage,
axis direction up to sign, depth, expected count and analytic volume
under [registered tolerances](plan.md). Exact and mesh checks are
complementary. Suppressed plates have only the four corner surfaces.
All **16 pairs per target** passed: both plate constructions at start,
width, diameter, suppressed, undo; rotated key at two offsets; two lugs
before and after. Ø4.5 centers ±42→±52, Y ±22. Key (11,5) becomes
(−5,11), then (−5,10); lug center (3,1) and diameters 4→5 vs 6.

W100 STEP 29,613.241156 mm³; W120 35,613.241156; Ø6 35,365.840735;
suppressed 35,931.327412. Reported exact volumes agree with formulas
at six decimal places. Worst relative mesh-volume error 0.00276%;
largest measured rim center component/diameter error 0.0000056 mm.
Eight negative comparisons per target rejected: both formats against
wrong inset, stale diameter, reflected key expectation and old offset
for a moved equal-volume key. The reflection test flips the expected
coordinate, not the triangle winding. No assembly/Prepare integration,
3MF, GUI, printer or general validity claim.
