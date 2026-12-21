# M5.5 measurements · 22 December 2026

NixOS x86-64, Ryzen 5 5500, Rust 1.100.1, wasm-bindgen 0.2.130,
Node 24.22.3, Chromium 157.0.8103.78 headless, local assets, WebGPU
disabled by the harness. [Replay](testing.md). The host also ran build
and regression jobs; these are observations on this workstation.
Each action has 20 release observations, median of the middle two and
nearest-rank p95 (19th sorted value). Measurements include the first
iteration. No trimming. The separate allocator build is excluded.

## Five objects

|Native, ms|Median|p95|
|---|---:|---:|
|Generate preview job|577.158|694.651|
|Manufacturing meshes, bounds, identities and seed|205.028|235.345|
|Arrange all|0.00939|0.01397|
|Validate placements|0.00176|0.00302|
|Check transformed meshes and write one 3MF in memory|41.570|51.700|

[Native samples](evidence/native.json) · [phase boundaries](../../crates/generators/examples/prepare55.rs).
`Instant` brackets each phase in one process. The writer reuses the
manufacturing meshes just measured. The [isolated solver bake-off](packing-research.md)
uses a different grid, data structures and timing boundary.

|Chromium, ms|Median|p95|
|---|---:|---:|
|Reopen Prepare with cached stock|10.85|15.40|
|Arrange all|0.70|1.10|
|Validate|0.40|0.60|
|Switch to an empty plate|0.50|0.80|
|Rotate a square by 90°|0.90|1.20|
|Pointer move preview|0.60|0.80|
|Release / commit|1.20|1.40|
|Selected 3MF to download dispatch|269.40|294.50|
|Worker portion of selected export|268.25|292.40|
|All plates ZIP, one nonempty|269.95|287.80|

[Browser samples](evidence/browser/bench.json) · [automation](../../scripts/prepare55.mjs).
Use the page clock from capture through the last observed workspace DOM
mutation before the two-frame settling barrier. Reopen ends on workspace
insertion. This excludes initial CAD startup and stock acquisition.
These are DOM latencies, not display timings. Download ends at anchor
dispatch; filesystem completion is excluded. Worker time is the returned
artifact duration and includes remeasurement. Export dominates warm
interactions. Browser and native timings cover different work.

## Payload

M5 `17e7bd6` to Studio `c59290c`, matching production worker,
same release flags. Bytes, gzip level 9. [Sizes and SHA-256](evidence/payload.json).

|Asset|Raw before → after|Δ raw|gzip before → after|Δ gzip|
|---|---:|---:|---:|---:|
|Studio WASM|8,847,965 → 9,061,287|213,322|3,003,167 → 3,079,084|75,917|
|CAD worker WASM|23,007,564 → 23,083,926|76,362|6,647,463 → 6,675,404|27,941|
|CSS|278,101 → 280,621|2,520|43,364 → 43,961|597|

Combined WASM increase 289,684 raw / 103,858 gzip. No new runtime
library. These sizes exclude JS glue, HTTP framing and caching effects.

## Retention

[Ten samples](evidence/browser/soak.json). A separate release build with
Rust allocation counters ran 100 rounds of turn/undo, duplicate/undo,
lock/undo, switch away/back, remove/undo, advancing an animation frame
per action. Every 100 actions also drag, save a changed pose, undo, save
again, verify the restored coordinates and exact active body, force JS
GC via CDP and sample. This exercises 1,000 button actions plus ten drag
cycles and 20 distinct writes. Compare settled states, not peaks.

|Metric|200 actions|1,000 actions|
|---|---:|---:|
|Live Studio Rust bytes|1,718,155|1,718,159|
|Live allocations|16,942|16,942|
|JS heap bytes after GC|4,055,660|4,186,864|
|Documents / nodes / event listeners|3 / 1,251 / 82|3 / 1,251 / 82|
|Worker WASM capacity, bytes|36,306,944|36,306,944|
|Viewport entries / resident bytes|4 / 416,704|4 / 416,704|
|Cumulative geometry uploads|20|20|
|Projects / current and previous body lengths|1 / 2,435 each|1 / 2,435 each|
|Storage revision / CDP IndexedDB usage, bytes|5 / 49,716|21 / 232,942|

Live bytes increased by four at 900 actions; the allocation count
stayed fixed. No further CAD requests or geometry
uploads during the bed edits. The JS heap grew 131,204 bytes between
the two checkpoints. Browser-reported storage increased by about 22.9 kB
per pair of writes while the two logical bodies stayed fixed. This run
does **not** establish a disk plateau, long-term JS stability, peak GPU
usage or worker live allocations. A longer write/idle/restart run with
separate storage and heap snapshots would distinguish compaction from
retention. The soak covers bed edits; perspective remounts and repeated
large exports need separate stress tests.

The offline checker uses the M4 limits of 64 KiB and 256 live allocations
from sample 200 onward. It also checks the settled DOM counts, geometry
and worker counters, body lengths and two new storage revisions per cycle.

## Independent repeat of the workflow

The full checker repeated [native phases](evidence/repeat/native.json),
[20 browser iterations](evidence/repeat/browser/bench.json) and
[1,000 actions](evidence/repeat/browser/soak.json) on the same host.
Native planning was 0.00811 / 0.01067 ms and validation 0.00169 /
0.00198 ms. Browser Arrange was 0.85 / 1.30 ms; selected export
291.85 / 399.50 ms and ZIP 308.05 / 364.80 ms. Keep both runs:
the export tail was substantially longer on repeat. The second soak
again added four live Rust bytes and zero allocations from 200 to
1,000 actions. Final JS heap 4,186,776 bytes, IndexedDB usage 232,986
bytes. Both artifact checksum sets, the parsed geometry report and
payload hashes matched the first measurements.

## Files

The [world check](evidence/geometry.json) counted 30,268 triangles:
8,940 + 2 × 6,092 + 2 × 4,572. Signed volumes in mm³: 28,721.408,
28,054.703 twice, 14,953.541 twice. Min Z zero, max Z 6.25 or 24.8 mm.
The [native hashes](evidence/SHA256SUMS) and [browser hashes](evidence/browser/SHA256SUMS)
differ. Matching every vertex to six decimal places, triangle counts,
oriented closed surfaces, volume and matrix checks establish the tested
geometric agreement. Native and WASM triangle lists differ; byte identity
or identical face indexing across builds is not required.
