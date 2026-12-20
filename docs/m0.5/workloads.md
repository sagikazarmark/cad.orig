# M0.5-07 · CAD workloads

**Keep batched subtraction and separate preview quality from export quality.**
The two gauges, coupon, synthetic rack, STEP edit and grid experiments are
feasible in this worker. A dense pattern can take seconds per edit even with
batched booleans. Keep coalescing and explicit retry available. For larger
patterns, try draft preview and regenerate at normal precision for STL.
STEP is written from the B-rep at all settings.

## Measured results

[Raw requests and measurements](evidence/workloads.json) ·
[Median timings](evidence/workloads-table.md) ·
[Independent checks](evidence/workloads-checks.json)

Linux 7.3.5 x86-64, Ryzen 5 5500, Node 24.22.2, Chromium 157.0.8103.78.
Each target returned three expected errors and then 64 successful builds,
including the recovery coupon. Every corresponding row agreed on reported
solid volume and triangle count. Use geometry as the acceptance criterion:
byte layout, face IDs and tessellation order may change.

* With 100 holes, median solid time fell from 2,732 to 488 ms on the host
  and from 2,434 to 279 ms in Chromium with batching. The worker still
  spent 2,264 ms meshing. At 48 holes, draft/normal/fine WASM mesh times
  were 106/665/2,860 ms for 5,196/20,364/48,588 triangles. These settings
  use 237,301/936,181/2,233,333 packet bytes.
* The batched rack's WASM median was 102 ms for the solid, 64 ms for the
  mesh, 28 ms for STEP and 192 ms overall. Reimport plus modification took
  146 ms in the solid phase. Stage medians do not sum to the total median.
  The normal gauges had 464 CAD segments and 81,365 packet bytes each.
* Peak observed native process RSS was 209,848 KiB. Worker capacity rose
  from 3,801,088 bytes at startup to 97,976,320 after the first 100-hole
  sample and 149,094,400 after two fine 48-hole runs. It stayed there
  through the rest of the sweep. This does not establish a leak.
* All 128 STEP/STL/GLB sets and both supplied STEP references passed their
  checks. The references measured 32,999.772 and 33,539.772 mm³. STEP volumes
  differed from the analytic values by less than 0.000001 mm³. Maximum
  absolute STL volume error was 0.0320% at normal settings and 0.0021% at
  fine settings. Draft reached **0.1953%** on the 48-hole plate, above the 0.1% normal
  export target. This is why draft is only a preview candidate.
* The native run overlapped high CPU contention. E.g. the rack solid
  recipe was identical across precisions but the host medians varied from
  91 to 164 ms. The first measured WASM NUC7 request took 750 ms overall,
  well above its 131 ms median. Avoid ranking the platforms on this run.

## What was exercised

`model::workloads::run` builds solids, tessellates them, prepares a validated
preview, and exports STEP, binary STL and binary glTF. The native example and
the `Workload` WASM binding use this same Rust function. The latter runs in a
dedicated Chromium module worker in `scripts/workloads-worker.mjs`. It adds
exports to the existing CAD module; there is no new message on the UI worker,
change to `Job`, or kernel dependency in the UI. The benchmark includes STEP
import code in the CAD binary. Only feed the harness trusted local geometry.

|Family|Cases and independent expectations, in mm|
|---|---|
|Gauge|NUC7 and NUC8 at 0.30 per side. Both retain the M0 `Inputs` model and four 13.7 diameter bores. Check the middle opening and rail spacing.|
|Edge treatment|30 × 20 × 6 coupon, diameter 6 bore, 1 chamfer and radius 2 fillet. Check chamfer section and cylindrical surfaces.|
|Rack section|Original 200 × 124 × 44 L-section with rectangular front opening, two extruded triangular webs, four front holes, four floor holes and eight rectangular vents. Check slot sections, front sill and web slope.|
|Perforated plate|120 × 120 × 3, 12, 48 or 100 diameter 8 holes at pitch 12. Verify every centre and radius.|
|Divided bin|3 × 2 cells, pitch 42, height 35, 40-square cavities, 2 floor, 2 internal webs. Probe floor and divider.|
|Grid plate|6 windows, 24 blind magnet pockets; verify diameter 6 and 3 depth. Both grid experiments use arbitrary dimensions; no compatibility or fit claim.|
|Assembly|12 translated copies of the coupon, 4 × 3. Count occurrences on STEP reimport and check bore and fillet locations. STL/GLB/packet flatten the meshes. No assembly identity or material preservation test.|
|STEP modification|Reimport this target's normal, batched rack STEP, drill a new diameter 6 hole at (100,114) and re-export. Check the new void, cylinder and volume loss of 36π mm³.|

I found only the private v2 gauge handoff, its README and `mount.py` in this
checkout. All six SHA-256 checks passed. There was no newer rack model or
blank available. The rack case has its own dimensions and construction, and
does not validate the full rack, ear/joint fit, or printing. No fixture files
were copied or rebuilt. See [M0 attribution and restrictions](../m0/notices.md).

## Reproduce

From the root with the documented Rust, container and Node prerequisites,
Chromium, Python 3.13 and the OCP shared library prerequisites from M0:

```sh
npm ci
export CHROME="$(command -v chromium)"
sh scripts/verified.sh cargo build --locked --release -p model --example workloads
ENGINE=podman sh scripts/worker.sh
node scripts/workloads.mjs
python3.13 -m venv out/workload-env
out/workload-env/bin/pip install cadquery-ocp-novtk==8.0.1.1.0
out/workload-env/bin/python scripts/workloads.py
# Optional reference STEP checks if the private handoff is installed:
out/workload-env/bin/python scripts/workloads.py --fixtures
# Regenerate the table using just the committed samples and the same environment:
out/workload-env/bin/python scripts/workloads.py --summary
```

The script intercepts local URLs in Playwright. No HTTP server, browser GPU,
or remote CAD service is required. `out/workloads/{native,wasm}/N.ext` uses
the zero-based row in `out/workloads/runs.json`. The verifier emits
`out/workloads/checks.json`; delete `out/workloads` to clean up. The recorded
native example passed the generated rack STEP via a local file between
requests; the checked-in runner retains those bytes in memory like the WASM
runner. Both operations are outside the timed interval. Local checks:
`cargo fmt -p model -p cad-worker --check`, `cargo test --release -p model`
(five passed), `cargo clippy --release -p model --all-targets -- -D warnings`
and `ENGINE=podman ACTION=clippy sh scripts/worker.sh`.

## Method

* Host rustc 1.100.1, pinned container rustc 1.97.0, wasm-bindgen 0.2.130,
  cadrum 0.9.3 / OCCT 8.0.2 rev0, Playwright 1.66.1. Release mode. One native
  process followed by one Chromium worker. Request sequence: reject a NaN
  gap, force a real two-solid boolean result where one is required, reject
  an unknown tessellation, then build the coupon in that same process. Omit
  those four rows from timing summaries. Three measured passes: forward,
  reverse, forward. Machine shared with concurrent builds and browser tests;
  power mode unknown. Use these samples for scale, not tail latency.
* `solid` includes validation, construction, clean and any import; `mesh`
  includes tessellation and edge discretization. `packet` includes f32
  conversion and bincode serialization. `total` spans these stages plus all
  three exports in memory. Report collection, file I/O, JS copies, transfers,
  rendering and initialization are outside that interval. Native `VmHWM` in
  KiB and worker linear memory capacity in bytes are cumulative observations
  of different resources; live heap and GPU memory were not measured.
* `batch` folds all cuts into a single lazy
  [cadrum Boolean](https://docs.rs/crate/cadrum/0.9.3/source/src/common/boolean.rs)
  evaluated with one `build()`. `sequential` builds after each cut. Both
  clean once at the end. Only rack and perforated stock compare strategies;
  elsewhere the batch label denotes the default recipe. Draft, normal and
  fine use absolute chord/angular settings in mm/radians: 0.2/0.5,
  0.025/0.12 and 0.005/0.05. Rebuild solids for each sample to avoid mesh
  reuse across tolerances.
* [Mesh::edges](https://docs.rs/cadrum/0.9.3/cadrum/common/mesh/struct.Mesh.html)
  and the pinned `src/occt/solid.rs` mesher confirm NaN-separated polylines.
  The shared packet conversion splits on separators, emits adjacent pairs
  within each line and omits collapsed f32 segments. This preserves CAD edges,
  including possible seams, separately from triangle wireframes. Gauge tests
  compare segment counts and verify the full packet round trip at six gaps.
* The independent Python checker uses separate analytic dimensions and
  volumes. OCP 8.0.1 is another OCCT build, so common kernel bugs remain
  possible. It verifies STEP validity, solid counts, bounds, cylinder axes
  and locations, section probes and volume within 0.01 mm³. Bounds and
  cylinders use 0.01 mm. STL uses 5 decimal place vertex welding, one
  opposite edge per directed edge, nonzero areas, bounds within 0.05 mm,
  positive signed volume and error below 0.1% (1% for draft). GLB checks
  the container and triangle position bounds after undoing metre/Y-up
  conversion. It does not validate all glTF semantics.
