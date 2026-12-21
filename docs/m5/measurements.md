# M5 observations

Linux x86-64, Ryzen 5 5500, Chromium 157.0.8103.78 headless, NVIDIA
RTX 3060 via ANGLE Vulkan 1.4.329 WebGL2. The drivers hide WebGPU
for repeatability; normal adapter policy is unchanged. DPR 1, one view,
835 × 765 px in the 1440 × 960 project and grid window, 742 × 605
in the historical rack driver. [Replay](testing.md) · [Data](evidence/).

## Physical dimensions in the files

The [OCP results](evidence/geometry.json) agree across native and browser.
Five world solids span 126 × 84 × 26.8 mm. The 126 × 84 × 6.25 plate
has volume 28,721.064 mm³. Single bins measure 41.5 × 41.5 × 24.8 and
14,953.919 mm³ each; doubles measure 83.5 × 41.5 × 24.8 (or exchanged
axes) and 28,055.177 mm³ each. Both STEP assemblies have four zero-gap
plate contacts. Five bin pairs clear by 0.5 mm and one by 42.5 mm.
Manifold slicer reports for all four unique part files in both paths.
No single-copy bed envelope exceeds 256 mm. The full print row spans
354 mm including the four 5 mm gaps.

|Measured pair|Seating gap mm|Common mm³|Common after +0.6 X mm³|
|---|---:|---:|---:|
|PS1 single in S drawing socket|0|0|49.360|
|S foot in PS1 plate|0|0|45.510|
|Two PS1 singles, 21 mm pitch|0|0|41.238|
|S foot in PS1 lip|0|0|41.238|

Oversizing the independent foot by 0.5 mm radially gave 122.421 mm³
overlap. A separate CLI control moved an attached bin down 0.5 mm and
reported penetration. All stations in the ray checks matched within
0.01 mm, including straight and diagonal foot and socket cuts. Material
probes bracketing the nominal floor, lip, walls and divider intersection
also passed. These checks cover discrete samples of [PS1](profile.md).
Neither thermal effects nor extraction force can be inferred from them.

## Release edits

Twenty independent page loads per sequence, twenty samples per action.
Median / nearest-rank p95 (19th sorted value), ms. `?debug` enables the
existing counters. Start with a ready washer, then time Create → layout
with cold part caches. Remove c, preview and drop d one cell left, rotate,
undo, raise it, add a column, fork, return, download bin-3 as 3MF.
The [driver](../../scripts/grid5.mjs) uses DOM event timestamps through
first submission of the accepted frame. This excludes display scanout.
Preview uses an injected dragover and no worker request. A real mouse
drag is also checked in the tour. Export ends at anchor click.

|Action|Total|Worker|Solid phase|Mesh phase|New solids / immutable uploads|
|---|---:|---:|---:|---:|---:|
|Layout|1080.75 / 1180.70|1060.05 / 1149.80|938.95 / 1010.90|109.75 / 123.80|4 / 20|
|Remove|61.25 / 73.30|43.60 / 54.90|34.40 / 42.70|0.10 / 0.10|0 / 0|
|Preview|10.15 / 12.80|—|—|—|0 / 0|
|Move|54.05 / 58.90|40.60 / 46.00|33.50 / 38.90|0 / 0.10|0 / 0|
|Rotate|58.75 / 62.70|43.45 / 45.90|34.50 / 37.60|0 / 0|0 / 0|
|Undo|49.25 / 62.00|40.60 / 48.90|33.40 / 40.80|0 / 0.10|0 / 0|
|Height|261.90 / 307.50|251.00 / 287.50|229.00 / 262.40|15.35 / 17.70|1 / 5|
|Divider|278.95 / 313.30|263.80 / 297.40|239.85 / 268.30|16.90 / 21.20|1 / 5|
|Fork|61.45 / 78.40|43.30 / 63.40|33.15 / 51.00|0 / 0.10|0 / 0|
|Return|49.05 / 64.60|40.30 / 53.00|33.20 / 45.10|0 / 0|0 / 0|
|Individual 3MF|61.50 / 78.70|—|—|—|—|

The solid phase includes assembly and validation even on cache hits.
Preview placement avoids that work. A move hit all four mesh entries;
height and divider changes hit three each. Initial layout: 10,556
triangles, 417,064 uploaded bytes. Move: 288 bytes of dynamic data,
upload 0.20 / 0.30 ms and submission 0.50 / 0.90 ms. Detailed dispatch,
cache, byte and timing counters are in [the samples](evidence/grid-bench.json).
Independent quantiles need not add.

## Allocations and storage

`profile-memory` in a separate UI with the matching release worker.
Two identical local grid documents, one cell free. Each group moves d
left, rotates, undoes, moves back and switches documents, then repeats
on the other copy. Flush and await actual save after every action.
At 100-action intervals settle, request JS GC, sample Wasm live bytes
and blocks, CDP heap, listeners, DOM and storage, and read the actual
IDB body. Check both document designs against the starting state.

* [Grid](evidence/grid-soak.json) 200 → 1,000: 1,675,594 → 1,675,639
  live bytes, 16,113 blocks throughout, maximum absolute deviation 101
  bytes. One frame surface, empty undo after switch, four GPU entries,
  416,704 resident bytes, 20 cumulative immutable uploads, 33,292,288
  worker capacity, 1,082 nodes, 124 listeners. No additional solids.
* JS heap +110,008 bytes after GC, last 200 +1,244. Logical ASCII body
  1,566 → 1,568 bytes with revision digits. Origin IDB usage reached
  4,213,650 then fell to 2,021,009 bytes. The browser manages its log
  and compaction. These figures cannot predict eventual quota or prove
  absence of all leaks.
* Separate M4.5 [project run](evidence/project/soak.json) on M5:
  +105 live bytes, zero blocks, unchanged worker capacity, +5 stored
  bytes. [Three restarts and deletion](evidence/project/restart.json)
  left zero project records. No profiler in the normal release.

## Payload

Bytes raw / Python gzip level 9 on the WASM binaries, excluding glue.
M4.5 `3d24059` Studio 8,734,004 / 2,957,289, worker 22,404,515 /
6,491,204. At the helper checkpoint Studio 8,752,905 / 2,967,368;
this includes the earlier registry change. Moving the small browser
helpers to Rust reduced handwritten JS by 35 lines including whitespace and increased this
combined UI measurement. [Storage trade-offs](storage.md).

|Build|Studio raw / gzip|Worker raw / gzip|
|---|---:|---:|
|First M5 run|8,847,736 / 3,003,129|23,006,498 / 6,647,572|
|With ordered comparison|8,847,259 / 3,002,983|23,007,599 / 6,647,452|
|Final multi-cell drag|8,847,965 / 3,003,167|23,007,564 / 6,647,463|

From the M4.5 baseline: +113,961 raw / +45,878 gzip for Studio,
+603,049 / +156,259 for the worker. CSS 277,900 / 43,314 → 278,101 /
43,364. The larger worker accounts for 77% of the added compressed
Wasm bytes. [Release file fingerprints](evidence/payload.json) identify
the frozen and final pairs measured here. Neither includes the test stand.

## Live M4 and M4.5 controls

The original control was frozen before editing on `3d24059`, including
the release pair, CLI, project fixtures and two timing runs. The first
candidate timing pass used `8df30b1` with parallel local build and test
activity. The release phase breakdown above and the grid allocator run
refer to that checkpoint. The later ID-based comparison and quantity
wording changes do not change PS1 construction.

|Historical operation, ms|Before|First candidate|
|---|---:|---:|
|Rack load|1119.45 / 1223.00|1402.05 / 2239.60|
|Rack move|32.20 / 33.80|38.55 / 55.80|
|Rack fit|423.60 / 466.80|494.90 / 706.50|
|Coupon ZIP|90.25 / 96.60|104.15 / 143.50|
|Small project Apply|35.65 / 38.30|48.95 / 66.20|
|Small project save|192.45 / 202.90|199.25 / 263.10|
|Heavy project Apply|30.60 / 37.30|49.25 / 62.20|
|Heavy project save|225.20 / 393.90|239.70 / 342.70|
|Heavy previous save|18.45 / 21.00|31.25 / 56.50|

The heavy project includes four inactive synthetic STEP assemblies.
Automatic save includes 180 ms coalescing and transaction completion.
Median backup and stored-record sizes matched exactly: 1,098.5 and
2,612 bytes for small, 323,250.5 and 664,036 for heavy. See [project
method](../m4.5/measurements.md) and [rack method](../m4/testing.md).
The first pass exposed slower rack and project timings. Background
activity differed, so these numbers alone cannot assign a cause.

## Serial repeat

`just m5-full` completed with the same frozen M4.5 pair and an M5 build
with ordered comparison. The drivers ran sequentially in fresh profiles.
No concurrent legacy release. This was a working machine; local checks
including a Clippy pass and independent readers ran during the campaign.
These results precede the final change to how the grid handles dragging
and duplication of long bins and the inspector's reference toggle.
[Second samples](evidence/repeat/) · 20 per action, median / p95 in ms.

|Historical operation|M4.5|M5|
|---|---:|---:|
|Rack load|1174.05 / 1244.90|1180.60 / 1268.30|
|Rack move|31.70 / 36.80|32.40 / 36.60|
|Swap|31.25 / 34.70|32.05 / 45.10|
|Fit|431.75 / 458.70|431.35 / 481.10|
|Device|33.95 / 36.30|34.20 / 42.10|
|Coupon|81.20 / 96.30|82.25 / 109.90|
|Coupon ZIP|95.50 / 100.20|91.05 / 101.30|
|Small project Apply|33.65 / 36.30|34.80 / 37.00|
|Small save|194.20 / 232.60|195.20 / 212.60|
|Small switch then rebuild¹|32.90 / 35.50|33.10 / 35.20|
|Heavy Apply|31.10 / 40.00|31.15 / 38.90|
|Heavy save|229.90 / 548.50|225.95 / 290.30|
|Heavy switch then rebuild¹|27.10 / 34.20|28.00 / 33.10|
|Heavy previous save|18.15 / 22.90|16.35 / 19.70|

¹ From active-button change to matching frame. The preceding click to
button change measured 6.00 / 7.70 → 5.80 / 7.10 for small and
6.20 / 7.70 → 6.00 / 8.10 for heavy.

The broad slowdown in the first run did not recur. Keep the higher
p95 values visible: swap grew 10.4 ms, including 5.2 ms in the worker.
Neither build made new solids or immutable uploads on swap or move.
Coupon p95 increased 13.6 ms, with a solid phase of 50.0 → 68.4 ms
and the same four builds and 20 uploads. A p95 of 20 samples excludes
the slowest; the largest heavy acknowledgements were 1,212.4 and
516.5 ms respectively. Do not rely on a timer for safe closure.

|Grid event|Total|Worker|Solid|Mesh|
|---|---:|---:|---:|---:|
|Cold layout|1039.55 / 1084.10|1022.15 / 1064.90|906.15 / 941.60|103.05 / 112.00|
|Local preview|9.70 / 10.50|—|—|—|
|Drop|55.15 / 57.50|40.55 / 44.70|33.20 / 37.30|0 / 0|
|Turn|48.40 / 61.10|39.50 / 43.30|32.50 / 35.50|0 / 0|
|Undo|46.50 / 49.80|38.20 / 41.10|31.45 / 34.50|0 / 0.10|
|Raise|256.30 / 278.90|241.80 / 260.90|219.95 / 238.50|14.30 / 16.80|
|Divide|263.40 / 294.20|249.80 / 276.40|226.90 / 249.00|16.10 / 17.70|
|Fork|49.45 / 63.20|40.15 / 43.80|32.10 / 35.90|0 / 0.10|
|3MF download|59.05 / 62.40|—|—|—|

Every move, turn, undo, fork and return reused the solids and meshes
with zero immutable uploads. A drop spent 0.40 / 0.50 ms in dispatch,
0.20 / 0.30 ms uploading and 0.40 / 0.50 ms submitting. Each height or
divider edit built one solid and uploaded five buffers. Cold construction
and rebuilding one recipe dominate the wait.

The [second grid soak](evidence/repeat/grid-soak.json) measured
1,675,806 → 1,675,887 live bytes (+81; maximum deviation 109),
16,113 blocks, 125 listeners, 1,082 nodes, unchanged worker capacity
and GPU counters, +109,528 JS heap bytes and +2 body bytes. The browser
reclaimed space twice during the run. Both soaks meet the declared gate.
The [older rack soak](../m4.5/measurements.md) began at 2,021,120 live
bytes and 13,086 blocks at 200 actions. The M5 rack run began 284,655
bytes and 3,023 blocks higher. That fixed cost includes a larger catalog
and UI; no individual allocation source was isolated.

## Final grid

After the multi-cell drag, duplication and inspector changes, I repeated
the [release sequence](evidence/final/grid-bench.json) and a separate
[1,000-action allocator run](evidence/final/grid-soak.json). Same display
and method as above. Twenty observations per action, median / p95 in ms.

|Action|Total|Worker|Solid|Mesh|
|---|---:|---:|---:|---:|
|Cold layout|1021.40 / 1048.80|1002.80 / 1028.20|888.45 / 910.20|103.65 / 108.70|
|Remove|50.10 / 62.90|40.60 / 44.40|33.25 / 34.60|0.10 / 0.20|
|Local preview|9.60 / 10.60|—|—|—|
|Drop|55.65 / 57.40|39.50 / 42.00|32.40 / 35.00|0 / 0|
|Turn|47.50 / 51.10|38.70 / 41.50|31.90 / 34.50|0 / 0|
|Undo|46.60 / 58.20|38.25 / 41.50|31.50 / 34.40|0 / 0|
|Raise|260.70 / 278.70|243.15 / 265.90|221.00 / 244.20|14.40 / 15.60|
|Divide|262.85 / 266.20|248.20 / 258.00|226.10 / 234.00|15.80 / 16.80|
|Fork|49.20 / 62.90|39.90 / 43.40|32.25 / 34.20|0 / 0|
|Return|47.30 / 48.80|38.40 / 40.50|31.80 / 33.60|0 / 0.10|
|3MF download|58.90 / 62.50|—|—|—|

Drop: four mesh hits, no new solids or immutable uploads, 0.30 / 0.40
dispatch, 0.20 / 0.30 upload and 0.40 / 0.80 submission. Raise and divide
each built one solid and uploaded five buffers. The long-bin offset drag
and duplication in the separate [tour](evidence/grid-tour.json) reused all
three then-present meshes and built no solids.

Action 200 → 1,000: 1,678,071 → 1,678,180 live bytes (+109; maximum
deviation 135), 16,113 blocks throughout, 125 listeners, 1,082 nodes,
four GPU entries, 416,704 resident bytes, 20 cumulative immutable uploads
and 33,292,288 worker capacity. JS heap rose 110,128 bytes, the stored
body grew by two bytes and IDB usage fell by 1,182,594 bytes. All three
grid runs met the predeclared retention and cache gates.
