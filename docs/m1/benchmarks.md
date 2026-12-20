# M1 benchmark results

The gauge and enclosure meet the common-edit target on this Linux host.
**The two-bay rack misses the one-second target.** Its dominant cost is
solid construction. The headed WebGPU run also misses the orbit target.
These are local observations, with no WAN transfer or physical display.

[Method and analysis scripts](benchmark-method.md) · [M0.5 baseline](../m0.5/benchmarks.md) ·
[prior workload clock investigation](workload-timing.md)

## Browser runs

Ryzen 5 5500, Linux x86-64, RTX 3060, Chromium 157.0.8103.78, Node
24.22.2. Browser binaries from the Studio and worker implementation at
`b8ca1f2`. Worktree also held evidence, documentation and rustfmt changes.
These series predate the final conditional form controls, empty visibility
message and removal of redundant rack range checks in `8babf16`.
Each run used a new Chromium process for each of four cold/warm pairs.
The last warm page performed the edits, switching, picks, drags and 24
downloads. Both suites passed all functional checks. Results include
outliers; the first WebGPU startup overlapped other local checks.

* **GL**: headless, WebGPU deliberately hidden, ANGLE Vulkan 1.4.329
  NVIDIA GeForce RTX 3060. [Raw](evidence/rtx-gl.json) · [tables](evidence/rtx-gl.md)
* **GPU**: Xvfb headed, explicit experimental Vulkan flags, actual requested
  WebGPU device `nvidia ampere`. [Raw](evidence/rtx-webgpu.json) ·
  [tables](evidence/rtx-webgpu.md). Driver flags and display pacing differ
  from GL. Avoid attributing the difference to the API alone.
* SwiftShader WebGPU was used for [functional checks](evidence/browser-swiftshader.json)
  separately. A default unqualified headless session also reported
  SwiftShader GL here. Always inspect the adapter.

Median / nearest-rank p95, milliseconds to first matching CPU submission.
This includes form handling and debounce (150 ms) on edits. Cold and warm
measurements start at navigation. Pixel checks include screenshot overhead.
For five or fewer samples p95 is simply the maximum.

|Workload|n per path|GL|GPU|
|---|---:|---:|---:|
|Gauge cold|4|776 / 1,058|966 / 1,568|
|Gauge cold pixel check|4|936 / 1,195|1,184 / 1,822|
|Gauge warm|4|645 / 682|964 / 1,079|
|Gauge clearance|12|211 / 222|218 / 240|
|NUC7 tray clearance|5|644 / 663|645 / 672|
|Paired rack switch|1|1,903|2,006|
|Dual NUC8 with four spacers, clearance|5|1,578 / 1,665|1,582 / 1,628|
|Ventilated enclosure width|5|392 / 445|378 / 380|
|Worker restart to replacement|1|915|935|

Gauge startup passes the 3 s evaluation on loopback. The cold p95 rose
from the M0.5 RTX automatic GL 721 ms; the new shell and host conditions
differ. The M0.5 100-edit GL dispatch-to-submit p95 was 61.7 ms, versus
71.0 ms here on 12 edits. The measured build used 31,210,666 bytes across
both modules, 8,577,684 bytes gzip-9. The [final local build](evidence/payload.json)
used 31,214,102 bytes, 8,577,985 bytes (8.18 MiB) gzip-9, up from 7.79 MiB.
The [tables](evidence/rtx-gl.md)
list every static file. Cold caches and compilation still matter.

### Cost of the complex scene

On GL, the repeated rack edit took a median 1,174 ms for solids, 191 ms
to tessellate, 51 ms to create packets, indexes and metadata, 1.1 ms to
encode, 0.1 ms transfer estimate, 5.2 ms decode, and 0.5 ms CPU upload.
Those are independent sample medians. Only subtract clocks within a raw
sample. The runner asserts each job's four phase deltas sum to its own
total. `Job` begins after dispatch and catalog lookup. The enclosing
request includes that lookup. A 140,372-triangle manufacturing ZIP took
2,126 ms of worker time and 2,189 ms through download (one observation).
The enclosure ZIP took 321 and 358 ms respectively.

Reducing mesh density alone cannot bring two full holder booleans under
one second. Profile the repeated flange, joint and vent tooling and cache
unchanged halves by complete validated input before changing tolerances.
Cache only if a repeat benchmark justifies the retained memory. Keep the
last valid preview during edits.

### Interaction, resources and recovery

|3 s drag|GL moves / p95 ms|GPU moves / p95 ms|
|---|---:|---:|
|Gauge|180 / 16.9|62 / 61.4|
|Tray|180 / 16.8|75 / 44.6|
|Rack with spacers|180 / 16.9|73 / 50.8|
|Enclosure|180 / 17.1|75 / 44.0|

Every observed interval series tracked the number of delivered moves.
M0.5 saw similar Xvfb pacing issues (up to 42.6 ms p95). The current
gauge tail is worse. CPU draw p95 stayed at or below 0.5 ms on both
paths. GPU queue waits, compositor and input scheduling need separate
physical-display traces. No idle draws in 500 ms checks. No geometry
uploads on verified face and part selection, orbit or edge toggles.

Mounting the extra views required 438,448 written geometry bytes and
63.6 / 525.2 ms (**GL / GPU**, one observation each). Three synchronized
face hits took 4.2 / 4.9 ms median/p95 on GL and 36.2 / 36.3 ms on GPU.
In a [separate GL run](evidence/parts.json), 20 alternating base/lid
selections through the parts list reached the last of three submissions
in 13.65 / 14.3 ms with unchanged upload counters. Isolating the base
showed 1,724 triangles; lid 2,880. One STEP/STL/3MF worker export each
took 34.5/77.4/95.3 ms for the base and 58.2/133.1/163.6 ms for the lid.
These supplemental measurements overlapped a build. Both solids are
created together; no separate base-only builder was timed.

Worker linear memory high-water capacity reached 107.56 MiB after the
larger ZIP. It stayed there for the last 15 switches on both paths;
UI capacity stayed at 7.75 MiB GL and 7.25 MiB GPU. Worker replacement
reduced capacity to 18.06 MiB after enclosure generation. These capacities
are neither live allocations nor a long-duration leak test. WebGL/Vulkan
device memory and OS RSS were not measured.

### Interactive versus manufacturing quality

[54 native observations](evidence/quality1.jsonl) cover three rotated
orders of three requested qualities for six cases. Every job built once,
then exported an STL from its retained assembly. The last column stayed
constant at all three input qualities. `Interactive` uses 0.35 mm / 0.65 rad,
`Preview` 0.10 / 0.30 and `Manufacturing` 0.025 / 0.12. All are absolute.

|Case|Interactive triangles|Preview triangles|Fine STL triangles|
|---|---:|---:|---:|
|Pair|10,416|30,832|137,012|
|Pair + spacers|11,056|32,176|140,372|
|NUC8 tray|4,362|13,732|64,606|
|Enclosure|2,276|4,604|11,212|
|Gauge|384|1,744|1,744|
|Washer|160|336|840|

With competing local builds, default pair mesh medians were 91 / 186 /
801 ms; enclosure 32 / 68 / 303 ms. Use triangle counts as the more
reliable comparison. One interactive spacer-pair solid median exceeded
the manufacturing median by over a second even though the same builder
runs. Do not select quality from that noise. Studio debounces and builds
one preview. No automatic coarse-then-refine pass is scheduled; that would
consume additional work without eliminating the dominant boolean cost.
The small legacy gauge preserves manufacturing resolution for comparison.
Exact STEP never depends on mesh quality.

## Reproduce the hardware series

Build Studio and the worker and install Node dependencies as in
[testing](testing.md). Run each series separately. The following commands
are Linux host specifics. WebGPU flags bypass browser defaults for a
local test profile only.

```sh
export CHROME="$(command -v chromium)"
export VK_DRIVER_FILES=/run/opengl-driver/share/vulkan/icd.d/nvidia_icd.json
export VK_ICD_FILENAMES="$VK_DRIVER_FILES"
export ROUNDS=4 EDITS=12 COMPLEX_EDITS=5 SWITCHES=5 ORBIT_MS=3000
NO_GPU=1 RESULTS=out/bench1-gl node scripts/bench1.mjs
NO_GPU=1 node scripts/parts1.mjs
export CHROME_ARGS='--enable-unsafe-webgpu --enable-features=Vulkan --ignore-gpu-blocklist --use-angle=vulkan --use-vulkan=native'
HEADED=1 RESULTS=out/bench1-gpu xvfb-run -a node scripts/bench1.mjs
unset CHROME_ARGS VK_DRIVER_FILES VK_ICD_FILENAMES
python3 scripts/summary1.py out/bench1-gl/results.json >out/bench1-gl/summary.md
python3 scripts/summary1.py out/bench1-gpu/results.json >out/bench1-gpu/summary.md
scripts/verified.sh cargo run --release --locked -p generators \
  --features kernel --example quality >out/quality1.jsonl
```
