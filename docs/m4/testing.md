# M4 replay

Use the [plan](plan.md), [M3.5 setup](../m3.5/testing.md) and
[reader environment](../m3/geometry.md). `devenv shell` provides the
pinned Rust compiler, Node and Python. Supply `ENGINE=podman` (or Docker),
`CHROME`, `FIREFOX`, `GECKODRIVER`, `WEBKIT`, `PYTHON` with OCP and lib3mf
and their native libraries. Put PrusaSlicer, xvfb-run and X tools on PATH.
Python assertions must be enabled. Do not mix distributions. The following
operates on tracked public examples and synthetic controls, without private
handoffs. Keep the results local.

```sh
# Offline: standard library only
sh scripts/check35.sh summary
sh scripts/check4.sh summary

# Clean release in a disposable tracked archive; do not write into old out/ trees.
export ENGINE=podman CARGO_BUILD_JOBS=4 OCCT_CACHE="$PWD/target/occt-cache"
export SLICER_INFO_ONLY=1
mkdir -p out
work=$(mktemp -d "$PWD/out/m4-release.XXXXXXXX")
git archive HEAD | tar -xf - -C "$work"
mkdir "$work/target"
if test -d target/worker; then cp -r target/worker "$work/target/"; fi
export CARGO_TARGET_DIR="$work/target"
cd "$work"
unset SMOKE NO_GPU SOFTWARE CARGO_NET_OFFLINE VK_DRIVER_FILES VK_ICD_FILENAMES
sh scripts/check35.sh release
# Now use a working accelerated WebGL2 environment, if available.
sh scripts/check4.sh smoke
sh scripts/check4.sh full
```

`SLICER_INFO_ONLY=1` is essential for the legacy release: it retains
manifold/facet checks while skipping the old temporary toolpath generation
and extrusion assertions. The default legacy behavior outside M4 is
unchanged. The new reader only calls `prusa-slicer --info`. Do not send
the outputs to a printer. Give `RESULTS` a fresh directory per M4 run
or use the default `mktemp` path. `DIST` selects a prepared release;
`PROFILE_DIST` optionally selects an allocator build from the same
sources and matching worker. Run full in isolation for latency data.
On this host `out/env35` provided installed tool paths and NVIDIA ICD
overrides, with `READER_PY` pointing to the existing Python venv and
`PYTHON` set to the local `out/reader35` library wrapper. Those local
helpers are unnecessary on a configured PATH.

Versions used for the independent checks: Python 3.13.18, OCP 8.0.1.1,
lib3mf 2.5.0 and PrusaSlicer 2.9.7. OCP is a separate OCCT build from
the generator and uses related kernel algorithms. Analytical dimensions,
the hand-specified transform cases and the mesh checks provide additional
controls. Only feed `verify4.py` trusted local archives; this is a test
reader, not a sandbox for third-party files.

## What to inspect

- [Smoke and full](../../scripts/check4.sh) exercise headless and kernel
  tests, generate defaults and the fork, compare both with checked-in
  examples, revalidate and run interference. [Worker test](../../scripts/worker4.mjs)
  directly submits invalid requests, checks failure recovery, a warm move,
  prohibited field prototype and reference promotion. [Browser tour](../../scripts/subrack4.mjs)
  uses the real Studio/worker including export and import. It checks focus
  on `5.`, overlap and Escape, action counts, drafts, undo, redo, movement,
  swap, changed profile, device and width, label, add/remove, hidden
  references, coupon, save/reopen, edit fork, recover original, repeated
  switching, 360 px keyboard commit and 32/33 occurrence boundary. All
  M4 probes select WebGL2 by hiding `navigator.gpu` for that page only.
  The isolated draft must extend the visible width from 54 to 59 mm,
  with no worker traffic or geometry upload, then return to 54 on Escape.
- [Independent reader](../../scripts/verify4.py) opens each trusted worker
  ZIP, runs the CLI on its compact configuration in a fresh directory
  and checks the pair against hand-entered coordinates. OCP verifies
  millimetre STEP units, solid validity, counts, pairwise nonintersection,
  transformed centroids, bounds and analytical volumes (0.001 mm³). It
  reads cylinders and plane bounds for all 84 bores, short gauge, pocket,
  flange, key and channel. It checks a 15 mm deck at each end and across
  the seam, C27/N57/D32 and D34 in separate native cases. Axial slide
  checks sample Y=−150…0 in 5 mm steps on the 25 mm carrier and 0…15
  in 1 mm steps on the coupon. A deliberate 0.4 mm side shift must
  intersect. This cannot verify angular guide insertion or motion with
  hardware installed.
- The reader uses strict lib3mf for units, build transforms and oriented
  manifold bodies, checks every STL triangle, mesh volumes within 0.2%,
  print poses, 5 mm gaps and 256 mm A1 bounds. The legacy GLB reader
  checks indexed world coordinates, normals and winding. The `coupon`
  browser case uses C29-N61-D38 with a synthetic private provenance
  sentinel. Its private ZIP must retain that token. Both `prototype.zip`
  files must match the exact five-member list, contain zero STL headers
  and attribute bytes, no ZIP comments/extras and only expected 3MF
  elements and attributes. Checks include names and decompressed XML.
  Only four hard-coded part IDs can enter this recipe's manufacturing
  package. The nominal example is generated twice with different private
  labels and fit records. The private config, manifest and both BOMs must
  reflect the change in fit record; the two prototype ZIPs must be identical.
  No source ZIP is filtered or repackaged. This audit grants
  no distribution rights. [M3.5 sentinel](../m3.5/references.md) runs
  separately as part of full.
- `full` adds M3.5 smoke, live allocation and cancellation controls and
  quiet measurements. See [measurements](measurements.md) for the sampling
  method. Use `sh scripts/check4.sh summary "$RESULTS"` on a completed
  full run. Results from other drivers are not overwritten.

## Individual checks

```sh
export DIST=dist RESULTS=$(mktemp -d "$PWD/out/m4.XXXXXXXX")
node scripts/worker4.mjs "$DIST"
node scripts/subrack4.mjs tour "$DIST"
"$PYTHON" scripts/verify4.py "$RESULTS"
sh scripts/profile35.sh "$RESULTS/profile" "$DIST"
node scripts/subrack4.mjs soak "$RESULTS/profile"
node scripts/cancel4.mjs "$DIST"
node scripts/subrack4.mjs bench "$DIST"
```

The [geometry results](evidence/geometry.json), [worker checks](evidence/worker.json),
[tour](evidence/tour.json), [interference pairs](evidence/interference.json),
[BOM](evidence/bom.txt), [machine-readable BOM](evidence/bom.json),
[parametric save](evidence/fit.json) and [independent moved fork](evidence/fork.json)
are synthetic. [Default](evidence/default.png) · [swapped](evidence/swapped.png)
· [isolated draft](evidence/draft.png) · [invalid](evidence/invalid.png)
· [short coupon](evidence/coupon.png) · [fork](evidence/fork.png)
· [narrow](evidence/narrow.png).
Recreate a package from [the demo](demo.md); binary geometry is excluded
from the archive.
