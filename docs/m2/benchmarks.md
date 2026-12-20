# Studio release benchmarks

[Runner](../../scripts/bench2.mjs) · [M1 release identity](baseline.md) ·
[Earlier M1 workload](../m1/benchmarks.md)

## Final result (`7fdb9fd`)

**One-bay p95 was 847.50 ms** on the RTX 3060 WebGL2 run. All 40 edits
finished under one second. The first M2 run missed the target. For the
follow-up, Studio dispatched committed choices immediately and the host
had fewer competing tasks. [Measurement details](#measurement-change-after-the-first-run)
explain the selected event and differences in load. These measurements
end at CPU frame submission.

[Raw M1](evidence/perf/m1.json) · [Final M2](evidence/perf/final.json) ·
[Paired samples, phases, memory and per-file sizes](evidence/perf/final.md)

| Median / p95 in ms | n each | M1 | Final M2 |
|---|---:|---:|---:|
| Cold gauge startup | 20 | 738.70 / 1,052.30 | 892.95 / 1,430.50 |
| Warm gauge startup | 20 | 617.00 / 1,016.80 | 698.85 / 741.10 |
| Left NUC7 → NUC8 | 20 | 1,654.65 / 2,116.20 | 814.25 / 835.50 |
| Left NUC8 → NUC7 | 20 | 1,513.90 / 1,577.90 | 815.05 / 847.50 |
| One bay, pooled | 40 | 1,549.55 / 2,109.60 | 814.55 / 847.50 |
| Shared clearance | 40 | 1,543.15 / 1,936.90 | 1,611.55 / 1,708.80 |
| Return to A | 40 | 1,533.30 / 1,964.00 | 131.75 / 135.30 |
| Selection, last of three views | 20 | 15.20 / 15.60 | 11.20 / 11.90 |
| STEP, worker | 40 | 141.40 / 217.50 | 158.85 / 183.20 |
| STEP, click to download anchor | 40 | 143.55 / 220.10 | 161.00 / 185.50 |
| STEP, through local file availability | 40 | 201.07 / 389.46 | 214.45 / 268.12 |

For each one-bay change the worker reused the right holder and its mesh.
Median savings per paired input were **738.50 ms overall**, 506.95 ms
in solid construction and 92.75 ms in tessellation. Dispatch took
2.10 / 2.50 ms; solids 641.85 / 670.40 ms; mesh 94.50 / 99.00 ms; packet
56.10 / 57.70 ms. The median upload was still 1,178,120 bytes. Each
return to A built zero solids. Shared edits built both, with 28 of 40
slower than M1. All 283 matched previews agreed on ordered part IDs,
triangle counts and volumes. See the [independent readers](geometry.md)
for export checks.

Combined WASM capacity **increased 25.13 MiB** (75.19 → 100.31 MiB,
delta computed before rounding). It stayed flat through 100 mixed edits
and 60 switches. The worker retained up to 16 definitions and 16,014,272
mesh bytes. The counter excludes OCCT allocations.

Gzip-9 grew from **8,577,985 to 11,612,480 bytes (+35.4%)**. UI WASM
rose from 1,551,378 to 4,480,158 bytes. UI JS rose from 28,973 to 31,304,
external CSS from zero to 44,103, and worker WASM from 6,990,941 to
7,052,067. Worker JS remained 4,504. All sizes below for the **first**
M2 build also apply to the final one except UI WASM and its totals.

### Placement-only edits

[The assembly test](../../scripts/assembly2.mjs) measures Apply to the
latest submission in three linked views. Start from the warm mount,
rename and rotate the plate +17° on the first edit and increase X by
0.1 mm on each successive Apply. Every edit hit **all three meshes and
built zero solids**. Restarting CAD then built all three definitions.
Timing includes view updates and can include scheduling delays. Other
browser checks ran concurrently. These are functional samples, separate
from the single-view rack benchmark.

| Median / p95 in ms, 20 each | First editor | Final editor | Final worker generation |
|---|---:|---:|---:|
| RTX 3060 WebGL2 | [168.80 / 179.40](evidence/assembly/webgl.json) | [47.70 / 80.40](evidence/assembly/final-webgl.json) | 3.00 / 6.10 |
| SwiftShader WebGPU | [192.10 / 421.40](evidence/assembly/assembly.json) | [52.20 / 60.90](evidence/assembly/final-webgpu.json) | 4.25 / 9.20 |

`uploadTotals` records cumulative bytes per viewport. The worker's
mesh time was zero at the median and p95. The views still upload
geometry when the revision changes.

## First release comparison (`65b9454`)

**First run: 990.00 ms median, 1,294.10 ms p95.**
Every one of the 40 matched changes was faster in M2, with a median
saving of 542.65 ms per pair. Still, 18 took at least a second: 4 of 20
NUC7 → NUC8 changes and 14 of 20 in the reverse direction. Both directions
missed the strict p95 threshold. Returning to a cached pair took just
278.65 ms median. Shared clearance edits still rebuilt both halves and
took 152.45 ms longer per matched pair at the median.

[Raw M1](evidence/perf/m1.json) · [Raw M2](evidence/perf/m2.json) ·
[Per-file sizes, phase tables and cache counters](evidence/perf/comparison.md)

Both runs used Linux x86-64, Ryzen 5 5500, Node 24.22.3 and headless
Chromium 157.0.8103.78. The observed adapter was WebGL2 via ANGLE Vulkan
1.4.329 on an NVIDIA GeForce RTX 3060. Startup framebuffers at DPR 1 were
742 × 604 for M1 and 742 × 605 for M2. WebGPU was hidden. These are local
measurements with no WAN transfer or physical display timing. Other builds
could contend for CPU, especially early in each run. Input order is
matched, but host load and browser warm-up can differ.

M1 used the verified `bc13a415` release. M2 used the local release snapshot
with assembly and caching changes beyond `9374003`. The JSON files record
SHA-256 identifiers for the actual assets served on 2026-12-20.

Milliseconds, median / nearest-rank p95, including debounce on edits.

| Path | n each | M1 | M2 |
|---|---:|---:|---:|
| Gauge startup, cold | 20 | 738.70 / 1,052.30 | 1,016.30 / 2,000.50 |
| Gauge startup, warm | 20 | 617.00 / 1,016.80 | 763.80 / 1,292.20 |
| One bay, both directions | 40 | 1,549.55 / 2,109.60 | 990.00 / 1,294.10 |
| Left NUC7 → NUC8 | 20 | 1,654.65 / 2,116.20 | 962.45 / 1,016.40 |
| Left NUC8 → NUC7 | 20 | 1,513.90 / 1,577.90 | 1,030.50 / 1,310.90 |
| Shared side clearance | 40 | 1,543.15 / 1,936.90 | 1,696.05 / 2,005.30 |
| Return to A | 40 | 1,533.30 / 1,964.00 | 278.65 / 312.70 |
| Gauge clearance | 40 | 196.10 / 196.80 | 226.80 / 255.40 |
| Washer thickness | 20 | 162.40 / 162.90 | 173.45 / 178.60 |
| Enclosure width | 40 | 363.15 / 409.50 | 466.20 / 628.80 |
| Three-view part selection | 20 | 15.20 / 15.60 | 11.15 / 12.20 |
| Full-rack STEP, worker | 40 | 141.40 / 217.50 | 172.90 / 245.90 |
| STEP click to download anchor | 40 | 143.55 / 220.10 | 175.00 / 248.00 |
| STEP through local file availability | 40 | 201.07 / 389.46 | 240.73 / 389.25 |

Cold startup p95 rose by 948.20 ms. The cold median time to dispatch
rose from 410.60 to 616.45 ms. Worker time also varied: cold gauge solid
p95 rose from 243.30 to 722.00 ms. These measurements cannot isolate the
effect of UI growth from CPU contention. All three smaller edit workloads
and median STEP export time also increased.

All 283 matched preview requests agreed on configuration, ordered part IDs,
triangle count and reported part volumes. Each of the 40 paired STEP
downloads had the same byte count and passed delivery checks. Equal lengths
do not establish file or geometry equivalence. All 20 selections per run
matched in three views without new builds or geometry uploads.

## What changed in a one-bay edit

| Phase, 40 samples per release | M1 median / p95 ms | M2 median / p95 ms |
|---|---:|---:|
| Event → dispatch | 150.45 / 150.80 | 152.20 / 153.60 |
| Dispatch → receipt | 1,391.15 / 1,944.50 | 826.50 / 1,123.10 |
| Solid | 1,149.30 / 1,621.40 | 666.80 / 936.40 |
| Tessellation | 186.95 / 228.90 | 97.25 / 140.20 |
| Packet and manifest | 50.20 / 59.80 | 51.60 / 64.60 |
| Receipt → submission | 9.95 / 16.50 | 13.05 / 18.50 |
| Decode | 4.90 / 5.70 | 5.05 / 6.80 |
| CPU geometry upload | 0.50 / 0.60 | 0.50 / 0.80 |

Every M2 one-bay request reused one solid and mesh, and built the other
holder. The median time saving per matched input was 465.35 ms for solids
and 89.70 ms for tessellation. The p95 event-to-submit sample (revision
117, 0.253 mm clearance) took 155.10 ms to dispatch, 945.60 ms for solids,
112.00 ms for mesh and 59.50 ms for packet preparation. The worker alone
exceeded one second. Shortening the debounce alone could not have brought
this sample under the target.

Each return to A hit both solids and meshes with zero solid builds. Its
median solid phase still took 56.10 ms, including copying and assembling
cached parts. Median tessellation time was 0.00 ms. All shared edits
missed both solids and meshes. Median geometry upload remained 1,178,120
bytes for all three rack paths on both releases.

## Cache and memory

Across 122 M2 rack previews including the switch and turnaround, the
worker recorded 122 solid builds, 122 solid hits, 122 mesh misses and 122
mesh hits. It evicted 106 solids and 106 meshes. Retention peaked at 16
definitions and 16 meshes with 16,014,272 bytes of mesh storage. This
counter excludes OCCT solids and allocator overhead.

| After the rack, 100 edits + 60 switches | M1 MiB | M2 MiB |
|---|---:|---:|
| UI WASM capacity, constant | 8.00 | 12.06 |
| Worker WASM capacity, constant | 67.19 | 88.31 |
| JS heap estimate, min–max | 4.42–8.58 | 6.15–8.42 |

The two WASM capacities together were **25.19 MiB higher** in M2, using
unrounded measurements. They reached those levels during the rack and STEP
sequence. The following mixed workload left the rack cache populated and
recorded 220 solid builds, zero hits and zero evictions. Stable capacities
in that sequence do not measure the live cost of retained solids.

## Release size

Studio plus worker grew **3,028,771 gzip bytes (35.3%)**. UI WASM accounted
for 96.5% of the increase. The external CSS file contributed 44,103 bytes.
The [full tables](evidence/perf/comparison.md) include raw and gzip-9 sizes
per file, including the individual JS snippets.

| Resource | M1 gzip bytes | M2 gzip bytes | Change |
|---|---:|---:|---:|
| UI HTML | 2,189 | 344 | −1,845 |
| UI external CSS | 0 | 44,103 | +44,103 |
| UI JS including snippets | 28,973 | 31,304 | +2,331 |
| UI WASM | 1,551,378 | 4,474,434 | +2,923,056 |
| **UI subtotal** | **1,582,540** | **4,550,185** | **+2,967,645** |
| Worker JS including bootstrap | 4,504 | 4,504 | 0 |
| CAD worker WASM | 6,990,941 | 7,052,067 | +61,126 |
| **Worker subtotal** | **6,995,445** | **7,056,571** | **+61,126** |
| **Studio + worker** | **8,577,985** | **11,606,756** | **+3,028,771** |

Across both subtotals, JS grew from 33,477 to 35,808 gzip bytes. M1 has
no separate CSS request. The [CSS inventory](baseline.md#transfer-sizes)
reports 1,883 gzip bytes of inline Studio CSS and 1,243 of form CSS embedded
in UI WASM, compressed separately for reference. Both are already included
in the release. The standalone forms demo is outside this page's payload.

## Measurement change after the first run

The original matched runs used `change` for both releases' select events.
Studio's `NativeSelect` accepts choices during the earlier `input` event.
With immediate dispatch enabled, measuring from `change` produced a
negative event-to-dispatch time (−0.20 ms on the first model switch).
The measurement assertion stopped that run. The updated scripts start
select timing at `input` and retain the nonnegative-time assertion.
This includes the time between input and change in the updated measurement.
The earlier raw samples remain unchanged.

The follow-up uses the same workload but a quieter host. No competing
builds were started during that run. Its dropdown choices, file loads,
structural operations and placement Apply use the normal single-flight
scheduler with no typing delay. Number edits, including the shared rack
clearance, still include 150 ms. Host contention can affect the difference
between runs; the dispatch interval directly measures time spent before
worker execution.

## Workloads

* **Startup:** 20 fresh Chromium processes at 1280 × 800. Each opens
  `/studio/?model=nuc-gauge&debug` with HTTP cache disabled, enables it,
  primes once and navigates again. OS, driver and shader caches can survive.
  The last warm page runs the rest of the sequence in one worker.
* **Rack:** after a gauge warm-up, select the paired rack with right NUC8,
  ventilation and hold-downs enabled, spacers and reference envelopes off.
  For each of 40 distinct side clearances (0.105 to 0.261 mm in 0.004 mm
  increments), measure three separate accepted previews:
  1. Change shared clearance (A). Both holders have new inputs.
  2. Change only the left device (B). The right holder is unchanged; the
     combination of left device and clearance has never been built.
  3. Switch back (A). This time both holders have been built. Compare
     part volumes and triangle count with the first A.

  Start with 20 NUC7 → NUC8 → NUC7 cycles, change the starting device
  once, then run 20 NUC8 → NUC7 → NUC8 cycles. The intervening change is
  separate. The **one-bay p95 target (< 1,000 ms)** applies to step 2.
  Pooling it with step 3 would mix different amounts of work. The numeric
  field accepts finer values than the slider increment. This workload
  differs from the M1 dual-NUC8 comparison with four spacers.
  The M2 checks require per-job `manifest.cache` counters: 0, 1, 2 solid
  and mesh hits respectively, with 2, 1, 0 misses and solid builds.
* **STEP:** after each return, download the full rack. Require one export,
  no new build or geometry upload, the current revision, matching scope,
  format and byte count, and STEP opening and closing markers. These
  checks establish delivery; evaluating geometry requires a separate reader.
* **Memory:** after the rack, repeat 20 cycles of switching to the gauge
  (two clearance edits), washer (one thickness edit) and enclosure (two
  width edits). This adds 100 parameter edits and 60 model switches.
  Sample worker and UI WASM linear capacities and Chromium's JS heap
  estimate. They do not establish live allocations, peak RSS, VRAM or
  absence of leaks.
* **Selection:** mount three live enclosure views and alternate base/lid
  part-list clicks 20 times. All three must submit a new frame with identical
  hits, the same accepted revision, no geometry uploads and no new builds.

## Timing boundaries

Times are milliseconds, median / nearest-rank p95. Navigation starts at
the page performance origin. Other samples start in capture-phase JS event
listeners (`input` for text and selects, `click` for buttons; see the
measurement change above for the first two archived runs).
Preview ends at the first matching CPU frame submission observed via
`data-frame`; selection ends at the latest of three linked submissions.
This includes UI handling and the edit debounce. Display scanout is unmeasured.

Every preview must have one build request, a matching accepted revision,
positive triangle, packet and upload counts, and nonnegative timings. The
worker's validation, solid, tessellation and packet times must sum to the
job total **within that sample**. Dispatch to receipt includes messaging,
encoding and scheduling; receipt to submission includes decoding and GPU
upload calls on the CPU. These intervals overlap component times. Compute
deltas within a sample before summarizing. STEP also records the page click
to download-anchor click and, separately, Playwright request to local file
availability including automation overhead. The server sends uncompressed
files over loopback. Gzip-9 sizes are calculated independently per file.

The comparison matches entries by workload order and checks the submitted
configuration and ordered part IDs, including both startup series. For the
rack it reports the median and p95 of M1 minus M2 for matched inputs. The
difference of the two medians can differ from this median of differences.
Each direction runs in one block; any direction effect is confounded with
order and clearance. All samples, including slow outliers, are retained.

## Reproduce

Run from the repository root with the locked Node dependencies installed.
The runner copies the selected release directory into a temporary directory
under `out/bench2-*`, serves only the copy, and removes it on exit. M1 must
match the [release inventory](../m1/evidence/payload.json) for all Studio
and CAD assets including SHA-256. M2 needs a clean release `dist/studio`
and `dist/cad` built from the same source revision. The two measurements
run separately; use the same host, browser and flags for both. Keep other
loads as low as practical.

```bash
export CHROME=/nix/store/b3xq32a3v70bq0w9r7z88d7rrpba7cq7-chromium-157.0.8103.78/bin/chromium
export VK_DRIVER_FILES=/run/opengl-driver/share/vulkan/icd.d/nvidia_icd.json
export VK_ICD_FILENAMES="$VK_DRIVER_FILES"
export NO_GPU=1
devenv shell -- node scripts/bench2.mjs m1 out/m2-before-dist
devenv shell -- node scripts/bench2.mjs m2 dist
devenv shell -- node scripts/bench2.mjs summary \
  out/bench2-m1/results.json out/bench2-m2/results.json >out/bench2-comparison.md
```

`NO_GPU=1` hides `navigator.gpu` for the WebGL2 fallback. Check the actual
renderer in the output. Release inputs default to the two directories shown.
Each run writes `results.json` and `summary.md` under `out/bench2-m1` or
`out/bench2-m2`. `SMOKE=1` exercises both directions with one clearance
each and writes to a separate `-smoke` directory. A failed assertion sets
a nonzero exit status. The summary command also works on one results file.
Paired summaries check the host, adapter, browser, flags and ordered design
inputs before comparing timings. They report the observed framebuffer sizes
separately because the UI layout can change between releases.

To re-create the comparison from the archived samples without opening a
browser:

```bash
devenv shell -- node scripts/bench2.mjs summary \
  docs/m2/evidence/perf/m1.json docs/m2/evidence/perf/m2.json \
  >out/bench2-comparison.md
cmp docs/m2/evidence/perf/comparison.md out/bench2-comparison.md
devenv shell -- node scripts/bench2.mjs summary \
  docs/m2/evidence/perf/m1.json docs/m2/evidence/perf/final.json \
  >out/bench2-final.md
cmp docs/m2/evidence/perf/final.md out/bench2-final.md
```
