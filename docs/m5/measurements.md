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
