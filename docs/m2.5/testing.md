# M2.5 verification and replay

The [plan](plan.md) records the starting tree, host and tools. Product
source for the measurements is `7714f45`. Later commits add probes,
reports and evidence. The [M2 evidence](../m2/evidence/) stays unchanged.
The [upstream ledger](upstream/issues.md) records the independent
consumers, pinned versions, retests and actual public submissions.

## Results

| Environment | Evidence and observations |
|---|---|
| Clean Linux source, Rust 1.100.1, worker SDK Rust 1.97.0 | [Full check](evidence/tests/check25.log) passed, including 119 Rust test executions across overlapping feature sets. [Native repeat](evidence/tests/native.log) passed 83. Both include CLI checks. [Dependency graphs](../m2/evidence/graphs.json) reproduced byte for byte. |
| Vulkan, RTX 3060 (595.112.07) and Mesa llvmpipe 26.3.1 | [Explicit offscreen tests](evidence/tests/release-vulkan.log) passed on both, including coincident geometry. The separate ignored `selection_cost` microbenchmark was outside this run. Selection was timed in the browser. |
| Chromium 157, SwiftShader WebGPU and WebGL2 | [Forms](evidence/tests/forms.json), [themes and placement](evidence/tests/slices.json), [adapters](evidence/tests/adapters.json), [Studio](evidence/tests/studio.json), [parts](evidence/tests/parts.json), [assembly](evidence/tests/assembly-swift.json), [12 lab cases](evidence/tests/lab.json) passed. Forced missing GPU, null adapter, rejected device, both renderers unavailable, loss and remount. The strict CSP case expects failure. |
| Chromium 157, RTX 3060 WebGL2 and NVIDIA Ampere WebGPU | [All 12 lab cases](evidence/tests/lab-nvidia.json) passed on Xvfb, including forced fallback to hardware WebGL2. Assembly including 20 placements passed on [WebGL2](evidence/tests/assembly-gl.json) and [WebGPU](evidence/tests/assembly-nvidia.json). Separate [matched tests](rendering.md#browser-proof) exercised real device/context loss, stale clicks and 20 changes of **both** angle and translation per path. |
| [Firefox 160.0.1](evidence/tests/compat-firefox.json) and [Playwright WebKit 27.2 (WPE)](evidence/tests/compat-webkit.json), Linux Xvfb | WebGL2 selection, pixels, editors, resize, JSON and STEP passed on enclosure and rack. Firefox reported llvmpipe or similar and warned about the deprecated debug-renderer extension. WPE masked its adapter as Apple GPU. |
| CLI vs real worker | [Seven pairs](evidence/geometry/) passed. [PrusaSlicer](evidence/tests/geometry.log) generated 99 layers for the enclosure and 13 for the mount, including extrusion for each of the two spacers. |

`check25.sh` exercised worker traps, bad messages, timeouts, an abandoned
request on restart and obsolete errors while a newer request was pending.
Invalid edits retained the last preview and blocked exports. An interrupted
download never delivered the obsolete revision. On headed NVIDIA, the
original assembly test clicked a canvas immediately after restoring a
hidden part and timed out. The test now waits for all three views to draw
the restored triangles before clicking. That test-only change passed on
NVIDIA WebGL2, NVIDIA WebGPU and SwiftShader. The controls and stale-input guard stayed
unchanged.

## Rebuild

Inside `devenv shell` at the repository root, with the [M2 prerequisites](../m2/testing.md):
Podman (or Docker), Chromium, Python, npm, SDK and OCCT downloads or
caches. Use Node 24, including for gzip measurements. The SDK lint command
fetches Clippy. For a fresh replay use a new directory and an empty
distribution. The following commands assume Chromium and the browser
drivers are on PATH; set the variables to absolute paths otherwise.

```sh
export ENGINE=podman CHROME="$(command -v chromium)"
export OCCT_CACHE="$PWD/target/occt-cache"
export CARGO_BUILD_JOBS=4
mkdir -p out
mkdir out/m25-release
git archive HEAD | tar -xf - -C out/m25-release
(
  cd out/m25-release
  SOFTWARE=1 sh scripts/check25.sh >out-check.log 2>&1
  cmp out/graphs.json docs/m2/evidence/graphs.json
)
npm ci
sh scripts/baseline25.sh
```

The recorded replay used fresh archives and fresh `dist` directories,
copied `target/worker`, the checkout's existing absolute `CARGO_TARGET_DIR`
and OCCT cache, then touched files under `crates` to force project
recompilation. These are clean **source** builds; build times include
dependency reuse. We supplied the two local M0 gauge STLs separately
after verifying their checksums. Without those private fixtures, the
runner still executes the synthetic preview integration tests and lints
the library, skipping legacy unit tests and the picking example. The SDK
pins its own Rust compiler and legacy exceptions. npm warned about
`@parcel/watcher` install script approval. No approval or lock change.

The [runner](../../scripts/check25.sh) includes the M2 and M1 checks:
formatting, native tests and strict Clippy, CLI, web Clippy, release
Forms, Studio and three renderer choices, SDK build and lint, actual
worker exports, automatic routes, stale response and failure recovery,
component slices, parts, placement and CLI round trip. It adds renderer
and preview tests, per-backend linting, the CSP/IME checks, nested
`/parts/` routing and the lab tests. `graphs2.py` checks normal and build
dependency isolation on each target: Forms excludes CAD and GPU; CLI and
worker exclude the UI; Studio excludes the CAD kernel. Some tests occur
in multiple feature graphs.

Do not overlap archive builds in one `CARGO_TARGET_DIR`. An intermediate
`8233176` test job picked up an earlier `preview` artifact and failed to
find `encode_legacy_packet`. That run is excluded. We forced recompilation
from the final tree, repeated native tests and Clippy, and compared the
release modules with independent bindgen invocations. The production Studio
profile has its own Cargo fingerprints. A new empty target per checkout
avoids stale artifacts.

To check the names-only change after the release build, use the same
Cargo target used by that build. The worker always uses the SDK target:

```sh
(
  cd out/m25-release
  for app in studio forms; do
    wasm-bindgen --target web --out-dir "out/named/$app" \
      "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/$app.wasm"
  done
  wasm-bindgen --target web --out-dir out/named/cad \
    target/worker/target/wasm32-unknown-unknown/release/cad_worker.wasm
  node scripts/strip25.mjs out/named dist studio/studio forms/forms
  node scripts/strip25.mjs out/named dist cad/cad_worker
)
```

## Geometry, browsers and adapters

Use the [geometry environment](../m2/geometry.md) with `PYTHON` pointing
to Python with OCP 8.0.1.1 and lib3mf 2.5.0, plus `prusa-slicer` 2.9.7
on PATH. `geometry25.sh` consumes the **fresh downloads** from `check25`
and the assembly test, including the placement edit that left the worker
warm. This replay used the WebGL2 assembly downloads. Run before
overwriting those downloads. If a custom Cargo target was used, pass its
absolute path to the native replay too.

```sh
(
  cd out/m25-release
  NO_GPU=1 RESULTS=out/assembly-gl node scripts/assembly2.mjs
  ASSEMBLY=out/assembly-gl RESULTS=out/geometry25 sh scripts/geometry25.sh
  export FIREFOX="$(command -v firefox)" GECKODRIVER="$(command -v geckodriver)"
  # WEBKIT points to the Playwright WPE pw_run.sh if outside its normal installation.
  xvfb-run -a -s '-screen 0 1600x1100x24' node scripts/compat1.mjs
)
```

The seven native/browser pairs are rack, enclosure, flat washer, NUC7
and NUC8 gauges, example mount and renamed, rotated, translated mount.
The [independent readers](../../scripts/verify1.py) and [slicer checks](../../scripts/geometry2.sh)
cover design and part identity, transformations, geometry, print placement,
repeated quantities, references and manufacturing tessellation. Display
visibility is transient; removing a reference from delivered geometry
has a different contract. The five historical reports must match M1
after dropping ZIP hashes. The mount edit must preserve per-part and
plate results while changing assembly pose. The two smoke slices examine
manifold objects, expected facet counts, layers and labeled extrusion
moves. They do not qualify a printer or guarantee fit.

### Matched runs

Run serially on a quiet host. `NO_GPU=1` hides WebGPU from the page to
exercise WebGL2; inspect actual adapter fields. `SOFTWARE=1` supplies
SwiftShader test flags. The headed NVIDIA command below is specific to
this Linux host, on a virtual display. Use the actual installed ICDs
and an isolated test browser. See [measurements](benchmarks.md) and
[retention details](rendering.md).

```sh
base=out/m25-base/dist
new=out/m25-release/dist
d=out/measure25
export VK_DRIVER_FILES=/run/opengl-driver/share/vulkan/icd.d/nvidia_icd.json
export VK_ICD_FILENAMES="$VK_DRIVER_FILES"
RESULTS="$d" sh scripts/measure25.sh "$base" "$new"
flags='--hide-scrollbars --enable-unsafe-webgpu --enable-features=Vulkan --ignore-gpu-blocklist --use-angle=vulkan --use-vulkan=native'
HEADED=1 CHROME_ARGS="$flags" xvfb-run -a -s '-screen 0 1600x1100x24' \
  node scripts/retention25.mjs "$base" "$new" >"$d/webgpu.json"
(
  cd out/m25-release
  HEADED=1 CHROME_ARGS="$flags" RESULTS=out/assembly-nvidia \
    xvfb-run -a -s '-screen 0 1600x1100x24' node scripts/assembly2.mjs
  HEADED=1 CHROME_ARGS="$flags" RESULTS=out/lab-nvidia \
    xvfb-run -a -s '-screen 0 1600x1100x24' node scripts/test05.mjs
)
unset VK_DRIVER_FILES VK_ICD_FILENAMES
SOFTWARE=1 node scripts/retention25.mjs "$base" "$new" >"$d/swiftshader.json"
python3 scripts/summary25.py "$d" >"$d/counters.md"
```

`SMOKE=1` works on the route, retention and paired JS runners for diagnosis. Full comparisons
require 20 cycles. `SHOTS=out/shots` saves diagnostic PNGs locally. Use
the [rendering commands](rendering.md#rust-checks) for offscreen Vulkan.
The [size matrix](attribution.md#reproduce), [release experiments](bundle.md)
and [native CAD profiling](cache.md#what-ran) have independent replays.

### Physical display / Safari

On the target machine with Node dependencies and the built `dist/` tree:

```sh
node scripts/display25.mjs dist
```

Open the printed loopback URL in Safari or the browser under test and
keep it visible. The page drives 20 real worker edits through synthetic
input events, checks accepted poses and zero solid builds and immutable
uploads in all views, and prints browser, adapter, raw frames and median/p95
from Apply to last CPU submission. Stop with Ctrl+C. This runner was
exercised in Linux Chromium. **Physical display pacing and Safari/Metal
remain unverified.** WPE's Safari-like user agent and masked GPU string
do not establish either. CPU submission and compositor screenshots cannot
measure end-to-end physical display latency.

## Form integration

* **Dioform.** Keep `use_number_with` and spelling state for typed placement.
  A successful parse can discard a dot or trailing zero before the next
  character. The local grammar also treats `-` and `1.` as incomplete.
  Use the dirty-or-parse-error predicate, `can_submit` and `begin_submission`
  for their distinct purposes. Retire the spelling state when the supported
  hook preserves text through typing, focus exit, cancel and replacement.
  Keep the parse guard while an unchanged typed value can have a blocked edit.
* **Schemaform.** `draft` reads the presentation revision, canonical value,
  then each blocked node's current path and edit buffer. Retain the shared
  semantic validator, conditional enablement, binary64 normalization,
  application-specific optional-object mapping and dynamic path handling.
  Remove them individually only when a released adapter supplies equivalent
  state, preserves array identity on moves, and distinguishes missing,
  explicit null, empty and populated objects. Remove markup-specific CSS
  when the group has a supported renderer. Keep the fractional `Number`
  decoder until the unified feature graph passes both preview and artifact
  durations. The [standalone repros](upstream/schemaform.md) explain why.
* **Controls.** An external pose change clears the standard view. Keeping
  the value between arrow presses lets classic selects reach Front.
  `ReadSignal::from` avoids a redundant signal for a placeholder. The
  tests exercise both native picker styles, repeated commands, focus,
  draft replacement, list identity, undo/redo, validation, themes and
  narrow layouts. Composing arrow keys no longer step the number.
  The IME probe uses a composing key event and Chromium CDP composition
  with non-Latin text. Platform IMEs outside Chromium remain untested.

## Content Security Policy

[`adapters25.mjs`](../../scripts/adapters25.mjs) hashes each inline module
bootstrap, allows same-origin assets and workers, inline styles and
`wasm-unsafe-eval`. Forms still fails with a `script-src` evaluation
violation. Adding JavaScript `'unsafe-eval'` allows both applications;
the relaxed test goes offline **after initialization**, edits a placement
and exports it. This does not provide offline reload or installation.

The Dioxus Web eval bridge is present in the shipped snippets. Schemaform
uses document evaluation for DOM interaction and the kit uses it for
indeterminate checkboxes. Bootstrap hashes alone cannot authorize dynamic
JavaScript. Treat this as a deployment limitation. For a strict environment,
move DOM operations to audited static JS bindings or `web-sys` via supported
adapter/provider hooks, externalize or hash bootstrap code, and re-run
focus, IME, array and nullable checkbox tests under enforcement. Do not
silently loosen an existing production CSP.
