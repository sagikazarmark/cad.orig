# Generation, manipulation and assembly size

See [replay commands and physical capture](testing.md). The offline
report is `sh scripts/check35.sh summary`. It reads plain JSON and
gzip-compressed JSON, verifies the paired workloads and recomputes
median / **nearest-rank p95** in milliseconds. Each distribution
includes its own Studio UI, bootstrap, JS snippets and worker. `base`
is `973d760`; `candidate` is `7d27c97`. The [live allocator](memory.md)
is excluded. Timing targets apply to the release builds.

## Generation method

* Linux 7.3.5 x86-64, Ryzen 5 5500, powersave, 33,510,891,520 bytes
  reported RAM. Chromium 157.0.8103.78, Node 24.22.3, Playwright
  1.66.1, 1280 × 800 headless browser, DPR 1, 742 × 605 canvas.
  `--enable-precise-memory-info`, WebGPU API hidden, ANGLE Vulkan
  WebGL2 on RTX 3060, NVIDIA 595.112.07. Each run records browser
  arguments, device, start time, payload digests, load samples and
  cache counters. `host.txt` adds UTC bounds, kernel, load averages,
  governor and a GPU power snapshot. These are shared-host observations.
* The [runner](../../scripts/balanced35.sh) starts six browser processes,
  each with a fresh worker and isolated copy of the complete distribution:
  M3 then candidate, candidate then M3, M3 then candidate. Each uses
  a cache-disabled navigation, prime and reload. Switch to the paired
  rack and warm both directions before measurement. No startup,
  positioning, warm-up, shared edit or cached return enters the one-bay
  statistic. Each direction has 20 measured edits per run, so p95 is
  the **second slowest**; the maximum and count strictly over 1,000 ms
  are also relevant. The target is ≤1,000 ms per direction.
* The [driver](../../scripts/bench2.mjs) walks 20 side clearances from
  0.105 to 0.257 mm in 0.008 mm increments, permuted by stride 7 with
  a different start for each pair. The first device alternates. Repeat
  the same gaps with the opposite starting device after 19 intervening
  clearances. The right device remains NUC8. The shared edit must miss
  both solids and meshes, the device switch must hit one and rebuild
  one, and the return must hit both. Reverse traversal at each gap
  reproduces each configuration, ordered part IDs, volumes and triangle
  count. The offline check pairs those and the cache records across
  revisions. Neither a changed clearance distribution nor a warm return
  should masquerade as a one-bay speedup.
* The page captures the input before dispatch and subtracts it from
  the first CPU submission timestamp for the accepted revision. Stage
  samples include input → dispatch, validation, solid work, tessellation,
  packet, encode, transfer, decode, upload and submission. Some intervals
  overlap and quantiles are computed independently. Do not sum p95s.
  The raw `version: m2.5` identifies a driver mode.

### Balanced results · pass

**All 12 direction/run combinations passed.** No one-bay edit exceeded
one second on either revision (0/120 each). The worst candidate direction
p95 was 813.00 ms. No builds, soaks or other benchmark browsers were
scheduled during these runs. The first one-minute load average was 7.79
after earlier checks, then 3.45, 2.28, 1.88, 1.91 and 2.04 at subsequent
starts. The six [raw runs](evidence/balanced) span 09:16:02–09:27:40 UTC
on 2026-12-21. Power snapshots ranged from 17.03 to 30.53 W.

| Run in order | 7 → 8 (20) | Max | 8 → 7 (20) | Max | Shared (40) | Cached (40) |
|---|---:|---:|---:|---:|---:|---:|
| [Base 0](evidence/balanced/base-0/results.json.gz) | 780.30 / 804.80 | 829.8 | 769.70 / 813.70 | 820.0 | 1595.55 / 1714.10 | 82.95 / 88.60 |
| [Candidate 0](evidence/balanced/candidate-0/results.json.gz) | 749.10 / 799.80 | 831.5 | 761.40 / 784.90 | 796.1 | 1563.95 / 1645.20 | 81.00 / 84.60 |
| [Candidate 1](evidence/balanced/candidate-1/results.json.gz) | 764.10 / 803.70 | 880.4 | 755.25 / 813.00 | 892.1 | 1595.95 / 1646.00 | 81.15 / 84.60 |
| [Base 1](evidence/balanced/base-1/results.json.gz) | 759.85 / 798.10 | 799.5 | 756.80 / 822.30 | 879.9 | 1595.15 / 1668.80 | 81.45 / 85.70 |
| [Base 2](evidence/balanced/base-2/results.json.gz) | 762.85 / 783.40 | 787.6 | 764.10 / 786.10 | 797.1 | 1578.95 / 1666.70 | 80.90 / 83.60 |
| [Candidate 2](evidence/balanced/candidate-2/results.json.gz) | 767.25 / 799.40 | 813.8 | 764.45 / 784.40 | 799.7 | 1589.20 / 1700.50 | 81.25 / 85.10 |

| Stage, 60 edits per column | Base 7 → 8 | Candidate 7 → 8 | Base 8 → 7 | Candidate 8 → 7 |
|---|---:|---:|---:|---:|
| Input → submission | 765.15 / 799.50 | 763.90 / 803.70 | 764.40 / 813.70 | 762.80 / 799.60 |
| Input → dispatch | 2.00 / 2.20 | 1.80 / 1.90 | 2.00 / 2.30 | 1.80 / 1.90 |
| Validation | 0.10 / 0.20 | 0.10 / 0.20 | 0.10 / 0.20 | 0.10 / 0.20 |
| Solid | 643.65 / 674.00 | 637.00 / 677.20 | 640.95 / 684.00 | 636.90 / 665.80 |
| Mesh | 95.50 / 100.80 | 94.85 / 99.70 | 95.15 / 99.00 | 93.70 / 99.80 |
| Packet | 8.80 / 9.50 | 8.70 / 9.50 | 8.75 / 9.40 | 8.70 / 9.30 |
| Encode | 1.00 / 1.40 | 1.00 / 1.40 | 1.00 / 1.20 | 1.00 / 1.20 |
| Transfer | 0.20 / 0.40 | 0.30 / 0.40 | 0.20 / 0.40 | 0.20 / 0.40 |
| Decode | 5.70 / 6.20 | 5.50 / 6.30 | 5.60 / 6.30 | 5.60 / 7.30 |
| Upload | 0.50 / 0.70 | 0.50 / 0.60 | 0.50 / 0.60 | 0.50 / 0.70 |
| CPU draw | 0.40 / 0.80 | 0.40 / 0.80 | 0.40 / 0.60 | 0.40 / 0.50 |
| Receipt → submission | 11.00 / 17.90 | 10.85 / 17.60 | 12.40 / 18.60 | 12.10 / 18.40 |

Pooling both directions gives 764.45 / 812.80 for M3 and 763.60 /
799.80 for the candidate. At identical positions the candidate was
faster on 29/60 edits in each direction. Median paired changes were
+1.20 and +0.35 ms. The two distributions overlap heavily. The historical
[M3 tail](../m3/benchmarks.md) of 1,358 ms did not reproduce on the
same M3 application here. This comparison cannot assign that difference
to the UI fixes. The slowest candidate edit (run 1, r113, 0.233 mm)
spent 763.4 of 892.1 ms in solid construction and 99.2 ms meshing. Solid
work took a median 83.94% of candidate time. A shared change still costs
roughly 1.6 s. Keep the current cache behavior: observed reuse is correct
and there is no evidence here for a new invalidation strategy.

### Payload

| Delivered resource | M3 raw / gzip-9 bytes | Candidate raw / gzip-9 bytes |
|---|---:|---:|
| Forms demo | 6,113,878 / 2,012,451 | 6,121,999 / 2,015,602 |
| Studio WASM | 8,533,715 / 2,892,952 | 8,406,954 / 2,847,321 |
| Studio incl. worker | 31,221,064 / 9,407,700 | 31,092,585 / 9,361,831 |

Studio saves 45,869 compressed bytes. The [candidate payload](evidence/gate/payload3.json)
uses independent gzip-9 per shipped file, excluding type declarations.
The worker and bootstrap are identical. Static source for the renderer,
CAD kernel and cache did not change.

## Motion method

The [motion driver](../../scripts/gestures3.mjs) uses the attached
plate, two spacers and clearance reference. It checks end-on handles,
resize and DPR, Escape, pointer cancellation, lost capture, local rotation,
undo/redo, JSON and manifest before timing. A 121-callback idle sample
precedes 30 inverse cycles. Each cycle rotates 75°, translates 10 mm on
a different axis, then reverses translation and rotation. Axes cycle;
translations alternate world and local. Five snapped Playwright mouse
moves per gesture produce 300 pointer moves and 60 releases **per action**.
The main camera is isometric; linked views are top and front.

The **≤33 ms** criterion is per active view for consecutive CPU submissions
within a gesture. A submission is matched to the latest move preceding
it. Move latency uses the latest of the first matching submissions across
all views; unmatched moves do not enter that distribution. Release latency
ends at the latest observed submission for the accepted revision, with
all views settled and exports ready. The active rAF sample includes
pointer capture and settling while held. Browser-driven input spacing
includes automation and event scheduling. These measures cannot establish
GPU completion, physical presentation or input-to-photon latency.

After timing, separate unsnapped X translation and Z rotation controls
dispatch 96 synthetic pointer moves each, one per animation frame under
real capture, then cancel. These reduce automation overhead and change
the motion; they are excluded from target scoring. Each backend also has
a separate short compositor trace. Raw display directory suffix `0`
means three views, `1` means one. The `trace` directories are diagnostics.

## Scale method

The [driver](../../scripts/scale35.mjs) uses a plate and repeated washer
definition in a short mount, long chain or wide set of siblings.
Each fresh page selects the last occurrence in the tree, picks the plate
in the canvas, then translates and reverses the root 20 times in total.
Each gesture has one snapped move. Check all descendant positions, undo,
save, redo, reopen, worker ZIP, native poses and STEP solid count. The
limit tests accept 32 occurrences and 16 definitions together and reject
33 and 17 separately with paths. The generation and scale latency metrics
are distinct: scale measures one move to preview and release to accepted
submission. UI capacity is sampled after the tour; worker and geometry
at import. Instance bytes include the undo checkpoint.

| [Case](evidence/scale.json) | Move ms | Release ms | Triangles | UI capacity B | Worker capacity B | Instance writes B |
|---|---:|---:|---:|---:|---:|---:|
| 3 | 2.50 / 3.00 | 36.65 / 37.40 | 1,036 | 4,456,448 | 9,175,040 | 8,856 |
| 16 chain | 2.60 / 2.90 | 38.30 / 42.30 | 5,404 | 5,111,808 | 9,240,576 | 47,232 |
| 16 wide | 2.55 / 3.20 | 38.05 / 42.60 | 5,404 | 5,111,808 | 9,240,576 | 47,232 |
| 32 chain | 2.55 / 3.40 | 42.25 / 56.70 | 10,780 | 6,029,312 | 9,371,648 | 94,464 |
| 32 wide | 2.50 / 3.00 | 39.85 / 42.60 | 10,780 | 6,029,312 | 9,371,648 | 94,464 |

All five passed in headless WebGL2 on the generation setup. The resident
geometry stayed at 48,672 bytes in three cache entries including the
initial scene, with 15 uploads before motion and zero additional
geometry uploads. Doubling 16 to 32 doubled instance traffic. The longest
chain showed the highest release p95; the single-move measurements do
not test continuous pacing. These are repeated simple parts, with two
definitions in use. They do not justify raising the limits or predict the
cost of 16 different complex solids.
