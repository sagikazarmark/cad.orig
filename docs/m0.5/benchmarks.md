# Browser performance and local hardware run

## Results

Source `acffe76`. The two headless series ran sequentially, with zero failed trials.
Every measured scene passed the pick/clear and idle checks. All wgpu
selection and camera changes left geometry upload counts unchanged.
[RTX raw](evidence/rtx.json) · [RTX tables](evidence/rtx.md) ·
[SwiftShader raw](evidence/swiftshader.json) · [SwiftShader tables](evidence/swiftshader.md).

**Median / p95 in ms**. Live is cold submission, edit starts at dispatch
after debounce. Orbit columns give submission intervals in the short
synthetic drag. Click measures a successful selection on the 64-gauge array.

|Adapter and build|Live|Edit|Orbit 1,744|Orbit 111,616|Click 111,616|
|---|---:|---:|---:|---:|---:|
|RTX 3060 · A three-d GL|887.5 / 919.9|61.1 / 61.8|16.7 / 17.2|16.7 / 16.8|66.5 / 67.9|
|RTX 3060 · wgpu GL|681.4 / 687.5|59.7 / 60.4|33.3 / 33.5|33.3 / 33.5|17.1 / 17.1|
|RTX 3060 · auto → GL|687.5 / 720.9|60.1 / 60.7|33.3 / 33.5|33.3 / 33.5|17.1 / 17.2|
|SwiftShader · A three-d GL|835.8 / 841.4|61.1 / 61.7|16.7 / 16.8|41.8 / 44.1|67.1 / 68.6|
|SwiftShader · wgpu WebGPU|680.5 / 693.9|58.9 / 75.3|33.3 / 33.4|33.3 / 33.5|17.0 / 17.1|
|SwiftShader · wgpu GL|724.9 / 737.1|60.0 / 61.5|33.3 / 33.5|33.3 / 33.5|17.0 / 17.1|
|SwiftShader · auto → WebGPU|677.6 / 679.6|59.7 / 70.7|33.3 / 33.8|33.3 / 33.5|16.7 / 16.9|

Chromium exposed `navigator.gpu` on the measured RTX run but returned no
adapter. Auto reported the reason and used ANGLE Vulkan/NVIDIA WebGL2.
The WebGPU rows in this table use **software**. On the hardware run three-d delivered
more frequent synthetic orbit updates. The new lab missed M0's provisional
strict gauge p95 below 33 ms on this path. Its CPU draw median was 0.3 ms.
The consistent two-refresh cadence at small sizes warrants investigation
of scheduling before shader optimization. Selecting a face in the same
merged array reached submission about 49 ms sooner in the new lab; the
A path counts face triangles and repacks the shaded mesh. Three linked
views submitted a selection in 17.7 / 17.8 ms on RTX auto.

### Browser-driven drag and 100 edits

[Raw samples](evidence/interaction.json) · [runner](../../scripts/interaction05.mjs).
Using default headless RTX auto with the NVIDIA ICD, Playwright drove
mouse-down, sinusoidal horizontal mouse moves and release through Chromium's
input path. A MutationObserver collected submission timestamps from frame
reports. Three ten-second runs per scene, reset between trials. No geometry
updates during orbit, and no new frames during each 500 ms idle check.

|Scene|Intervals by run|Median ms|p95 ms by run|Over 50 ms|
|---|---|---:|---|---:|
|Gauge|600, 600, 600|16.7|16.8, 16.8, 16.8|0|
|Merged gauges|599, 600, 600|16.7|16.9, 16.8, 16.9|0|

This test **passes** the provisional gauge orbit target. Input delivery and
observation differ from the short synthetic loop: events arrive through
the browser, outside the test page's own RAF callback. The faster result
rules out an intrinsic 30 Hz renderer ceiling in this configuration. It does
not isolate which scheduling or observation difference caused the discrepancy.

Then 100 alternating NUC8/NUC7 changes at 0.30 mm, one accepted revision
and geometry update each. Input through submission was 197.1 / 213.7 ms;
dispatch through submission 45.0 / 61.7 ms. Worker capacity was 11,272,192
bytes throughout. UI capacity was 2,293,760 bytes at edit 10 and 2,424,832
at edit 100. The observed growth is two WASM pages. No leak conclusion.
At revision 101, STEP/STL/GLB were 58,312 / 87,284 / 62,036 bytes;
one export each took 11.1 / 0.6 / 2.0 ms in the worker and 60.4 / 68.6 /
60.8 ms from Playwright click request to local download path. File geometry
is checked separately in [compatibility](compatibility.md).

On RTX auto the cold pixel check was 819.0 / 844.3 ms, warm submission
581.8 / 584.4 ms, and input through submission 214.1 / 214.4 ms. Median
cold worker startup through coupon was 301.8 ms, then 207.3 ms dispatch
to first receipt. Warm edits spent 26.25 ms on the solid, 20.05 ms meshing,
0.10 ms encoding, 0.15 ms in delivery and 0.10 ms decoding the 81,365-byte
packet (medians). The workload and UI times have different boundaries.

### Scaling on RTX auto GL

|Layout|Triangles|UI WASM capacity, bytes|Writes, bytes|Replacement incl. input, ms|Upload, ms|Draw CPU p50 / p95, ms|
|---|---:|---:|---:|---:|---:|---:|
|One mesh|4,999,122|1,021,771,776|148,605,144|976.1|290.9|0.30 / 0.40|
|2,442 unique meshes|5,001,216|752,943,104|148,952,232|740.1|213.1|8.95 / 11.30|
|2,442 shared instances|5,001,216|3,997,696|148,872|48.5|0.2|0.30 / 0.40|

The one-mesh case has cheap draws **after** a nearly one-second replacement.
Shared occurrences avoid roughly 1,000× the writes of separate objects.
This result depends on exact sharing, fixed translation-only transforms and
small source meshes. It does not bound unique production CAD or temporary
peak memory. On software WebGPU, at ~1M triangles, residual queue waits
were 3.7 ms for a merged mesh, 49.7 ms for distinct objects and 33.1 ms
for instances. Sharing reduces CPU and storage costs; all visible triangles
still need rasterization.

### Accelerated WebGPU and WebGL2 on the same host

[Raw headed run](evidence/rtx-headed.json) · [all sizes](evidence/rtx-headed.md) ·
[driver probes](evidence/probe.jsonl) · [rendered selection](evidence/gauge-rtx.png).
The same binaries were exercised at `5be6979` in Chromium **headed under
Xvfb**, with the Vulkan overrides below. A and forced GL reported ANGLE
NVIDIA RTX 3060. Forced WebGPU and auto both reported `nvidia ampere` on
the requested device, including every stress page. All twelve trials
passed. This establishes hardware execution on this installation with
test flags; the ordinary headless run took GL. Xvfb has different timing
and composition from both headless and a physical display. Parts of this
run overlapped the isolated build and functional checks. Preserve the
outliers; avoid ranking the APIs by these startup or tail samples.

|Headed build|Cold submit ms|Edit from dispatch ms|Gauge synthetic orbit ms|111,616 click ms|5M distinct objects CPU draw ms|
|---|---:|---:|---:|---:|---:|
|A · three-d|926.9 / 1,576.9|60.8 / 173.5|40.9 / 48.3|60.8 / 75.8|—|
|wgpu WebGPU|1,232.2 / 1,335.0|66.1 / 218.3|42.4 / 74.4|40.1 / 42.0|3.10 / 6.00|
|wgpu GL|1,097.7 / 2,096.8|60.2 / 60.6|33.9 / 68.8|39.8 / 40.0|16.65 / 25.90|
|auto → WebGPU|985.2 / 1,217.9|59.3 / 66.9|33.9 / 67.4|50.6 / 109.6|2.80 / 2.90|

In the 5M auto cases, one mesh / separate objects / shared instances
needed 678,559,744 / 431,620,096 / 3,473,408 UI WASM bytes and 1,016.7 /
786.9 / 63.5 ms to replace. Orbit-end queue waits were 39.1 / 60.4 /
56.5 ms. At this scale instancing removes most of the preparation work
but does not guarantee low latency. All 53 scenes had zero idle draws.

The [separate long browser-input run](evidence/interaction-webgpu.json)
on headed auto WebGPU also missed the orbit target. Three 10 s gauge
runs had p95 intervals 40.5, 42.6 and 41.1 ms, with 2 of 766 intervals
over 50 ms. The merged array gave 41.3, 41.6 and 42.5 ms, with 2 of 761
over 50 ms. Playwright delivered just 250–262 moves per run, compared
with ~600 headless; submissions tracked input count to within one frame.
This run cannot distinguish input pacing and Xvfb composition from GPU
cost. It does establish the observed shortfall. In 100 alternating model
switches, input through submission was 197.0 / 213.5 ms and dispatch
through submission 44.85 / 61.2 ms. UI / worker capacities were 2,097,152 /
11,272,192 bytes at both edits 10 and 100. All three downloads completed.

### Payload

Each entry sums `.html`, `.js` and `.wasm` under one build directory,
compressed independently at gzip level 9. These are stored byte counts;
the local timing server serves uncompressed files. The browser only requests
the CAD module on CAD routes. Bundle sums include bootstrap code even for a
viewer route. CAD includes experimental workload and STEP import bindings.

|Bundle|Bytes|Gzip bytes|With CAD, gzip MiB|
|---|---:|---:|---:|
|Historical empty shell|801,520|213,835|—|
|A · three-d|1,223,592|325,605|6.72|
|wgpu WebGPU|1,950,874|476,424|6.87|
|wgpu GL|5,631,037|1,397,238|7.75|
|wgpu dual|5,836,335|1,443,673|7.79|
|CAD worker module|24,010,729|6,725,711|—|

Dual adds 46,435 compressed bytes over GL alone and 967,249 over WebGPU
alone. Static dual deployment is reasonable for CAD given the observed
fallback coverage and M0's 20 MiB investigation threshold. A standalone
viewer with a controlled WebGPU fleet could benefit from a forced build.
If optimizing general delivery, first measure stripping the workload
bindings, then compare split loading against the complexity of probing,
module selection and retry. A second downloaded renderer was not needed here.

## Reproduce

From the repository root in `devenv shell`, with Chromium, a working
graphics driver, and Docker or Podman on the host. Quit competing builds
and games. Plug in laptops, record power mode and keep the tab visible.
Set `CHROME` to an absolute path if Chromium is outside PATH.

```sh
ENGINE=podman HEADED=1 RESULTS=out/local sh scripts/bench.sh
```

Omit `ENGINE=podman` for Docker. This installs locked npm dependencies,
builds the forced and dual bundles, A and the empty shell, builds the
verified worker, serves ephemeral loopback and writes `out/local/results.json`
and `out/local/summary.md`. Requires Python 3, Node 24, the Rust tools and
worker prerequisites in [distribution](distribution.md). For macOS the
wrapper also searches the standard Chrome application path. No Mac result
was collected here. To run just the browser portion after building:

```sh
export CHROME="$(command -v chromium)"
HEADED=1 ROUNDS=3 EDITS=10 ORBIT_MS=1500 MAX_TRIANGLES=1000000 RESULTS=out/local node scripts/bench.mjs
python3 scripts/summary05.py out/local/results.json
HEADED=1 RESULTS=out/local node scripts/interaction05.mjs
```

The default includes forced `webgpu`. If unavailable this variant will
fail explicitly. Inspect the JSON even on failure. `BUILDS=a,webgl,auto`
limits the run to the other three routes. `MAX_TRIANGLES` limits the
synthetic plate sweep, independent of the two CAD cases. Large merged
meshes require ample memory; browser termination can leave partial results.
`CHROME_ARGS` accepts additional space-delimited Chromium flags. Inspect
`runs[].cold.adapter` and each `scenes[].adapter`, especially after changing
flags. `navigator.gpu`, the build label and the graphics card installed in
the machine are insufficient to establish the actual device.

### Commands for the measured Linux host

With the same assets and `CHROME` set, default headless mode:

```sh
VK_DRIVER_FILES=/run/opengl-driver/share/vulkan/icd.d/nvidia_icd.json \
  BUILDS=a,webgl,auto MAX_TRIANGLES=5000000 RESULTS=out/rtx-final node scripts/bench.mjs
SOFTWARE=1 VK_DRIVER_FILES="$SWIFT" VK_ICD_FILENAMES="$SWIFT" \
  MAX_TRIANGLES=1000000 RESULTS=out/swift-final node scripts/bench.mjs
```

For a separate **headed Xvfb** experiment on the same host, start with
normal browser settings. The following explicit Vulkan overrides were
needed here to evaluate accelerated WebGPU. These are isolated test flags
that bypass browser safety defaults. Do not prescribe them to end users.

```sh
export VK_DRIVER_FILES=/run/opengl-driver/share/vulkan/icd.d/nvidia_icd.json
export VK_ICD_FILENAMES="$VK_DRIVER_FILES"
export HEADED=1
export CHROME_ARGS='--enable-unsafe-webgpu --enable-features=Vulkan --ignore-gpu-blocklist --use-angle=vulkan --use-vulkan=native'
RESULTS=out/rtx-gpu-final xvfb-run -a node scripts/test05.mjs
MAX_TRIANGLES=5000000 RESULTS=out/rtx-headed xvfb-run -a node scripts/bench.mjs
RESULTS=out/rtx-headed xvfb-run -a node scripts/interaction05.mjs
unset HEADED CHROME_ARGS VK_DRIVER_FILES VK_ICD_FILENAMES
```

`SWIFT` is the absolute path to the Chromium installation's
`vk_swiftshader_icd.json` on this host. `SOFTWARE=1` enables unsafe
software WebGPU/SwiftShader flags in a temporary test profile. Keep those
flags out of hardware tests and ordinary browsing. Compare ANGLE and
WebGPU separately: even with the NVIDIA ICD and Vulkan flags, one probe
reported an NVIDIA GL adapter and Google SwiftShader WebGPU.

## What the numbers mean

* Linux x86-64, Ryzen 5 5500, 32 GB RAM, Chromium 157.0.8103.78, Node
  24.22.2, Playwright 1.66.1, release builds. Shared workstation, power
  mode uncontrolled. 1280 × 800 browser viewport, DPR 1. Actual framebuffer
  sizes are in JSON. Distinct layouts, camera defaults, axis cues, line
  settings and event plumbing remain part of the end-to-end comparison.
* [Runner](../../scripts/bench.mjs): three fresh browser processes per
  build, reversing order on the middle trial. First navigation disables
  HTTP cache via CDP. Re-enable, populate once and measure the next
  navigation in the same process. This does not clear OS, shader or driver
  caches. Times to submission use the page performance origin. Cold pixel
  check uses Node time from before navigation through screenshot, PNG
  decoding and a colored-patch check. It includes automation overhead and
  bounds when rendered content was observed. Neither metric times scanout.
* The last warm page does two warm-ups and ten measured gap edits ending
  at 0.15 mm. `msIncludingInput` includes Playwright input and 150 ms
  debounce. `frame.submitted - engine.start` measures dispatch to submission.
  The worker records separate solid, tessellation, packaging, transfer,
  decode and capacity fields. [Definitions](cad-runtime.md). Downloads
  and geometry checks have their own harnesses.
* A is the retained three-d WebGL2 material and CPU highlight path with
  the current picker and historical host. Its startup and interaction
  times differ from the original M0 code. All four run the real NUC7 and
  the same 8 × 8 merged `Packet::stress()` array, 111,616 triangles.
  The latter uses the M0 home pose and no edge overlay. The single gauge
  has CAD edges on in the new lab. Only wgpu runs the plate sweep:
  one indexed square mesh, many independent 32 × 32 square patches
  (2,048 triangles each) or the same layout with shared instances.
  Counts are rounded; use the actual `triangles` column. The plates
  isolate organization costs and do not model occlusion-heavy assemblies.
* Each plate measurement follows a full replacement. `replaceIncludingInputMs`
  includes input, creation, validation, BVH, upload and initial submission.
  The upload column measures CPU work preparing and queuing buffer writes
  alone, once per size. The two CAD rows use the observed initial frame,
  which can be a resize redraw. A has no comparable upload-only counter.
  `memory.ui` and worker `capacity` count WASM linear memory bytes;
  `memory.js` is Chromium's heap estimate. Neither measures live allocations,
  peak temporary memory, process RSS or driver VRAM.
* Select five times at a patch discovered in a screenshot, alternating
  with verified background clears. Assert no repeated geometry writes.
  `pickMs` times only the scene query; zeros can be timer quantization.
  Click latency stops at submission. For three views, verify identical hits
  and take the latest of their submission times. Idle checks compare frame
  counts over 500 ms. There is no CPU utilization inference.
* The short orbit dispatches a synthetic pointer move at each browser
  animation frame for 1.5 s. Report differences of observed submission
  timestamps, plus CPU calls to draw. The latest motion may coalesce with
  another in the same frame. The lab records callbacks in the DOM, so
  telemetry, scheduling and observation can limit the measured cadence.
  `queueDrainMs` is one WebGPU residual wait on `onSubmittedWorkDone`
  after the orbit. WebGL lacks that measurement. No timestamp queries,
  per-draw GPU duration or guaranteed presentation rate. Statistics use
  medians and nearest-rank p95; with 3, 5 or 10 observations p95 is the
  maximum. Repeated frames are correlated. Never pool hardware and software.
* During development an orbit that produced no frames exposed cancellation
  starvation. Retaining a pending RAF and replacing its inputs fixed it.
  A 7 × 7 pixel search also failed on narrow gauge strips; a 3 × 3 fallback
  plus an actual hit assertion handles them. Earlier development runs
  with competing builds or different worker payloads are excluded.

See also [native GPU update isolation](rendering.md), [native and WASM
BVH samples](geometry.md), and [kernel/precision sweeps](workloads.md).
