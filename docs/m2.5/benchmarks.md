# M2.5 release measurements

[M2 samples](evidence/perf/m2.json) · [M2.5 samples](evidence/perf/m2.5.json) ·
[Phases, cache and sizes](evidence/perf/comparison.md) ·
[Paired differences, placements and memory](evidence/perf/counters.md) ·
[Replay](testing.md#matched-runs)

The control is a [fresh archive](evidence/baseline/build.log) of `78309fc`.
All 14 Studio + CAD assets matched the [M2 final series](../m2/evidence/perf/final.json)
by SHA-256.
The new product source is `7714f45`. Both releases ran locally on the
same Ryzen 5 5500 in Linux Chromium 157.0.8103.78, Node 24.22.3. Startup,
rack and mixed runs used headless WebGL2 on an RTX 3060 through ANGLE
Vulkan, with WebGPU hidden. The startup canvas was 742 × 605 at DPR 1.
Times are **median / nearest-rank p95 in milliseconds**, ending at CPU
submission. For n=20 the p95 is the second slowest observation. The host
also runs background services. These results have no network shaping or
physical display timing.

## Matched gauge and rack workloads

| Navigation or input → submit | n per build | M2 | M2.5 |
|---|---:|---:|---:|
| Cold gauge | 20 | 899.60 / 937.10 | 808.60 / 842.20 |
| Warm gauge | 20 | 700.05 / 716.80 | 643.50 / 666.70 |
| One bay, both directions | 40 | 813.20 / 853.80 | 779.75 / 814.60 |
| Shared clearance | 40 | 1,650.20 / 1,736.90 | 1,591.90 / 1,691.80 |
| Return to A | 40 | 121.90 / 132.10 | 82.55 / 92.20 |
| Selection, last of three views | 20 | 11.35 / 12.00 | 11.25 / 11.90 |
| STEP click to anchor | 40 | 157.40 / 170.50 | 154.95 / 171.80 |

**All 283 matched requests agreed** on configuration, ordered part IDs,
triangle count and every reported part volume. All 40 STEP downloads per
release matched their paired lengths and passed delivery checks. See
[independent export verification](testing.md#results) for geometry.
Selections changed no geometry and started no builds.

Cold and warm startup improved on all 20 pairs each. One-bay edits
improved on 35/40 pairs (median paired saving 44.50 ms), shared edits
on 33/40 (51.75 ms) and returns on 40/40 (39.55 ms). The packet and
manifest phase alone saved a median 41.10, 42.40 and 40.20 ms per pair.
That is consistent with the [isolated volume experiment](cache.md).
Decode cost an extra 0.50 ms in each group at the paired median.
One-bay solid work still took a median 83.97% of the total.

The mixed run was nearly flat (0.30 ms median paired saving). Switching
to the gauge regressed at p95, 64.40 → 83.80 ms. The latter was the first
switch after rack exports, revision 125, including 35.5 ms solid and
22.4 ms mesh. Enclosure width p95 improved 412.60 → 396.80 ms.

Both releases met the M2 one-bay p95 goal of under a second. Changed
holders still spend most of the time building solids. Below are the
**actual observations at each distribution's p95**, including their own
phases. These are different clearances. Use the paired difference tables
for equal-input comparisons. Dispatch includes the numeric debounce.
Other work includes worker messaging and serialization.

| Build, path | Revision | Clearance mm | Dispatch | Solid | Mesh | Packet + manifest | Receipt → submit | Overall |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| M2 one bay | 11 | 0.113 | 2.6 | 687.9 | 98.6 | 48.7 | 11.5 | 853.8 |
| M2.5 one bay | 120 | 0.257 | 2.4 | 684.1 | 99.2 | 9.5 | 13.5 | 814.6 |
| M2 shared | 16 | 0.121 | 152.9 | 1,319.4 | 192.9 | 50.4 | 16.7 | 1,736.9 |
| M2.5 shared | 107 | 0.241 | 152.5 | 1,315.6 | 198.0 | 10.6 | 11.2 | 1,691.8 |
| M2 return | 36 | 0.145 | 2.2 | 57.4 | 0 | 48.7 | 19.2 | 132.1 |
| M2.5 return | 121 | 0.257 | 2.2 | 58.7 | 0 | 8.5 | 17.6 | 92.2 |

## Memory and uploads

| Peak observed, MiB | M2 | M2.5 |
|---|---:|---:|
| UI WASM capacity | 11.625 | 20.125 |
| Worker WASM capacity | 88.3125 | 86.6875 |
| Combined capacity, same sample | 99.9375 | 106.8125 |
| Chromium JS heap estimate including STEP samples | 25.34 | 13.77 |
| Worker mesh buffer capacity | 15.27 | 15.27 |
| Single viewport resident immutable GPU payload | unavailable | 9.03 |
| Inactive GPU payload plus CPU packet capacity | no history | 15.98 |

The combined high-water mark grew **6.875 MiB**. Both releases held
their respective WASM capacities flat throughout 100 mixed edits and
60 switches. JS estimates fluctuate with garbage collection and the
test's own retained observations. WASM capacity includes unused space;
the browser exposes neither live OCCT allocations nor total GPU driver
memory here. The [separate native estimate](cache.md#native-cache-lifetime)
was 31.02 MiB for the cache. These quantities overlap or come from
different processes and should be read separately.

Per build, the worker held at most 16 exact definitions and 16 meshes;
106 of each were evicted during the rack workload. M2.5's first viewport
ended the 283 edits with 236 group hits, 230 misses and 212 evictions.
Resident buffers fell from 9.01 MiB at the end of the rack phase to
1.53 MiB at the end of the mixed sequence. The additional history stayed
within both limits at every sampled revision.

Over all 283 requests the main viewport wrote **81,168,152 bytes** of
geometry and instances, down from 162,474,340. Cumulative counter deltas
match the sum of per-frame uploads. Worker scene consumption was essentially
unchanged: 165,539,350 → 165,564,460 bytes, excluding manifests.

Per viewport, median combined geometry and instance writes on a one-bay
change fell from 1,178,120 to 580,048 bytes. A return fell to 144 bytes.
Both holders change on a shared edit: 1,178,120 → 1,178,192 bytes due
to the larger pose records. A return still transfers a 1,203,474-byte
scene. Its median encode / transfer / decode times were 0.90 / 0.20 /
5.50 ms. Even eliminating the entire transfer would leave most work in
the CAD job.

## Three-view placements

| Apply → last CPU submission, 20 per cell | M2 | M2.5 retained | M2.5 forced uncached |
|---|---:|---:|---:|
| RTX 3060 WebGL2 | 45.60 / 47.40 | 45.20 / 47.50 | 45.50 / 46.60 |
| NVIDIA Ampere WebGPU, Xvfb | 82.25 / 90.70 | 77.30 / 90.50 | 83.40 / 93.00 |
| SwiftShader WebGPU | 71.10 / 98.70 | 74.70 / 97.20 | 67.80 / 89.70 |

**Zero immutable uploads and zero solid builds** on every retained
placement on each adapter. Each viewport uploaded 288 instance bytes,
down from 48,816 combined geometry and instance bytes. For the slowest
upload of each triplet, the paired median CPU saving over M2 was 0.10 ms
on WebGL2 and 0.20 ms on both WebGPU adapters. This is small relative to
message and draw scheduling. The median paired latency saving was 0.00 ms
on WebGL2 and 2.50 ms on NVIDIA WebGPU. On SwiftShader, the retained build
was slower by a paired median 5.05 ms against M2 and 7.80 ms against forced
uncached. Its median message delay was 36.20 ms and its p95 was 60.30 ms.
We cannot attribute the differences to GPU work alone. Keep retention for
the verified reduction in traffic and allocations. The data does not show
a consistent placement latency gain.

## What the browser fetched

| Cold route, n=20 per build | M2 gzip bytes | M2.5 gzip bytes | M2 ready | M2.5 ready |
|---|---:|---:|---:|---:|
| Studio, washer including CAD | 11,611,847 | 9,275,356 | 752.45 / 909.30 | 676.40 / 768.30 |
| Forms, washer controls | 3,201,332 | 1,984,821 | 216.30 / 234.40 | 158.55 / 190.90 |

Studio submitted sooner on 19 of 20 paired cold loads (median paired
saving 84.45 ms). Its UI streaming instantiation fell from 107.95 / 125.50
to 55.50 / 63.80 ms. The bore input appeared at 249.50 / 293.40 and
184.40 / 245.80 ms respectively. The worker, including its bootstrap,
accounted for 7,056,571 → 6,400,528 gzip bytes of Studio. Forms mounted
sooner in all 20 pairs, with no worker. Both routes skipped three unused
JS snippets totaling 633 compressed bytes each. See the [request log
and per-file hashes](evidence/perf/routes.json), [complete release
inventory](bundle.md) and [dependency experiments](attribution.md).

[`routes25.mjs`](../../scripts/routes25.mjs) serves gzip-9 responses with
`no-store`, alternating AB and BA in fresh contexts of one browser, counting
response bodies including worker requests. It times the actual UI
`instantiateStreaming` call including remaining fetch and decompression.
Studio uses the frame timestamp for the accepted, exportable revision;
Forms uses the first bore input and also checks valid output. HTTP headers
are excluded.

## Comparison protocol

* The [M2 runner](../../scripts/bench2.mjs) preserves the historical
  gauge workload and raw, uncompressed loopback server. Each startup pair
  uses a fresh browser for each build. It disables the HTTP cache for
  cold navigation, primes with cache enabled, then measures warm navigation.
  A warm reload still starts a fresh worker. The final warm pages stay
  open. Gauge and gzip washer timings have different inputs and cache
  protocols and should be compared only within each series.
* Alternate the build going first after every pair of startup, rack or
  mixed cycles. There is one action in flight. Each page keeps its own
  worker and cache. The runner captures the first submitted frame for each
  accepted revision, checks build counts and records exact configuration,
  part IDs, triangle counts and volumes. A form edit starts at `input`,
  including any debounce. Phase differences use each observation's own
  timestamps; adding independent percentiles would give a misleading total.
* The 283 requests include one warm-up, one rack switch, one turnaround,
  40 three-edit cycles and 160 mixed requests. Each rack cycle changes
  shared clearance to a fresh value, swaps the left device and restores it
  before exporting STEP. The right device stays NUC8. Twenty cycles start
  with each left device. Clearance advances 0.105 → 0.261 mm. The mixed
  series alternates gauge, washer and enclosure for 100 edits and 60 model
  switches. It ends with 20 synchronized selections across three views.
* `total` spans validation, solid work, mesh and packet/manifest production.
  `encoding` times the worker's `job.scene()` call. `transfer` spans
  postMessage to receipt across time origins, including main-thread
  scheduling. The scene buffer is transferred by ownership. `decode`
  includes manifest parsing, copying into WASM, scene validation and
  picking index construction. CPU upload and draw timestamps cover
  submission work; neither measures GPU execution. STEP click to anchor
  is measured in page time, while local file availability uses Node time.
* The separate [placement test](../../scripts/retention25.mjs) holds three
  sessions for M2, M2.5 and forced uncached M2.5. Each changes the plate
  translation and rotation every time, then checks [rendering and
  recovery](rendering.md#browser-proof). Time starts at Apply and ends
  at the latest observed submission across views. Each series rotates the
  start mode and alternates direction. The first 18 edits cover all six
  permutations three times. The final reverse/forward pair gives M2 and
  uncached 7/6/7 first/middle/last positions and retention 6/8/6. The raw
  `order` arrays record positions from zero. Compare within one backend:
  headless and Xvfb scheduling differ.

### Why repeat the placement series?

An [initial run](evidence/perf/reversed/) alternated forward and reverse
order. Retention always ran second. On SwiftShader the uncached median
was 73.15 ms when first and 113.10 ms when last. Odd and even poses also
differ, and the clean check was still finishing during the first WebGPU
series. These results prompted a separate, rotating-order run on the same
assets. The original measurements below remain separate from that run.

| First series, 20 per cell | M2 | M2.5 retained | M2.5 uncached |
|---|---:|---:|---:|
| RTX 3060 WebGL2 | 45.10 / 46.70 | 45.45 / 48.10 | 45.50 / 47.20 |
| NVIDIA WebGPU | 88.10 / 100.70 | 88.55 / 101.80 | 92.35 / 96.50 |
| SwiftShader WebGPU | 83.90 / 107.20 | 103.90 / 159.40 | 95.95 / 147.90 |

## Recompute offline

Inside `devenv shell`, from the checkout root with Node dependencies:

```sh
d=docs/m2.5/evidence/perf
node scripts/bench2.mjs summary "$d/m2.json" "$d/m2.5.json" | diff -u "$d/comparison.md" -
python3 scripts/summary25.py "$d" | diff -u "$d/counters.md" -
```
