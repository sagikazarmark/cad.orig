# Compatibility and verification

Linux x86-64, 2026-12-20. The checked-in files are private research evidence.
Browser names refer to these installations only. A successful build establishes
neither GPU availability nor a working graphics driver.

|Target|Observed execution|Coverage|
|---|---|---|
|Chromium 157.0.8103.78, headless Linux, default graphics|ANGLE NVIDIA GeForce RTX 3060, WebGL2; automatic fell back to GL|A, forced GL and automatic [hardware measurements](benchmarks.md); WebGPU returned no adapter|
|Chromium 157 with Vulkan flags, headed Xvfb|WebGPU reported NVIDIA Ampere; GL reported NVIDIA GeForce RTX 3060|[Six probes](evidence/probe.jsonl), [12 cases](evidence/browser-rtx.json), [live GPU selection](evidence/gauge-rtx.png).|
|Same browser with software flags and matching Vulkan ICD|ANGLE SwiftShader WebGL2 and Google SwiftShader WebGPU|[Ten cases](evidence/browser.json), [worker and GL recovery](evidence/recovery.log), [matched measurements](benchmarks.md)|
|Firefox 160.0.1, Xvfb|WebGL2 “llvmpipe, or similar”; `navigator.gpu` absent|[Forced GL and automatic live CAD](evidence/firefox.json), [screenshot](evidence/firefox.png). Forced WebGPU reported unavailable while CAD became ready.|
|Playwright WebKit WPE 27.2, Xvfb|WebGL2; “Apple GPU” is a masked string on Linux, acceleration unknown|[Live GL and automatic](evidence/webkit.json), [screenshot](evidence/webkit.png). Forced WebGPU produced the expected unavailable assertion in the probe. This is separate from Safari.|
|Dioxus Native 0.7.10 / Vulkan / Xvfb|Mesa llvmpipe at 1× and 1.5×; NVIDIA RTX 3060 at 1×|[Two-view interaction, resize, idle, model changes](native.md); [offscreen readback](rendering.md) on both drivers|
|CLI / worker|x86-64 Linux and Chromium WASM|Both gauges, coupon and [workloads](workloads.md). OCP checks use another OCCT build plus analytic dimensions.|
|Original Dioxus Web A/B|Chromium|[Delayed startup, live remount and fixed mode](evidence/m0-startup.log), [recovery](evidence/m0-recovery.log). A keeps three-d; B uses the new pipeline.|
|Desktop WebView|Linux release Clippy|Existing M0 path retained; no new interactive WebView result.|
|Other targets|Unverified|macOS, Metal, Safari, Windows, mobile, Wayland, real multi-monitor migration, low-power integrated GPU, default-settings hardware WebGPU. Darwin archive checks are independent of running on Darwin.|

Chromium software tests hide `navigator.gpu` or substitute a null adapter
in separate pages. Forced GL and both fallback cases show actual pixels.
An [extended 12-case run in the isolated tree](evidence/archive-browser.json)
also rejected `requestDevice` after adapter acquisition and observed a GL
draw, then denied both APIs and verified the visible error and enabled STEP
control. The rejected-device diagnostic can include a long JS stack.
The WebGPU-only build still downloaded both models in three formats with
WebGPU hidden. The GPU loss tests deliberately destroy the device or lose
the GL context. The worker tests inject a transport event, malformed reply
and trap **message**, drop a request for the real 15 s timeout, and change a
delayed request to `NaN` for a real model rejection. They do not crash a
browser, provoke a real WASM trap, force GPU OOM or simulate a driver reset.

The first headed run passed nine of ten cases. A fallback click had updated
the selection readout but the test sampled frame two, which could already
have been submitted on resize. The harness now waits for a submission with
the hit, then checks the pick timing and highlight pixels. All twelve
extended cases passed on NVIDIA, including fallback after device rejection,
local file input, downloads and real WebGPU destruction/remount. The same
suite passed in the isolated software build with the optional STL skipped.

The two browser output directories always use `out/auto05` and
`out/webgpu05` relative to the checkout; `RESULTS` redirects JSON and
screenshots only. The final [independent checks](evidence/geometry.json)
include both the headed hardware checkout and the isolated software tree.

## Reproduce

Start at the workspace root with [prerequisites](../../README.md) and
[verified provisioning](distribution.md). Keep the original private handoff
local for the reference tests. The browser test skips STL file input in a
source-only tree. Kernel-free checks and the browser builds do not need it.

```sh
cargo fmt --all --check
cargo test --locked --release -p cad-runtime
scripts/verified.sh cargo test --locked --release -p preview -p model -p cad-cli -p cad-runtime --features cad-runtime/native
scripts/verified.sh cargo clippy --locked --release -p preview -p model -p cad-cli -p cad-runtime --features cad-runtime/native --all-targets -- -D warnings
for f in webgpu webgl webgpu,webgl; do
  cargo clippy --locked --release --target wasm32-unknown-unknown -p lab --no-default-features --features "$f" -- -D warnings
done
for f in a b ''; do
  cargo clippy --locked --release --target wasm32-unknown-unknown -p demo --features "$f" -- -D warnings
done
ACTION=clippy sh scripts/worker.sh
mkdir -p out
python3 scripts/inventory.py >out/licenses.tsv
sh scripts/ui.sh auto webgpu webgl a b shell
sh scripts/worker.sh
npm ci
export CHROME="$(command -v chromium)"
```

The [test extract](evidence/units.log) covers 15 preview, 8 model and
10 native-feature scheduler tests. The default 9 scheduler tests are a
subset. CLI generation/inspection is a separate executable check. See
[renderer](rendering.md) for the four opt-in suite tests including GPU
readback, [Native](native.md) for one live test and the Xvfb script, and
[workloads](workloads.md) for the two independent sweeps.

For matched Linux software checks set `SWIFT` to the installed Chromium
`vk_swiftshader_icd.json` absolute path. These test flags are for a local
test profile only. The suite expects a functioning WebGPU implementation.
Run `scripts/bench.sh` with normal browser settings for hardware data.

```sh
SOFTWARE=1 VK_DRIVER_FILES="$SWIFT" VK_ICD_FILENAMES="$SWIFT" node scripts/test05.mjs
SOFTWARE=1 VK_DRIVER_FILES="$SWIFT" VK_ICD_FILENAMES="$SWIFT" node scripts/recovery05.mjs
scripts/verified.sh cargo build --locked --release -p cad-cli
target/release/cad-cli generate --model nuc7 --gap-mm 0.30 --out out/nuc7
target/release/cad-cli generate --model nuc8 --gap-mm 0.30 --out out/nuc8
target/release/cad-cli inspect out/nuc7/gauge.step --json
python3.13 -m venv out/check05
out/check05/bin/pip install cadquery-ocp-novtk==8.0.1.1.0
out/check05/bin/python scripts/verify.py auto05 webgpu05
```

[Independent geometry output](evidence/geometry.json) also includes the
isolated CLI pair. STEP checks include one valid solid, hole centres and
radii, rails, bounding box and volume. STL checks include edge orientation,
signed volume and bounds. GLB checks cover the container and transformed
position bounds. This leaves broader glTF conformance, manufacturing
tolerances, physical fit and material strength untested.

For other browsers use the [README server](../../README.md) on 8785, run
`xvfb-run -a geckodriver --port 4485` in its own terminal, then:

```sh
FIREFOX="$(command -v firefox)" python3 scripts/firefox05.py
xvfb-run -a node scripts/webkit05.mjs
URL=http://127.0.0.1:8785 VK_DRIVER_FILES="$SWIFT" VK_ICD_FILENAMES="$SWIFT" node scripts/browser.mjs startup
URL=http://127.0.0.1:8785 node scripts/recovery.mjs
```

Use the Playwright WebKit binary or set `WEBKIT` to its launcher. The
Firefox and WebKit scripts are diagnostic probes: inspect JSON and images,
including the forced WebGPU error, rather than relying on process exit.
These probes cover live startup, with less interaction coverage than Chromium.

## Source isolation

An archive of `f79d241` in an empty directory built all six bundles,
the verified CLI and the worker with rootless Podman; `npm ci` installed
three packages. Both CLI generations and STEP inspection passed.
[Build extract](evidence/archive.log). Used `devenv shell` from the parent
checkout, independent target directories and npm install, existing host
registry and image caches. This checks source completeness with a working
toolchain; it is neither an air-gapped nor bit-identical rebuild.

Applied a tracked archive of `acffe76` to the same isolated source directory
for the additional benchmark UI. Ran `sh scripts/bench.sh` with Podman,
SwiftShader, `BUILDS=auto EDITS=1 ROUNDS=1 ORBIT_MS=700 MAX_TRIANGLES=2000`,
then `node scripts/test05.mjs` against its dist. The five-scene benchmark
smoke and all ten then-current browser cases passed without the private
handoff. The isolated CLI and browser outputs passed independent verification
from the parent directory. [Worker WASM matched byte-for-byte](evidence/archive-hashes.txt); the six UI
WASM binaries differed by 240–2,200 bytes in size. The cause was not isolated.
The source reproduction criterion here is equivalent behavior and geometry.

```sh
mkdir -p out
dir=$(mktemp -d "$PWD/out/source.XXXXXXXX")
git archive HEAD | tar -x -C "$dir"
cd "$dir"
npm ci
sh scripts/ui.sh auto webgpu webgl a b shell
ENGINE=podman sh scripts/worker.sh
scripts/verified.sh cargo build --locked --release -p cad-cli
target/release/cad-cli generate --model nuc7 --gap-mm 0.30 --out out/nuc7
target/release/cad-cli generate --model nuc8 --gap-mm 0.30 --out out/nuc8
target/release/cad-cli inspect out/nuc7/gauge.step --json
SOFTWARE=1 VK_DRIVER_FILES="$SWIFT" VK_ICD_FILENAMES="$SWIFT" node scripts/test05.mjs
```
