# M0.5-07 · CAD workloads

**Keep batched subtraction and separate preview quality from export quality.**
The two gauges, coupon, synthetic rack, STEP edit and grid experiments are
feasible in this worker. A dense pattern can take seconds per edit even with
batched booleans. Keep coalescing and explicit retry available. For larger
patterns, try draft preview and regenerate at normal precision for STL.
STEP is written from the B-rep at all settings.

## Configurable enclosure and mounting bracket · separate run

[Raw samples](evidence/workloads-parts.json) ·
[Median timings](evidence/workloads-parts-table.md) ·
[Independent checks](evidence/workloads-parts-checks.json)

The public Rust functions `model::workloads::enclosure(Enclosure)` and
`model::workloads::mounting_bracket(Bracket)` accept dimensions in mm and
return `anyhow::Result<cadrum::Solid>`. Their types have public `width`,
`depth` and `height` fields plus the fields below. The standalone WASM runner
calls the same functions with named test cases. The original, fixed `rack`
case and its measurements remain separate.

|Case|Width × depth × height (mm)|Other fields (mm)|Volume (mm³)|Normal total median, native / WASM (ms)|
|---|---|---|---:|---:|
|`enclosure-small`|60 × 40 × 22|`wall` 2, `outer_radius` 5|12,162.389|18.8 / 32.9|
|`enclosure-large`|124 × 78 × 45|`wall` 3.5, `outer_radius` 9|88,448.228|18.2 / 29.2|
|`bracket-m4`|48 × 28 × 24|`thickness` 3, `pitch` 32, `diameter` 4.5, `travel` 8|6,649.148|31.8 / 44.6|
|`bracket-m6`|96 × 54 × 42|`thickness` 6, `pitch` 64, `diameter` 6.6, `travel` 20|49,434.913|31.4 / 42.8|

**Enclosure.** Apply `fillet_edges` to the four vertical edges of the blank,
find the top face on the resulting solid by its centre height, then call
`rounded.shell(-wall, [top])`. The negative offset retains the outside size
and creates an open top, floor and four walls. The inner corner radius is
`outer_radius - wall`. The pinned [shell example](https://docs.rs/crate/cadrum/0.9.3/source/examples/09_shell.rs)
and [C++ implementation](https://docs.rs/crate/cadrum/0.9.3/source/src/ffi.cpp)
show that nonempty openings use OCCT `MakeThickSolidByJoin` with a 1e-6
tolerance and arc joins. The empty opening list uses a different, sealed
two-shell construction. Only the inward, open-top path was run. The checker
calculates floor volume plus wall centreline perimeter × thickness × remaining
height. It verifies all eight corner cylinder locations and radii on STEP
reimport and probes the four walls, floor, opening and a diagonal through
both fillet surfaces.

**Mounting bracket.** Extrude a closed L profile, then batch-cut two upright
bores and two base slots. Both rows share X pitch. Slot semicircles have the
bore diameter; `travel` is the distance between their centres along Y.
The checker adds the disjoint upright and base volumes after subtracting
the bores and slots. It checks all six cylinders and probes flange thickness,
bore radius, slot width and both travel limits. The M4 and M6 labels describe
clearance examples. Strength, physical fit and fastener standards were not tested.

**Checks.** All dimensions must be finite and in 0.25–1,000 mm. The models
also require a positive cavity and inner radius, straight side lengths,
separation between bores and clearance from the flange edges, each at least
0.25 mm. Eleven invalid combinations were exercised by Rust unit tests.
The additional sweep started each target with an excessive wall, excessive
travel and out-of-bounds pitch. All three returned the expected errors,
then the same process produced a small enclosure. Each target subsequently
ran three passes of all four cases at draft, normal and fine settings.
The `batch` label means the default recipe for enclosures; these use shelling
and fillets without boolean cuts.

All **74 additional STEP/STL/GLB sets** passed the independent verifier,
including the two recovery enclosures. Corresponding native and Chromium
rows agreed in volume and triangle count. STEP errors were below 0.000001 mm³;
maximum absolute STL volume errors were 0.08001% draft, 0.00540% normal
and 0.00099% fine. Peak native process RSS was 33,704 KiB and worker linear
memory capacity reached 15,466,496 bytes. The sample size and timing boundaries
are the same as in the original sweep. These results cover two parameter
sets per family, without a UI or arbitrary WASM parameter editing.

### Reproduce just the additional samples

Use the prerequisites below. Build in an isolated copy to leave the served
worker alone. The recorded run reused a copy of the verified worker caches
with `CARGO_NET_OFFLINE=true` for the worker build; a fresh build can fetch
the pinned inputs. No private fixtures are needed.

```sh
export CHROME="$(command -v chromium)"
scripts/verified.sh cargo build --locked --release -p model --example workloads
mkdir -p out/workloads-build
cp -R Cargo.toml Cargo.lock rust-toolchain.toml crates scripts out/workloads-build/
(cd out/workloads-build && ENGINE=podman sh scripts/worker.sh)
WORKLOAD_CAD_DIR=out/workloads-build/dist/cad node scripts/workloads.mjs --parts
out/workload-env/bin/python scripts/workloads.py --parts
out/workload-env/bin/python scripts/workloads.py --parts --summary
```

Outputs are scoped to `out/workloads-parts/`. `cargo test --locked --release
-p model` passed eight tests. Model formatting, Clippy with warnings denied
and the isolated worker Clippy build passed. The original 128-result files
were unchanged; regenerating their summary reproduced the committed table.

## Original sweep · measured results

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
