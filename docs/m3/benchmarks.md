# M3 measurements

## Reproduction

Use the [local tool prerequisites](../m2.5/testing.md). Save each
checkpoint's complete `dist` in a separate directory before rebuilding.
With `CHROME` set inside `devenv shell`:

```sh
sh scripts/workload3.sh out/m3-base-dist out/m3-upgrade-dist dist
node scripts/payload3.mjs dist
python3 scripts/summary3.py  # archived runs, no browser required
```

The script runs the unchanged `bench2.mjs m2.5` driver in isolated
directories. **`version` in the raw JSON identifies this driver mode**;
use the file name for the application version. `node scripts/bench2.mjs
summary BASE.json NEXT.json` checks configurations, paths, instance part
IDs, triangle counts, part volumes, STEP byte counts, platform, adapter,
startup count and sample sizes. The identical report headings also refer
to the driver mode.

## Matched workload

Chromium 157, Linux AMD Ryzen 5 5500, ANGLE Vulkan RTX 3060 WebGL2,
742 × 605, DPR 1. Each run uses 20 fresh browser sessions, disables
caching for cold, primes then reloads for warm, and uses the last warm
session for 283 edits, 40 STEP downloads and 20 selections. Times in ms,
median / nearest-rank p95, from navigation or browser input to CPU
submission. The UI can still be waiting for presentation. Development
builds and other checks overlapped some runs, particularly the baseline.
These are separate runs, so timing differences cannot isolate a library
or algorithm's cost.

| Path | n | [M2.5](evidence/perf/base.json) | [A](evidence/perf/upgrade.json) | [M3](evidence/perf/final.json) |
|---|---:|---:|---:|---:|
| Cold | 20 | 1110.20 / 1467.80 | 818.45 / 1177.90 | 832.10 / 1006.50 |
| Warm | 20 | 863.00 / 1324.10 | 644.90 / 678.10 | 658.25 / 826.40 |
| One bay | 40 | 907.05 / 1715.30 | 769.75 / 1018.80 | 828.15 / 1358.00 |
| Shared clearance | 40 | 1742.25 / 2975.80 | 1612.35 / 2130.70 | 1687.80 / 2633.60 |
| Return to A | 40 | 96.35 / 188.50 | 81.40 / 99.90 | 92.00 / 146.80 |

M3 missed the old one-bay p95 target of 1000 ms. Fourteen of 40 edits
took at least 1 s. The median solid share was 84.25%, with solid time
698.95 / 1140.40 ms. Against A, all five medians were slower. Warm
startup p95 increased 148.3 ms, one bay 339.2 ms, shared clearance
502.9 ms and the warm return 46.9 ms. Cold p95 decreased 171.4 ms.
The clean run overlapped other verification, including software rendering.
An earlier [candidate](evidence/perf/candidate.json) with byte-identical
Studio and an 80-byte larger compressed worker measured 831.05 / 935.70
ms for one bay. This variability warrants another isolated comparison
before attributing any change to the editor. Compare the
[archived run](../m2.5/benchmarks.md) separately. Per-asset payloads
include snippets and worker metadata JS, excluding developer type
declarations. See [A](upgrades.md) for the initial size difference.

| Delivered bytes / gzip-9 | Frozen M2.5 | A | [M3](evidence/tests/payload3.json) |
|---|---:|---:|---:|
| Forms | 6,053,592 / 1,985,454 | 6,060,853 / 1,988,793 | 6,113,878 / 2,012,451 |
| Studio UI WASM | 8,241,711 / 2,799,712 | 8,258,821 / 2,805,741 | 8,533,715 / 2,892,952 |
| Studio, bootstrap and worker | 30,820,281 / 9,275,989 | 30,826,849 / 9,281,009 | 31,221,064 / 9,407,700 |

M3 adds 126,691 compressed bytes over A and 131,711 over M2.5.
All runs dispatched 283 build requests after the initial warm load.
All recorded 343 solid builds and mesh misses, 122 solid and mesh hits
and 106 solid evictions. The rack cache peaked at 16 definitions,
16 meshes and 16,014,272 mesh bytes. A one-bay change rebuilds one half;
shared clearance rebuilds both. Returning to A hits both caches.

| Peak bytes during edits and exports | M2.5 | A | M3 |
|---|---:|---:|---:|
| UI WASM capacity | 21,102,592 | 20,971,520 | 21,364,736 |
| Worker WASM capacity | 90,898,432 | 90,898,432 | 90,374,144 |
| Sampled JS heap | 13,606,119 | 19,249,996 | 14,503,684 |

Heap samples here are sensitive to collection timing. The M3 peak
occurred during the rack workload. The last mixed edit sampled 7.50 MiB.

## Direct manipulation

The [gesture driver](../../scripts/gestures3.mjs) starts with
`examples/attached.json`. The three cameras have separate surfaces and
caches. Warm-up checks an end-on orientation, Escape, pointer cancellation,
lost capture, resize to DPR 1.5, undo and redo, JSON and manifest export,
and rotation around a tilted local axis. Assertions check worker messages,
export availability and frame counters, including cancellations.

The measured series has 30 four-gesture cycles. Rotate 75°, translate
10 mm on a different axis, reverse the translation, then reverse the
rotation. Cycle through X/Y/Z and alternate world/local translations.
Every gesture has five snapped moves in this replay. Compare each accepted
parent basis, both spacer poses and the reference with independently
calculated positions. Compare all three temporary bounds before release,
and compare accepted bounds with the manifest afterwards.

Each timing pair is median / nearest-rank p95 in ms. Frame intervals are
between successive **CPU submissions during motion** within the same
gesture and viewport. The input column measures consecutive pointermove
arrivals. For latency, match each submission to the most recent pointer
event, retaining only moves with submissions in all three views. Report
the latest of the three minus input time. Release uses the latest accepted
submission minus pointerup. This includes scheduling, worker, transport and
render work. The probe does not wait for scanout or GPU completion.

### Clean release · RTX 3060 WebGL2

The [quiet repeat](evidence/perf/gl.json) met the **p95 below 33 ms**
goal on all three devices. No other build, benchmark or browser replay
was scheduled during this run. Chromium 157 ran headlessly with NVIDIA
ANGLE Vulkan, 742 × 362 main view, DPR 1. In each row there are 240
intervals per device, 300 latency matches and 60 committed releases.

| Action | Moves | Input interval | Main | Top | Front | Move to all | Release to all |
|---|---:|---:|---:|---:|---:|---:|---:|
| Translate | 300 | 16.70 / 16.80 | 16.50 / 17.40 | 16.50 / 17.20 | 16.50 / 17.20 | 4.20 / 5.30 | 38.50 / 45.20 |
| Rotate | 300 | 16.70 / 16.80 | 16.50 / 17.20 | 16.50 / 17.20 | 16.50 / 17.30 | 3.60 / 4.60 | 38.65 / 54.00 |

Zero motion dispatches, zero new immutable bytes, zero measured drift.
Each of the 120 releases reused all three solids and meshes. Each device
retained 48,672 bytes of geometry and wrote 217,152 bytes of instance data
after initialization through the end of the sequence. JS heap rose from
4,259,164 to 4,482,388 bytes, UI capacity from 4,980,736 to 7,864,320
bytes. Worker capacity stayed at 9,306,112 bytes.

`PACED=1` adds two separate cancelled drags **after** the timed series.
After actual pointer capture, the page dispatches 96 synthetic unsnapped
moves per drag, one per animation frame, avoiding Playwright round trips.
The `paced` records show 95 X-translation and 96 Z-rotation submissions
per device, 16.7 ms median and ≤16.9 ms p95. These synthetic samples are
excluded from the table and from the target decision.

### RTX 3060 WebGL2 during compilation

[Raw trace](evidence/perf/gl-during-build.json), headless Chromium 157,
742 × 362 main view. The 33 ms goal was missed; even input intervals
reached 33.4 ms at p95. This run overlapped the clean release build.
This and the NVIDIA WebGPU run used the candidate worker.

| Action | Moves | Input interval | Main | Top | Front | Move to all | Release to all |
|---|---:|---:|---:|---:|---:|---:|---:|
| Translate | 300 | 16.80 / 33.40 | 18.50 / 34.30 | 18.20 / 34.20 | 18.40 / 34.20 | 5.80 / 8.10 | 54.40 / 61.20 |
| Rotate | 300 | 16.70 / 33.40 | 16.80 / 34.10 | 16.70 / 34.20 | 16.80 / 34.10 | 5.10 / 7.20 | 54.05 / 61.70 |

Across the 120 releases, each requested one build with three solid hits,
three mesh hits and zero rebuilt solids. Zero dispatches occurred while
held. Including setup, warm-up and history: 128 builds, one start and one
manifest request. Each device retained 48,672 bytes of immutable geometry
(15 initial uploads), wrote another 217,152 bytes of instance data and
uploaded no more geometry. Maximum measured return errors were zero mm
and zero basis-vector error on this snapped sequence.

Every 20 gestures, after collecting page garbage, the probe sampled JS
heap, DOM and WASM capacity. JS heap rose from 4,256,832 to 4,506,772
bytes. Worker capacity held at 9,306,112 bytes. UI capacity rose from
4,915,200 to 7,864,320 bytes and continued to grow beyond 64 history
entries. These are high-water capacities; they cannot establish live
allocation counts. A plateau has yet to be demonstrated.

### Clean release · NVIDIA Ampere WebGPU

The [quiet repeat](evidence/perf/gpu-clean.json) in headed Chromium on
Xvfb missed the target even without a competing build. P95 intervals
were close to p95 input spacing. Worker and device counts and maximum
drift matched the quiet WebGL2 replay. UI capacity rose from 4,521,984
to 7,405,568 bytes; page heap grew from 4,073,380 to 4,480,676.

| Action | Moves | Input interval | Main | Top | Front | Move to all | Release to all |
|---|---:|---:|---:|---:|---:|---:|---:|
| Translate | 300 | 48.90 / 52.80 | 48.70 / 52.80 | 48.70 / 52.70 | 48.70 / 52.70 | 3.40 / 4.60 | 52.70 / 58.20 |
| Rotate | 300 | 47.75 / 51.90 | 47.50 / 51.60 | 47.45 / 51.60 | 47.40 / 51.50 | 2.80 / 3.80 | 49.85 / 57.00 |

With the optional synthetic moves, the slowest p95 reached 49.3 ms
translating and 45.7 ms rotating. Even browser animation callbacks
were spaced that far apart. These measurements do not separate the
costs of Xvfb, the compositor, GPU work and Chromium scheduling.

### NVIDIA Ampere WebGPU during the workload

[Raw trace](evidence/perf/gpu.json), headed Chromium on Xvfb with
Vulkan, 742 × 362 main view. The harness missed the target. Incoming
pointer events already had a roughly 50 ms median interval. This run
overlapped the 283-edit workload. It cannot isolate rendering throughput
or predict physical display smoothness.

| Action | Moves | Input interval | Main | Top | Front | Move to all | Release to all |
|---|---:|---:|---:|---:|---:|---:|---:|
| Translate | 300 | 51.35 / 62.40 | 50.80 / 62.00 | 50.90 / 62.00 | 50.80 / 62.00 | 4.15 / 6.80 | 55.90 / 69.90 |
| Rotate | 300 | 50.70 / 59.80 | 50.40 / 60.00 | 50.50 / 59.80 | 50.45 / 59.90 | 3.30 / 6.30 | 54.25 / 72.80 |

Dispatch counts, warm hits, device bytes and drift matched WebGL2.
Page heap rose from 4,073,276 to 4,476,588 bytes and UI WASM capacity
from 4,521,984 to 7,405,568. Worker capacity was unchanged. An initial
test incorrectly required the override DPR to equal 1.5 exactly; the
browser reported 1.499999996. The driver now accepts a 10⁻⁶ difference
and still checks every canvas backing size exactly against the measured DPR.

### SwiftShader WebGPU

The [software replay](evidence/perf/swift.json) also passed the correctness
checks. Main intervals were 40.50 / 62.90 ms translating and 32.20 /
40.90 ms rotating. Move to all views was 4.90 / 8.30 and 4.00 / 5.90 ms
respectively. Release to all was 57.20 / 112.20 and 51.75 / 82.10 ms.
Peak UI capacity was 7,471,104 bytes. The device geometry counts, worker
capacity and return errors matched the accelerated runs.
