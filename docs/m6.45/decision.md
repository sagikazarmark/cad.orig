# M6.45 decision · 23 December 2026

**Hold release.** Suitable for the owner's isolated, opt-in evaluation.
Keep Classic and the current storage defaults. The round interaction gate
and tested geometry passed. Motion exceeded 33 ms in multiple conditions.
There is no attended trial or physical presentation measurement. The early
heap increase deserves continued observation. Keep M6.5 closed.

[Frozen plan](plan.md) · [Walkthrough](guide.md) · [Lab results](laboratory.md)
· [Reader change](holes.md) · [Participant card](study.md) · [Defects](upstream/issues.md)

## Run locally

The ignored `out/m6.45` on the test host contains the matching `cad`,
`dist`, standalone `compare` site and curated `evidence`. Use a fresh
profile. Run one of these commands per terminal from the checkout:

```sh
devenv shell -- python3 -m http.server 8786 --bind 127.0.0.1 --directory out/m6.45/dist
devenv shell -- python3 -m http.server 8787 --bind 127.0.0.1 --directory out/m6.45/compare
```

Open `http://127.0.0.1:8786/studio/?parts&new` or
`http://127.0.0.1:8787/` → Compare. Keep backups private. The second site
uses synthetic indexed meshes without CAD. No distribution or fabrication
clearance. Earlier builds and browser profiles remain separate.

## 1. Baseline and compatibility

Started at `72d43a6`. Replayed the archived M6.4 ZIP with clean extraction
and geometry and ran `just solid-summary project-summary m5-summary
m55-summary follow-summary summary editor-summary`. These historical
receipts differ from the live control. On the [plan host](plan.md) the
fresh locked M6.4 Studio wasm SHA-256 matched the archived executable
receipt (`b9553533…`). Fresh blank controls and the matched, instrumented
baseline ran separately. The investigation used a disposable source copy,
no inherited browser data. CLI and worker used the existing verified OCCT
paths and pinned Podman image. Only the missing Clippy component needed
an online worker setup. No Dagger, dependency upgrades or workspace moves.

Executable source through `04b80d6`. Additional unit checks and recipes
through `025ef0b`, browser and reader tooling through `5a364ce`. Release
file hashes on this machine:

```
8c8a7d4d3f8b2ad30e03c02d33e9bace57146a8916de8fe8269640b9f1c69791  cad
cf14ad5606bc8c9717e2b2c39e0b723b2ec0b310ca711cade19dd6c5dcd7e96f  dist/cad/cad_worker_bg.wasm
9f1daf1406d21546898bf807a41c2127ca5ac32eea5fac0e3d6766467fa52ded  dist/studio/studio_bg.wasm
```

The sole additional solid-part case is `surface_hole`. A variable included
angle requires tangent, and blind depth needs a checked reference interval.
No inferred face references. Creation requires acknowledgement. Removing
this case recovers the M6.4 golden schema; the previous additive check
recovers M6.1. The M6.4 CLI validated the new ordinary thick plate and
refused both the sink and square with `value.type` at `/history/1/op`.
There is no down-conversion. Keep a compatible copy before using this tool.
Assembly v2, project storage, worker envelope and export formats are
unchanged. The Rust host owns drafts and appearance; browser JS is test
instrumentation. Existing Dioform/Schemaform ownership stays in place.

## 2. Inspection

Both wgpu implementations interpolate transformed normals, normalize in
the fragment shader, and use world or camera lighting. Perspective uses
the eye point, orthographic a constant view direction. Ambient, key,
fill, rim and specular intensity are adjustable. Highlights roll off
above 0.8. Selection, lines and projected ground use unlit colours.
Classic retains the old vertex lighting. Studio, Matte, Technical and
Satin use linear lighting with sRGB encoding on non-sRGB targets. The
legacy gamma difference remains visible. In DPR2 software WebGL2 vs
WebGPU slot crops, mean absolute RGB differences (0–255) were 60.166
for Classic, 0.031 Studio, 0.035 High, 0.024 mapped, 0.006 Top and
0.008 perspective. These are whole-crop diagnostics including background.

High prioritizes supported 4× colour/depth resolve while reducing
resolution. Fast requests 65% DPR, Balanced native, High 125%. Reserve
twice the current estimate for resizing, divided equally among mounted
views. One sample costs 8 bytes/pixel, four cost 36 including resolve.
Bounds include the device limit, 4096 per side, 4 Mpx without AA request
or 6 Mpx with it, and the 128–512 MiB shared setting. A missing resolve
capability reports one sample. Equal shares can leave capacity unused.
This estimate excludes mesh buffers, driver padding, browser surfaces,
extra in-flight frames and other tabs. It is not a VRAM guarantee.

| High, 1200×800 CSS, slot plate | M6.4 | M6.45, 320 MiB | M6.45, 512 MiB |
|---|---|---|---|
| DPR 1 | 1500×1000 4× | 1500×1000 4× | 1500×1000 4× |
| DPR 1.5 | 2250×1500 1× | 2250×1500 4× | 2250×1500 4× |
| DPR 2 | 2449×1633 1× | 2643×1762 4× | 3000×2000 4× |

`matching-legacy` and `stress/{gl,gpu}` use the same 1596 triangles;
`baseline-retina` is the round 1564-triangle control. Compare native,
native-aa, reduced-aa, supersample, high, maximum, satin and directional
PNGs. Reduced AA smooths boundaries but loses detail at 1200×800;
supersampling alone hits 2449×1632. Even with AA the circular silhouettes
show tessellation. Fine gives 3836 triangles on the round control.
At maximum DPR2 the mapped single target estimate is 220194304 bytes.
All three mounted views together stayed within the doubled estimate at
512 MiB. Compare `accelerated/stress` for the NVIDIA backend. Top,
perspective and smooth captures were taken with the key shadow enabled.
No modeling jobs were submitted during display changes. Storage is
explicit, bounded and validated. Legacy reset removes it; clipping,
experimental shadows and meter state are session-only.

The optional key pass fits one 1024² depth texture to visible geometry,
4 MiB/view. It uses depth bias, filtered comparison and partial visibility
in shadow. It replaces the ground projection; clipping disables the map.
Small features still risk bias and shimmer. The simulated ground is a
flat projection. **AO deferred**: no implemented or measured AO pass.
A depth/normal prepass plus a half-resolution occlusion filter would need
extra targets, edge-aware reconstruction, MSAA depth handling and checks
for halos at thin slots and clipped edges on both backends. At 6 Mpx an
additional full-size RGBA8 normal buffer alone adds 24 MB per generation.
The motion gate already fails. Keep shadows experimental. The standalone
demo compares stepped rings, thin diagonal geometry and instances with
linked cameras. Legacy pairs match after masking changing telemetry;
light, AA, scale, High and key shadows produce distinct crops. Three-d
retains its own renderer.

### Motion gate

Chromium 157.0.8103.78 headless. Median/nearest-rank p95 **CPU submission
intervals in ms** from frame attributes after idle, 179 intervals for
pan/orbit and 119 for wheel. This includes input scheduling and browser
load. Wheel automation is paced near 33.3 ms even on baseline. Main active
canvas only; two untouched auxiliary views reported zero new submissions.
Stable counters at idle; meter returned to Idle. Some runs overlapped
builds and stress work. Do not assign causal cost from those pairs.

| Build, backend, layout | Pan | Wheel | Orbit | Orbit + meter |
|---|---:|---:|---:|---:|
| M6.4 GL software, one | 16.8/31.1 | 33.3/35.2 | 16.7/17.1 | 16.7/16.9 |
| M6.45 GL software, one | 16.7/22.2 | 33.3/33.8 | 16.7/18.9 | 16.8/33.2 |
| M6.4 WebGPU software, one | 16.7/17.1 | 33.3/34.0 | 16.7/17.8 | 16.7/17.2 |
| M6.45 WebGPU software, one | 16.7/21.6 | 33.4/38.1 | 17.0/34.2 | 29.3/72.7 |
| M6.4 NVIDIA, one | 17.0/34.4 | 33.3/37.6 | 16.7/30.0 | 16.7/18.6 |
| M6.45 NVIDIA, one | 16.8/21.3 | 33.3/36.2 | 16.7/19.6 | 16.7/20.3 |
| M6.45 NVIDIA, three | 16.7/19.7 | 33.3/36.2 | 16.9/33.2 | 16.9/35.2 |
| NVIDIA High + map, one | 28.9/40.1 | 33.3/36.2 | 16.7/18.1 | 16.7/17.6 |
| M6.4 NVIDIA High DPR2, one | 16.7/17.0 | 33.3/33.5 | 16.7/16.8 | 16.7/16.8 |
| Final NVIDIA High DPR2, one | 16.7/16.9 | 33.3/33.6 | 16.7/16.8 | 16.7/16.8 |
| Final NVIDIA High DPR2, three | 16.7/16.8 | 33.3/33.7 | 16.7/16.8 | 16.7/16.8 |

`original` and `after` are round Classic on SwiftShader, `accelerated`
is NVIDIA WebGPU. The single Classic canvas was 704×605. Matched Classic
and static stress runs used renderer revision `324f449`. High + map and
`retina-motion` used the final editor, slots and budget 320. Replaying
the ZIP prints every trace. Browser adapter reported NVIDIA Ampere;
native Vulkan identified RTX 3060, driver 595.112.07. No display server
was attached. Physical display latency, GPU execution time, WebKit/Metal
and broad device behaviour remain unverified. Firefox 160.0.1 accepted
7500 mm³ at r2, but returned no frame with WebGL unavailable.

## 3. Interaction gate

1440×960, 100%, blank → thickness, fixed names and formulas. No imported
design, fixture mutation, command injection or hidden defaults. Each
named expression has two visible fields in the table. Eight additions
share one checked batch and Undo. Pitch, offset, width and height still
have separate Apply actions. The original route remains available.

| Live run | Clicks (export) | Input / focus | Scroll / px | Accepted | ms |
|---|---:|---:|---:|---:|---:|
| M6.4 instrumented `measured` | 80 (45) | 110 / 141 | 19 / 2689 | 15 | 10328 |
| First table `quick` | 45 (24) | 74 / 93 | 4 / 593 | 8 | 7085 |
| Final `round` | 45 (24) | 74 / 94 | 4 / 593 | 8 | 11173 |
| Final `rerun`, slots + undo/redo | 60 (33) | 96 / 121 | 4 / 593 | 11 | 10547 |
| Final `context`, same slot window | 60 (33) | 96 / 119 | 4 / 593 | 11 | 20895 |

The original uninstrumented `before` was 80/110/20, `old` slots 95/132/30
(click/input/scroll); archived M6.4 slots 95/132/29. The final round beat
both goals. Fourteen fewer Add/Apply clicks and 21 fewer verification
downloads explain the 35-click delta. Excluding downloads: 35→21; removing
target/format input events: 50→42. `events.json` contains the timed trace.
`fill` and `selectOption` dispatch input without typing: zero keydowns.
Clicks alone miss selector changes. No captured command errors. Fit,
downloads and screenshot waits are included. The table removed repeated
drafts; sticky actions, search and dependency jumps followed. We measured
no further click reduction and no reliable wall-clock speedup.

`context/adapter/tour.json` also spans responsive light/dark captures,
projects, backups, Arrange, assembly duplication, the fork, reopen and
exports. Total 99 clicks (42 geometry downloads plus one arranged plate),
108 inputs, 105 changes, 161 focus events, six scrolls / 593 px. File
dialogs and navigation are automated. The same geometry was separately
imported into the high-DPI test, so this total excludes the inspection
matrix. [Other designs](laboratory.md) still require substantial scrolling.
The keyboard control exercised `/`, Tab, Enter, Escape and history filtering;
earlier wide and narrow tours include the keyboard and pointer cases.
There was no participant. Use the voluntary [study sheet](study.md).

## 4. Authority, recovery and retention

An assembly proposal records document authority, epoch and original source.
Scope is explicit. An independent fork needs multiple occurrences and
allocates a distinct definition in the candidate only. Local formula and
subtraction suppression edits go through the checked solid Session.
Resolve all bindings and check the enclosing project before world display
and again guard authority and project size at confirmation. Commit one
assembly replacement. Structural edits still require extraction and
replacement. Context preview subdues other definitions. Shared edits show
every affected occurrence. The selected occurrence's world pose is kept.
The worker's ordinary committed build remains authoritative.

| Injection or control | Observation |
|---|---|
| Reduce patterned count with bound child | Shared and fork refused missing anchor. Cancel preserved configuration. Valid width moved child to (85,30,−1); Undo restored source. |
| Delayed display, Escape, synthetic trap | Confirm and export unavailable. Late reply ignored. No committed job until confirmation; one revision on confirm. Fixed lost focus when Preview replaced the button. |
| Delayed draft, invalid syntax, repaired input | Temporary views cleared, newest bounds won; display driver cannot request exports. |
| Stored assembly plan, confirm, undo | Both required review, stale plate export blocked even after Undo. |
| Two tabs confirming different widths | Conflict, explicit Save as copy. Winner 110462.126849, copy 108122.126849 mm³. |
| Aborted save, late ack, withheld preview, delayed artifact, project switch | Recovery backup and retry; real watchdog restart; no draft downloads. Conflict and switch volumes 500 and 700. |
| Storage restart and limits | Four processes, no-debug read, preserved plan, IME repair, ninth document refused. Project-size guard added. Exact 9 MiB in-context boundary not stress-tested. |
| Appearance reload, invalid preference, quota | Opt-in round trip, reset, invalid data ignored, session-only failure notice. |
| Injected WebGPU OOM event, device destroy, GL loss | Visible error; reload with fresh canvas recovered. No real memory exhaustion or automatic lower-quality retry tested. |

`checks/faults`, `conflict`, `recovery`, `context-check`, `rerun` and
the blank studies ran on final release. Earlier plate/window/keyboard,
restart and Firefox checks used development candidates. M6.1 corpus:
24 valid native and worker outputs, 26 diagnostic cases, 480/240 warm
jobs. Assembly regression included v1 open, chain motion, rotated offsets,
detach and rejected-drag undo. Strict CSP still blocks eval in the
existing stack. The compatible control passed forms, IME and focus.

`gate-bench.json` (`1258054`, before the focus change) uses two warmups
and 20 pairs. Plate input 15.45/29.2 ms, Apply to frame 83.5/126.1,
local save 200.05/216.5; 32-feature fixture 32.8/43.4, 66.85/85.9,
197.85/207.1. Cold eligible 956 ms, one sample. Ten rapid applies
produced nine jobs with correct final volume. Final duplicate and undo
97.5/111.2 and 96.6/113.9 ms, 20 each, zero solid rebuilds.

**Stress failure and fix.** The original per-preview worker design timed
out twice per scenario. The last complete 100-cycle samples were 600/600
preview and 400/300 assembly. Preserved `preview`, `assembly` and
`*-repeat` partial logs. A document now owns one lazy display worker and
a separate committed worker. Clearing a draft drops the displayed scene,
invalidates the revision and keeps display-only status. Matching requires
source, mesh quality and current accepted revision. The allocator build
at `1258054` inherited the earlier candidate CSS and matching CAD worker;
the later focus-only change is outside the retention sample.

20 warmup cycles, then invalid edits, rapid replacements, preview, early
cancel, every fifth commit plus Undo, shared/fork in alternation. Same
source checked after restoration. At 1000 cycles, live Rust bytes
1185766→1185847 and 2797504→2797648. Live allocations stayed 19154 /
39728, resident mesh bytes 3312 / 119504, DOM nodes 1356 / 1690,
listeners 60 / 62. Two workers created and live in each; no pending
display or committed work at checkpoints. Committed/display capacities
8781824/8781824 and 13303808/12976128 bytes. Targets 2056400 / 2157280.

Post-GC JS grew **4.38% / 3.81%** from cycle 0 to 1000. Independent
1500-cycle repeats showed the steepest growth early. From 500 to 1500
preview grew 4025248→4037892 (+0.31%), assembly 4130844→4142672
(+0.29%). The late drift is smaller; the source of the retained bytes
was not isolated. Embedder heap fluctuated. These counters do not cover
all browser/driver allocations. Keep a retention hold for broader use.

## Reproduction and rollback

Use an isolated clean checkout with locked Node dependencies, devenv,
Podman, browser executables and the reader environment described in the
[archive receipt](archive.md). Choose an empty output directory. Commands
below run inside `devenv shell`; `CHROME`, `FIREFOX`, `PYTHON` and
`ENGINE=podman` select the local tools. Run the baseline separately
at the starting revision. `studio-build` writes that checkout's `dist`.

```sh
just studio-contract studio-build
scripts/verified.sh cargo test --locked --release -p generators --features kernel
scripts/verified.sh cargo test --locked --release -p cad-cli
scripts/verified.sh cargo clippy --locked --release -p generators --features kernel -p cad-cli -- -D warnings
ACTION=clippy sh scripts/worker.sh
just solid-replay controls solid-native controls solid-worker controls solid-readers controls
sh scripts/ui.sh forms
NO_GPU=1 node scripts/adapters25.mjs dist
just studio-journey run studio-rack run studio-inspect run studio-cycles run
node scripts/measure62.mjs run/gate-bench.json bench controls/designs/long.json
RESULTS=run/regression NO_GPU=1 node scripts/assembly3.mjs dist
```

Native Vulkan additionally needs the loader on the library path and the
correct ICD. Both ignored pixel/selection tests passed with `cargo test
--locked --release -p view-wgpu --features wgpu/vulkan -- --ignored`.
Verified kernel tests 70, CLI 4, scheduler 16, generators without kernel
50, preview geometry 14, viewport 4 and regular renderer 7. Staged
workspace: `just fmt test clippy independence test-features demo-build`,
then `CROPS=... node tests/browser.mjs` with Playwright and `CHROME`.
Staged tests use that workspace's standard test profile; demo is release.

For matched high-DPI motion use `RETINA=1 HIGH=1 GESTURES=1 WEBGPU=1
DIST=dist node scripts/view625.mjs DIR run/context/adapter/slots.json`
with each build and the same harness. The isolated NVIDIA browser test
used `CHROME_ARGS='--enable-unsafe-webgpu --enable-features=Vulkan
--use-angle=vulkan --ignore-gpu-blocklist'`; do not reuse that browser
for ordinary browsing. Verify the adapter in the trace. `SHADOW=1` adds
the mapped pass on the new build. For the matched interaction baseline
use `DIST=OLD just studio-adapter measured` without TABLE. The archived
ZIP combines separate runs including failed controls; a fresh run has
different timings, UUIDs and file metadata.

Rollback: reset display preferences, cancel proposals, save private backups
and close the test origin. Use matched M6.4 assets on a fresh origin
with compatible copies only. Preserve newer backups and installed data.
Keep [distribution](../m1/distribution.md) on hold. No public filing,
publication, deployment or manufacturing action.
