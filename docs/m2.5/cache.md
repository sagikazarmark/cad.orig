# Rack generation and cache retention

## Where a changed holder spends time

The final stock-and-cut Boolean was the largest single operation on the
M2 native path. It took **43.8% of a one-bay request** and **45.7% of a
shared-clearance request** at the median of each sample's own ratio.
Returning to a warm pair avoided the entire solve and all tessellation.
Two identical exact-volume queries then accounted for a median 72.3% of
the request. [M2.5 reuses the first result](#reuse-the-exact-volume-within-a-job).

| M2 native request, ms (median / p95) | n pairs | Persistent cache | Bypass | Paired saving |
|---|---:|---:|---:|---:|
| One bay | 40 | 1,058.97 / 1,631.57 | 1,934.41 / 2,771.74 | 862.69 / 1,290.11 |
| Shared clearance | 40 | 2,048.61 / 3,775.68 | 2,139.42 / 2,773.95 | −9.40 / 361.78 |
| Return to A | 40 | 123.06 / 154.43 | 2,105.97 / 3,004.00 | 1,960.67 / 2,849.72 |
| Mount placement | 20 | 2.68 / 3.48 | 22.31 / 29.66 | 19.56 / 26.10 |

The cache won all 100 one-bay, return and placement pairs. It won only
19 of 40 shared edits: both holders missed and the job still paid for
two deep copies into the cache. Subtracting pooled medians reverses the
sign of that paired result. Builds and other benchmarks shared the host;
the long tails include that contention. The p95 cached shared edit
(revision 96, 0.229 mm) spent 2,011.83 ms in the combined holder solves,
416.48 ms in joint solves and 521.47 ms tessellating. Its following
one-bay change (revision 97) was also at p95: 771.04, 247.45 and
175.73 ms respectively. All 140 paired scenes and semantic manifests
matched, as did all seven manufacturing STL pairs checked.

| Selected M2 spans per cached request, ms (median / p95) | One bay | Shared | Return |
|---|---:|---:|---:|
| Joint Boolean | 159.09 / 276.56 | 299.00 / 427.97 | — |
| Front flange Boolean | 53.41 / 90.11 | 100.22 / 152.18 | — |
| Filleted rail stock | 34.72 / 41.80 | 57.36 / 105.18 | — |
| Vent tools | 25.91 / 35.07 | 49.10 / 79.08 | — |
| Combined holder Boolean | 469.51 / 771.04 | 913.73 / 1,828.58 | — |
| Holder clean | 39.62 / 62.97 | 75.85 / 172.63 | — |
| Copy into cache | 13.58 / 19.83 | 25.53 / 42.64 | — |
| Copy out of cache | 12.22 / 16.62 | — | 25.88 / 36.39 |
| Preview tessellation | 135.38 / 220.28 | 289.78 / 514.26 | — |
| Packet and body construction | 1.37 / 1.81 | 1.65 / 1.88 | 1.67 / 1.85 |
| Scene and acceleration structures | 2.34 / 2.77 | 2.51 / 2.86 | 2.59 / 2.79 |
| Manifest volume query | 41.42 / 54.73 | 49.63 / 62.43 | 44.16 / 58.37 |
| Scene serialization | 0.34 / 0.48 | 0.36 / 0.46 | 0.34 / 0.42 |

Keep the current Boolean order, tolerance settings and deep copies.
Changing solver order could alter topology and tessellation, and shallow
copies could let meshing write into cache entries. No partial-solid cache
was introduced: it would require additional lifetime and memory accounting.
The [complete tables](evidence/profile/summary.md) include all four paths,
the direct-build control and both serializers.

## Reuse the exact volume within a job

The M2 assembly validator calls `Solid::volume()` for every part before
meshing. The manifest asks for the same property after meshing. In
[cadrum 0.9.3](https://docs.rs/crate/cadrum/0.9.3/source/src/ffi.cpp)
each call computes `BRepGProp::VolumeProperties` from the exact shape.
The [isolated experiment](../../scripts/profile25-volume.py) carries the
validated numbers to the manifest in part order. [Production generation](../../crates/cad-kit/src/lib.rs)
uses this approach. No value survives the job in the cache, and the cache
keys, OCCT ownership and tolerances stay the same.

| Warm generation, ms (median / p95) | n pairs | Compute again | Reuse | Paired saving |
|---|---:|---:|---:|---:|
| Default paired rack | 20 | 126.54 / 141.44 | 78.52 / 84.81 | 48.48 / 68.98 |
| Mount placement | 20 | 2.68 / 2.87 | 1.92 / 2.04 | 0.84 / 1.08 |

Reuse was faster in all 40 warm pairs. The [native test](../../scripts/profile25-volume.rs)
alternates order, uses separate caches and times generation only. Both
sides collect the validated volumes; only the control repeats the OCCT
call for the manifest. The test also ran all five default designs from
empty caches at each requested quality (interactive, preview, manufacturing).
The [55 paired comparisons](evidence/profile/volume.jsonl) required
identical encoded scenes and manifests excluding timing. Every reported
volume also matched an independent post-mesh query bit for bit. The
15 cold pairs are correctness checks, one per configuration, with mixed
timing results. Only the warm paths have enough samples to assess speed.
The experiment uses the M2 scene format and shared host; overlapping
builds and benchmark processes can affect absolute times.

## Native cache lifetime

After 20 new rack pairs the native LRU held **16 exact definitions and
14 meshes**. At the eighth pair the mesh budget evicted two meshes while
all exact parts still fit. The ninth pair evicted two exact parts as
well. The 20 requests evicted 24 definitions and 26 meshes in all.
An invalid negative clearance was rejected; the last valid pair hit twice
afterward. Returning to the first, evicted clearance rebuilt both holders
and repeating it hit both. A fresh cache after release rebuilt both again.

The same native process then cycled through the gauge, washer and
enclosure for **100 parameter edits and 60 model switches** before releasing
the cache. These direct builders produced 220 solids, no hits or evictions,
and left the rack entries intact. Heap estimates after each job was dropped
stayed between 32,803,120 and 32,806,400 bytes during the mixed sequence.
The warm rack immediately before and after that sequence retained exactly
32,802,544 bytes in both measurements. This checks steady state for this
workload only; retained bytes still varied across new holder geometries.

| [Native memory run](evidence/profile/memory.jsonl) | Bytes | MiB |
|---|---:|---:|
| Peak cached mesh buffer capacities | 16,645,216 | 15.87 |
| Released by clearing mesh entries | 16,649,056 | 15.88 |
| Released by dropping remaining cache (exact parts, keys, containers) | 15,877,232 | 15.14 |
| **Total estimated cache retention** | **32,526,288** | **31.02** |
| Peak sampled allocator usage with job and serialized outputs | 37,703,296 | 35.96 |
| Process peak resident set through cache release | 85,946,368 | 81.96 |

The capacity row overlaps the first release delta. The allocator still
reported 276,256 bytes immediately after releasing the cache. See the
[memory boundaries](#memory-boundaries) below. Browser restarts, abandoned
edits, linear-memory capacity, JS and GPU metrics belong to the separate
[browser checks](testing.md), [benchmarks](benchmarks.md) and
[renderer report](rendering.md).

## What ran

[Runner](../../scripts/profile25.py) · [Native workload](../../scripts/profile25.rs) ·
[Probe clock](../../scripts/profile25-probes.rs) · [Host and source hashes](evidence/profile/host.json) ·
[Paired samples](evidence/profile/pairs.jsonl) · [Memory samples](evidence/profile/memory.jsonl) ·
[All phases and paired deltas](evidence/profile/summary.md)

The runner extracts **M2 `78309fc`** from local Git history, instruments a
temporary copy and builds a native example with the locked dependencies,
verified OCCT and `serde_json/float_roundtrip` as in the worker. A separate
Cargo profile inherits `release` under `target/profile25` to isolate the
archived crate fingerprints from the live checkout. The probes and bypass
exist only in the extracted copy. The working tree's UI, CAD worker, CLI
and data formats have no dependency on this harness.

Run from the repository root with Git history, Linux glibc 2.33+ and
the [native build prerequisites](../../README.md#local-quickstart):

```sh
mkdir -p out/profile25
devenv shell -- python3 scripts/profile25.py out/profile25 >out/profile25/summary.md
devenv shell -- python3 scripts/profile25-volume.py out/profile25
devenv shell -- python3 scripts/profile25.py --summary docs/m2.5/evidence/profile >out/profile25/replay.md
devenv shell -- python3 scripts/profile25-volume.py docs/m2.5/evidence/profile --summary
cmp docs/m2.5/evidence/profile/summary.md out/profile25/replay.md
```

The Rust harness sources passed `rustfmt --edition 2024 --check` and both
staged examples and libraries passed Clippy with `-D warnings`. The
instrumented archive also passed the six `cad-kit` library tests and three
[`cache` integration tests](../../crates/cad-kit/tests/cache.rs), including
failure after meshing without publishing pending entries.

`--count 1` is a quick paired check; it still runs the full memory sequence.
Each worker-like request uses the preview quality resolved by the original
generator. The native `Instant` clock starts before parsing the incoming
Design JSON and stops after serializing the manifest and binary scene.
It excludes destruction of the last job, JS bindings, message transfer,
UI decode, GPU activity and display. See [browser measurements](benchmarks.md)
and [renderer counters](rendering.md) for the application path. In
particular, **M2 bakes rotations into packets**. These measurements do not
estimate the cost of the new scene protocol.

### Comparison and timing boundaries

* The cached side owns a persistent `BuildCache`. On the bypass side
  `BuildCache::part` calls the builder directly, leaving the part unkeyed
  and taking the existing direct mesh path. Both serialize recipe keys.
  Calling `Job::generate` alone would create a temporary cache and still
  pay for deep copies. The bypass asserts zero entries, mesh bytes and
  copies. Both paths check expected builds, mesh calls and cache hits.
* Warm the default rack. At each of 40 side clearances (0.105 to 0.261 mm
  in 0.004 mm steps), change both holders through the clearance, change
  only the left device and restore the first pair. The first 20 cycles
  start with NUC7, the next 20 with NUC8. The right device stays NUC8.
  A separate warmed mount uses 20 placement edits: +17° and rename on
  the first edit, X advancing 0.1 mm each time. Revision parity alternates
  which side runs first within each pair. The M2 input order and one
  unmeasured turnaround are preserved. No STEP download divides cycles.
* Each pair compares the **entire encoded scene byte for byte** at the
  same revision, plus the parsed manifest excluding only cache counters
  and timings. Manufacturing STL is regenerated and compared byte for
  byte outside timing on the first cycle in each direction and the first
  placement. These compare reuse against independent reconstruction in
  the same kernel. [Export checks](testing.md) cover independent readers.
* `events_ns` holds individual monotonic spans in execution order **per
  label**, `us` their sums per request plus the M2 manifest phases.
  `validation + solid + mesh + packet` must equal the manifest total
  within 10⁻⁶ ms on every job. `generate` also includes registry dispatch
  and cleanup. `request` includes `generate`, parse and both serializers.
  The tables use per-sample differences, medians and nearest-rank p95;
  skipped work contributes zero. Nested spans overlap.
* `flange` covers front stock, edge work and the opening tool.
  `joint_stock`, `joint_cutters`, `joint_boolean` and `joint_clean`
  measure the mating end. `flange_boolean` includes slot construction,
  panel union and cuts. `rail` covers the filleted stock on one side;
  `stock_mirror` includes its opposite, stops and brace. `feet`, `screws`
  and `vents` measure tool preparation. `cut_plan` constructs the lazy
  subtraction expression. In cadrum 0.9.3 `Boolean::build` sends the
  stock union and **all** subtractions to one `BOPAlgo_CellsBuilder`
  solve. `holder_boolean` times this combined evaluation including
  history and internal copies. Separating its individual cut times
  would change the recipe. `holder_clean` times final unification.
* `copy_in` and `copy_out` time full part clones on cache miss and hit
  respectively, including OCCT `BRepBuilderAPI_Copy(true, false)`.
  `tessellate` times `Solid::mesh`; `mesh` also includes lookup and
  retention. `packets` covers conversion, orientation and body creation,
  `scene` validation and acceleration structures. `manifest` includes
  `bounds` and `volume_report`; `volume_check` belongs to solid validation.
  `commit` includes dropping the old cache's references. These spans
  leave small amounts of unassigned work such as local destructors.

### Memory boundaries

The separate native process warms OCCT and default recipes, then starts
with an empty cache. It uses glibc `mallinfo2().uordblks + hblkhd`
(arena bytes in use plus separately mapped allocations), one arena and
disabled thread cache. This is an allocator estimate covering Rust,
C++ and accounting overhead. The ordinary timing runs keep allocator
defaults. `before`, `active`, `encoded` and `retained` sample just before
generation, with the job, with both serialized outputs too, and after
dropping the wire outputs and job. The last sample includes a small
cloned statistics object. `VmHWM` captures process peak resident memory
through cache release, including transient work missed by the snapshots.

For the cache estimate, hold the rest of the process fixed, clear the mesh
deque and then drop the cache. The first delta estimates freed meshes;
the second includes exact definitions, keys and remaining containers.
The [M2 cache counter](../m2/cache.md#bounds-and-counters) sums mesh
buffer capacities only. Native `usize` indices occupy eight bytes here
and four in wasm32, so the same 16 MiB budget can retain different mesh
counts. Browser WASM linear capacity, JS heap estimates and graphics
buffer payloads are separate measurements. Adding them to native estimates
or treating capacity as live solid memory would be misleading.
