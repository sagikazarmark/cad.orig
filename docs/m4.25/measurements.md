# Matched release results · 2026-12-21

The staging copy passed functional checks and the **33 ms per-view p95**
criterion on headless RTX WebGL2. Two application timings exceeded the
10% review threshold in both orders. Keep the migration decision separate
from the standalone result.

## Method

Use [the replay commands](testing.md). Base = unmodified `f7115d5`,
candidate = same sources with disposable aliases to the three staged
libraries. Studio used size optimization, fat LTO and opt-level 3 for
the scene crate, bvh and glam. Same pinned worker SDK, bindings, theme,
browser and driver. No allocation hooks in timed builds. Ran sequentially
after builds, base first then candidate; repeated candidate first then
base. This is a shared machine without CPU isolation. Use `just summary`
to check [first](evidence/) and [reverse](evidence/reverse/) independently.
Reverse includes the same size and soak records for convenience.

AMD Ryzen 5 5500, Linux x86_64, Chromium 157.0.8103.78, NVIDIA RTX 3060
driver 595.112.07, ANGLE Vulkan WebGL2, `--enable-precise-memory-info`,
headless 1280 × 800, DPR 1. WebGPU hidden on these pages. Three canvases
742 × 362, 370 × 241 and 370 × 241; single subrack view 742 × 605.
All times below in ms, median / nearest-rank p95. A 20-sample p95 is
the second-largest value. No outlier removal. A flag is a prompt for
inspection and repetition; there is no significance test.

## Motion

Each [baseline](evidence/base-motion.json) and [candidate](evidence/candidate-motion.json)
run imported the same attached assembly, exercised three cancellation
paths, DPR changes, snapped world and local handles, undo/redo, save
and manifest export before timing. Then 30 inverse cycles × four gestures:
60 translations and 60 rotations. All 300 pointer moves per kind matched
submissions in all three views. Frame intervals are consecutive CPU
submissions within a held gesture (240 intervals per view and kind).
Move latency ends at the last of the first matching submissions across
views. Release ends at submission of the accepted revision. These are
different from presentation, GPU completion and disk write times.

|First pair|Base translate|Copy translate|Base rotate|Copy rotate|
|---|---:|---:|---:|---:|
|Input interval|16.70/16.80|16.70/16.80|16.65/16.80|16.70/16.80|
|Active rAF|16.60/18.00|16.60/18.00|16.60/17.60|16.60/17.70|
|Main|16.50/17.20|16.50/17.40|16.60/17.00|16.60/17.00|
|Top|16.60/17.10|16.60/17.20|16.60/16.90|16.60/16.90|
|Front|16.50/17.20|16.60/17.30|16.60/17.00|16.60/17.00|
|Move → all|3.95/5.00|4.00/5.00|3.40/4.20|3.40/4.20|
|Release → all|37.60/41.70|37.80/42.40|37.50/40.60|37.80/51.80|

In reverse order the candidate's worst view was 17.1 translating and
17.0 rotating. The first rotation release p95 increase fell to
40.0 → 40.9. Translation move p95 rose 4.6 → 5.1 in the reverse run
only. Release latency is outside the continuous-motion target.

No worker build requests while held; one per accepted release, with
three solid and mesh cache hits, zero solid builds and zero mesh misses.
Zero measured translation or basis drift at all 30 cycle ends. No new
geometry uploads, bytes, allocations or evictions. 48,672 resident
geometry bytes per view. Through the full first run including controls,
both builds wrote 217,152 instance bytes per canvas and 97,056/96,864/96,864
uniform bytes, without additional instance or uniform allocations.

### Virtual WebGPU

Separate headed Chromium, Xvfb 1600 × 1100 × 24. NVIDIA Ampere adapter
reported by the configured WebGPU device; same canvas sizes and DPR
approximately 1. [Base](evidence/base-virtual.json) and
[candidate](evidence/candidate-virtual.json) record the exact flags,
including forced native Vulkan. Same workload, sample count and matched
moves, zero geometry changes, builds while held or measured drift.

|First pair, p95|Base translate|Copy translate|Base rotate|Copy rotate|
|---|---:|---:|---:|---:|
|Input interval|53.6|52.8|51.6|53.2|
|Active rAF|52.9|52.2|51.0|51.9|
|Main|53.4|53.0|51.4|52.5|
|Top|53.2|52.9|51.4|53.2|
|Front|53.3|52.9|51.4|52.6|
|Move → all|4.2|4.1|3.4|3.5|
|Release → all|57.0|63.7|58.8|61.7|

**Both miss 33 ms.** The active rAF and input intervals also increase.
An independent control dispatched 96 unsnapped synthetic moves at rAF
under capture per kind, then cancelled. Worst-view p95s were 46.6 → 48.1
for translation and 46.0 → 46.2 for rotation. This reproduces the prior
[virtual display limitation](../m3.5/benchmarks.md) without isolating
its cause. No evidence of physical presentation timing, verified refresh
or input-to-photon performance. Use the [attended procedure](../m3.5/testing.md#physical-display-replay-and-capture).

The [reverse baseline](evidence/reverse/base-virtual.json) and
[reverse candidate](evidence/reverse/candidate-virtual.json) still missed
the target: worst view 53.3 → 52.8 translating and 52.3 → 51.5 rotating.
The first translation release p95 increase (+11.8%) fell to 58.2 → 61.2
(+5.2%) on repetition. All 300 moves per kind matched in each run.

## Selection and short edits

[Picks](evidence/candidate-picks.json) alternate the enclosure's centre
and empty background. Each of 20 selections hit part 1, instance 1,
face 67 in all views without a geometry upload. Measured from captured
pointerup. At 0.1 ms timer resolution the ray cost is frequently zero.
The [subrack bench](evidence/candidate-bench.json) repeats the
[M4 sequence](../m4/measurements.md) on 20 fresh navigations with browser
cache disabled. Load uses the first accepted frame's navigation clock.
Edits end at the first new accepted submission. Draft checks the unchanged
revision without dispatch; exports end at blob link activation.

|Action|Base|Candidate|Reverse base|Reverse candidate|
|---|---:|---:|---:|---:|
|Ray|0/0.20|0/0.10|0.10/0.10|0.05/0.10|
|Select → all|6.50/12.50|8.15/8.90|6.50/7.80|8.15/12.20|
|Load|1138.20/1244.60|1128.65/1187.60|1128.80/1173.20|1140.25/1191.10|
|Draft|11.50/12.50|11.80/12.30|11.55/12.40|11.60/12.00|
|Move|31.85/45.80|31.70/34.90|32.30/42.70|32.70/36.10|
|Swap|31.45/35.60|31.10/32.10|31.45/37.50|31.05/35.60|
|Fit|429.55/446.50|435.45/450.10|429.40/478.50|445.45/457.60|
|Frame|32.75/34.80|32.55/35.60|32.65/34.20|32.35/34.50|
|Return|30.25/32.80|30.65/31.50|30.45/31.50|30.80/32.60|
|Fork|30.30/46.20|30.35/31.40|31.00/32.90|30.85/45.60|
|STEP|70.05/74.20|71.50/75.90|69.50/76.40|69.85/80.70|
|Fork move|31.45/38.20|31.70/42.10|31.15/34.90|31.10/34.10|
|Recover|34.40/44.10|35.15/45.30|34.05/36.40|34.30/43.80|
|Add|32.00/34.70|32.15/37.00|31.95/34.10|32.15/33.50|
|Width|49.00/52.50|51.65/62.60|47.50/51.80|51.40/62.20|
|Device|33.05/35.90|33.05/34.90|33.50/42.70|32.90/35.90|
|Remove|30.85/34.50|31.25/32.80|31.30/32.70|30.60/33.80|
|Coupon|81.85/98.00|80.10/83.00|80.70/96.10|79.95/81.50|
|Coupon ZIP|91.80/100.70|90.80/97.80|90.20/97.10|90.90/98.00|
|Field|32.90/36.40|31.80/34.70|32.25/34.10|32.15/36.30|

### Investigation

Fork move p95 flagged only in the first pair; fork and recover only in
the second. The repeated changes were:

* **Selection median +25.4%** (+1.65 ms). In the first pair, per-canvas
  `submitMs` medians were 0.20/0.40/0.25 → 0.20/0.40/0.20. No comparable
  ray or draw cost increase. The pointerup-to-last interval also includes
  UI work and scheduling between views. The component's Web source diff
  changes imports only. Binary layout and scheduling remain possible
  contributors. No worker rebuild is needed for highlighting.
* **Width p95 +19.2%, +20.1%**. Each edit creates new geometry: one solid
  build, eight mesh hits, one miss, five geometry uploads on both builds.
  Worker p95 rose 39.0 → 44.7 and 38.7 → 44.0. The per-row remainder
  `ms − dispatch − worker` rose at p95 from 13.7 → 17.4 and 13.2 → 16.9.
  It includes transport, parsing, scheduling and draw. Marginal p95s
  cannot be added. In both candidate p95 rows specifically, worker time
  was 44–45 ms, with 6.1 and 7.5 ms of meshing. The slower samples were
  distributed across iterations. No cache invalidation difference found.

### Cross-check: change one binary at a time

The UI glue, worker glue, loader and stylesheet were byte-identical.
Both workers speak protocol 1. In a separate local [diagnostic](../../scripts/crossover425.sh)
I served all four pairings without rebuilding. Each used a fresh session
for 100 select/clear pairs, then the full 20-navigation benchmark.
[Raw picks and width rows](evidence/cross.json), in run order:

|UI / worker|Selection → all|Width|Worker within width|
|---|---:|---:|---:|
|Base / candidate|8.30/9.20|52.65/64.30|38.85/46.40|
|Candidate / base|7.40/8.40|48.30/61.90|36.10/46.60|
|Candidate / candidate|7.90/9.10|51.65/63.30|38.30/45.80|
|Base / base|8.40/9.20|48.65/51.60|36.05/38.40|

The longer pick comparison reversed the sign. All four ray p95s were
0.1 ms. Selection shows run variation; a sustained penalty is unconfirmed.
The width median tracked the worker choice in both UIs. Width p95 was
again higher for the matched candidate, and the original UI alone with
the new worker reproduced that tail. Two slow solid builds also lifted
the p95 of candidate UI / original worker. This points to worker execution
and occasional long samples; it does not isolate a cause in the renderer.
**Keep width open.** Before migration, isolate packet generation from
solid construction with repeated worker-only requests and time the same
saved reply through each UI. Require another matched release comparison
after any fix. Keep the matched UI and worker together outside this test.

## Retention and size

[Base](evidence/base-soak.json) and [candidate](evidence/candidate-soak.json)
each ran 1,000 alternating 5 mm edits in a separate `profile-memory`
UI with its own matching release worker. Every twentieth edit added a
partial number, Escape, undo and redo. All 1,100 commits reused geometry.
Post-GC checkpoints every 100 edits, scored from 200 to 1,000:

|Counter|Base start → end|Candidate start → end|
|---|---:|---:|
|Live UI bytes|2,143,420 → 2,143,638|2,143,428 → 2,143,432|
|Live blocks|15,711 → 15,711|15,711 → 15,711|
|UI capacity|7,995,392 unchanged|7,995,392 unchanged|
|Worker capacity|40,632,320 unchanged|40,108,032 unchanged|
|Used JS heap|4,191,324 → 4,371,700|4,190,644 → 4,370,828|
|Nodes / listeners|1,147/58 → 1,187/58|1,147/58 → 1,187/58|

Candidate live bytes fluctuated from 2,143,329 to 2,143,516. Least-squares
slopes over nine checkpoints were +0.124 and +0.013 bytes/edit. No
recurring live block growth. Within 64 KiB / 256 blocks throughout. Both
held 64 undo, zero redo, zero marks/measures and 40 geometry uploads
(698,512 bytes). The page heap and DOM did grow: five nodes per 100 edits,
as in the [M4 input-history controls](../m4/measurements.md). Rust UI
counts cannot bound JS, worker or driver retention.

The [new cancellation controls](evidence/cancel.json) used 1,300 edits
per session and requested GC every 100. Plain browser input and Studio
fill held at 1,011 and 2,112 nodes from 1,000 through 1,300. Studio with
synthetic input ended at 1,112 (range 1,112–1,118 after warmup).
Consistent with bounded browser editing history on this workload.

|WASM bytes, raw / gzip-9|Base|Candidate|
|---|---:|---:|
|Studio|8,590,192 / 2,908,216|8,590,442 / 2,907,996|
|Worker|22,385,538 / 6,493,534|22,386,104 / 6,494,387|
|Separate demo|—|2,412,720 / 911,188|

[Hashes](evidence/sizes.json). Excludes bindings, HTML and CSS. The
standalone [ray probe](evidence/rays.csv) matched exhaustive results for
700/700 synthetic rays. On the 34,992-triangle shared layout (2,916
instances), median/p95 was 300/992 ns indexed vs 573,183/616,789 ns
exhaustive, 347,864 index bytes. These CPU samples and the [Vulkan
readback and selection checks](evidence/vulkan.txt) ran during build
preparation; use them for correctness and scale context only.
