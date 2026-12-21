# M3.5 replay

Run in `devenv shell` at the repository root. Start with the [M3 browser
requirements](../m3/testing.md) and [external reader setup](../m3/geometry.md).
Set `CHROME`, `FIREFOX`, `GECKODRIVER`, `WEBKIT`, `ENGINE=podman` (or
Docker), and `PYTHON` to an interpreter with OCP and lib3mf. Put
`prusa-slicer`, `xvfb-run` and its X tools on PATH. `python3` alone with
the standard library suffices to read the archive. Keep assertion checks
enabled. Use a fresh results directory per run. No private inputs needed.

## One entry point

```sh
sh scripts/check35.sh summary                 # offline, from this checkout
NO_GPU=1 DIST=dist sh scripts/check35.sh smoke # short profile, tour, source, scale, motion
DIST=dist sh scripts/check35.sh soak          # 1,000 per document + replacements
BASE_DIST=out/m35-base DIST=dist sh scripts/check35.sh full
```

`smoke`, `soak` and `full` expect a matching release distribution,
`npm ci` in the driver checkout, and `scripts/verified.sh cargo build
--locked --release -p cad-cli --bin cad`. Profile builds stay in the
results directory; `PROFILE_DIST` reuses a prepared one. `full` includes
the soak, tours, scale, balanced generation, software motion and separate
283-edit workload. `release` below builds and checks the distribution.
Use `hardware` separately at a physical display. `display` runs the same
motion suite in a specified environment. Override `RESULTS` to choose
the run root. Leave `STEPS`, `CANCELS`, `STACKS`, `BASELINE`, `SMOKE`,
`SOFTWARE`, `CHROME_ARGS`, `HEADED` and `NO_GPU` unset except as shown.
`NO_GPU=1` hides `navigator.gpu` for WebGL2; inspect the actual adapter.
The profile and generation drivers explicitly select this path. Use
`SOFTWARE=1` without the NVIDIA overrides to request SwiftShader for
the motion part of smoke. In `full`, leave `VK_DRIVER_FILES` and
`VK_ICD_FILENAMES` unset for the software pass.

## Freeze the two builds

```sh
export ENGINE=podman CARGO_BUILD_JOBS=6 OCCT_CACHE="$PWD/target/occt-cache"
mkdir -p out
base=$(mktemp -d "$PWD/out/m35-before.XXXXXXXX")
git archive 973d7608325a55e2a2b87afb2b01a58aca849523 | tar xf - -C "$base"
(cd "$base" && npm ci && sh scripts/ui.sh forms studio auto webgpu webgl && sh scripts/worker.sh)
export BASE_DIST="$base/dist"
work=$(mktemp -d "$PWD/out/m35-release.XXXXXXXX")
git archive HEAD | tar xf - -C "$work"
export CARGO_TARGET_DIR="$work/target"
unset SMOKE CARGO_NET_OFFLINE VK_DRIVER_FILES VK_ICD_FILENAMES
(cd "$work" && sh scripts/check35.sh release)
export DIST="$work/dist"
npm ci
```

The measured baseline used the already built tree after
`sha256sum -c docs/m3/evidence/tests/assets.sha256` and a whole-tree
copy. The final clean archive used a fresh `dist`, a copy of the SDK
`target/worker` cache and the absolute checkout target with refreshed
source timestamps. The example uses a separate target for isolation.
The gate runs, in order:

```sh
SOFTWARE=1 sh scripts/check3.sh
RESULTS=out/legacy-reports sh scripts/geometry25.sh
RESULTS=out/assembly-reports sh scripts/geometry3.sh
M3=1 xvfb-run -a -s '-screen 0 1600x1100x24' node scripts/compat1.mjs
```

Network access is required for the pinned SDK to install Clippy.
Do not run two builds from different trees against one target. Never
mix UI, worker JS bootstrap or WASM between distributions. To compare
against the recorded asset hashes run `sha256sum -c
docs/m3.5/evidence/gate/assets.sha256` from a matching checkout with
that `dist`. Build paths and compiler versions can affect output.

### Recorded gate

The [clean run](evidence/gate/gate35.log) completed with `SMOKE`
unset, `SOFTWARE=1`, no private STL fixtures, and network available
to the pinned worker SDK. An earlier offline attempt stopped when
`rustup component add clippy` needed a download. The first combined
native invocation passed 85 tests. The remaining suites covered
formatting, native and WASM Clippy, dependency [graphs](evidence/gate/graphs.json),
the synthetic preview and viewport tests, the [forms](evidence/gate/forms1/forms.json)
and [Studio](evidence/gate/studio/browser.json) applications, adapter
fallback, keyboard and validation, stale requests, protocol mismatch
and restart, prefix hosting and the expected strict CSP rejection.
The [browser matrix](evidence/gate/test05/browser.json) passed. Two
additional [Vulkan tests](evidence/gate/vulkan35.log) passed on the
unchanged native renderer on the RTX 3060.

The [assembly](evidence/gate/m3-browser/assembly.json), [reference](evidence/gate/reference3/results.json)
and [120-gesture SwiftShader](evidence/gate/gestures3/summary.json)
runs passed. These gate runs overlapped other checks; use only the
[separate release samples](benchmarks.md) to judge performance.
[Firefox 160.0.1](evidence/gate/compat1/compat-firefox.json) with
geckodriver 0.37.1 and [Linux WPE 27.2](evidence/gate/compat1/compat-webkit.json)
passed enclosure, rack and assembly checks including WebGL2 selection,
resize and 48 mm analytic measurement. Firefox reported llvmpipe or
similar, DRI3 was unavailable and the debug renderer extension emitted
a deprecation warning. WPE reported Apple GPU on Linux; the hardware
behind that string is unknown.

The [seven historical pairs](evidence/gate/legacy-reports) passed
independent verification. PrusaSlicer 2.9.7 produced extrusion on
each object: 13 layers in the assembly and 99 in the enclosure.
OCP 8.0.1.1 and lib3mf 2.5.0 checked [attached, chain, edited and
reference](evidence/gate/assembly-reports) geometry. The largest
rotated spacer joint gap was 7.736 × 10⁻¹² mm on both native and
worker exports. The negative control rejected the reversed notch.
The edited design matched the [M3 save](../m3/evidence/tests/edited.json).
The M3.5 smoke path also passed on the clean release with
`PROFILE_DIST` supplied and `NO_GPU=1`. For that profile the copied
worker tree and Studio HTML, CSS and bootstrap were byte-identical
to the clean build. Check the [release hashes](evidence/gate/assets.sha256);
host paths and local server ports have been removed from the evidence.

## Individual checks

```sh
run=$(mktemp -d "$PWD/out/m35.XXXXXXXX")
"$PYTHON" scripts/fixture35.py "$run"
NO_GPU=1 TOUR=1 RESULTS="$run/tour" node scripts/assembly3.mjs "$DIST"
NO_GPU=1 M35_FIXTURE="$run/drilled.step" RESULTS="$run/reference" node scripts/reference3.mjs "$DIST"
"$PYTHON" scripts/reference35.py "$run"
NO_GPU=1 RESULTS="$run" node scripts/scale35.mjs "$DIST"
# Finish all builds, soaks and unrelated browser jobs before timed runs.
RESULTS="$run" sh scripts/balanced35.sh "$BASE_DIST" "$DIST"
cp -r "$BASE_DIST" "$run/baseline"
cp -r "$DIST" "$run/candidate"
HISTORICAL_DIR="$run/historical" sh scripts/workload3.sh "$run/baseline" "$run/candidate"
RESULTS="$run" DISPLAY_MODE=headless BACKENDS=gl sh scripts/check35.sh display
RESULTS="$run" DISPLAY_MODE=virtual xvfb-run -a -s '-screen 0 1600x1100x24' sh scripts/check35.sh display
unset VK_DRIVER_FILES VK_ICD_FILENAMES
RESULTS="$run" DISPLAY_MODE=software BACKENDS=gpu sh scripts/check35.sh display
sh scripts/check35.sh summary "$run"
```

See [memory](memory.md) for before/after profile commands. Use
`cargo test --locked --release -p view-wgpu --features wgpu/vulkan --
--ignored --nocapture --test-threads=1` with Vulkan loader and driver
libraries on the library search path for the native tests. Run
`bash docs/m3/repros/run.sh "$run/repros"` for the old and current
form consumers. Check shell tool versions first, including wasm-bindgen.

## Physical display replay and capture

Use an attended native desktop, power connected, preferred monitor active,
no remote desktop, screen sharing, screen recorder, performance profiler
or builds during timed runs. Use an unobscured window with at least
1600 × 1100 usable pixels. Confirm refresh and variable refresh settings
in the OS display panel; confirm accelerated compositing and selected
adapter in `chrome://gpu`. From the same desktop session:

```sh
run=$(mktemp -d "$PWD/out/m35-screen.XXXXXXXX")
# Replace 60 with the observed value. Linux NVIDIA Vulkan flags are in display35.sh.
REFRESH_HZ=60 RESULTS="$run" sh scripts/check35.sh hardware
sh scripts/check35.sh summary "$run" >"$run/intervals.txt"
```

On Wayland set `GPU_ARGS` and `GL_ARGS` explicitly for native Ozone;
for example `GPU_ARGS='--ozone-platform=wayland --enable-unsafe-webgpu
--enable-features=Vulkan --ignore-gpu-blocklist --use-angle=vulkan
--use-vulkan=native' GL_ARGS=--ozone-platform=wayland`. On macOS use
`GPU_ARGS='' GL_ARGS=''` to use platform defaults with installed Chromium.
Check the reported backend on every run. Safari requires a manual tour;
WPE cannot verify Metal. The script runs both backends and both viewport
counts serially. It also collects separate smoke traces counting selected
CDP `cc`, `viz` and `benchmark` events and saving relative `FramePresented`
timestamps in microseconds. Counts do not measure display
latency. Do a **separate** capture for physical presentation: record the
same motions with Chromium Performance's Frames track, inspect dropped
and partially presented frames, and correlate swap/presentation events
in a local system trace if supported. Use an external high-speed camera
with a visible input cue if reporting input-to-photon timing. Keep raw
traces private. Never treat a JS timestamp as a scanout timestamp.

Copy this table once per backend/view-count/action:

| Field | Observation |
|---|---|
| Date, commit, asset hashes, run ID and file | |
| OS, desktop/compositor, browser version, flags, adapter/driver | |
| Monitor mode, Hz, VRR, DPR, canvas sizes, power/thermal state, load | |
| Real moves, matched inputs, releases, coalesced or unmatched | |
| Idle and active rAF, input spacing, each view interval (median/p95 ms) | |
| Move to all / release to all, synthetic paced control | |
| Presented intervals, misses, capture method or unavailable reason | |
| Dispatches while held, new geometry, drift, errors, pass/miss ≤33 ms | |

## Timed human review · 30 minutes

No human evaluation is implied by a browser script. Record task completion,
unprompted errors, hesitation, recovery time, focus loss and verbatim
comments without identifiers. Use only the public examples. Log desktop
and narrow results separately. Stop and retain a local repro for data
loss, wrong geometry, unsafe sharing or unrecoverable input.

| Minutes | Task and observable outcome |
|---|---|
| 0–5 | Open v1 mount, attach both spacers by name. Cancel one preview and confirm the next. Identify what is linked. |
| 5–10 | Set 52/6. Verify ±26,0,6 and 52 mm measurement. Compare a mesh estimate. Enter an incomplete decimal, try IME Escape, cancel and repair via keyboard. |
| 10–15 | Translate and rotate with local/world snap in three views. Cancel off-canvas. Apply XYZ rotation 23,−37,41 and translation 3,−4,7. Detach in place, undo, redo, branch. |
| 15–20 | Import the wedge, position and edit its manual frame. Attach the washer. Explain contact vs unknown and which outputs contain source *before* downloading. |
| 20–25 | Hide the reference, save and reopen. Export a reviewed loose 3MF and compare it with the assembly view. Repeat selection and movement in the 32-instance example generated by scale35. |
| 25–30 | Repeat at 360–390 CSS px in dark and light themes. Check Tab order, Space, Enter, button access, validation readability, warnings and recovery from invalid JSON. |

### Automated tour

The [release tour](evidence/tour/assembly.json) exercised 1500 × 960
and 360 × 800. At 52 mm spacing and 6 mm thickness the spacer origins
were (−26, 0, 6) and (26, 0, 6). It checked independent XYZ rotation
of those points, in-place detach, undo, save, redo, reopen and local
motion down a chain. A deliberately corrupted worker request left the
last good views intact with downloads disabled; undo recovered them.
The narrow pass exercised an incomplete `5.`, an Escape key event with
`isComposing`, ordinary Escape, keyboard Apply/Undo, Space on visibility,
save and import of the identical design. The import cleared redo and
restored visibility without dispatching another build. The separate
[reference tour](evidence/reference/results.json) checked keyboard Save
and warning layout at 390 px. These checks do not assess comprehension,
screen reader output, physical touch, or a full system IME session.

### Resize control

On an interim build `test05.mjs` occasionally timed out waiting for the
lab canvas to scale. A baseline loop reproduced a 449 px backing height
with a 673 px request after Playwright changed the viewport at DPR 1 and
a second CDP session set DPR 1.5. One instrumented miss received only
the first resize event. The test now sets size and DPR in one CDP call,
checking all three values and the backing height. The [clean release
matrix](evidence/gate/atomic-dpr.json) passed all 12 cases, including
six 920 × 673 results. A separate attempt with the existing checkout
`dist` hit a protocol mismatch in the standalone `webgpu` lab. The
archived M3 hashes cover Studio, forms and worker, excluding the labs.
Use fresh matching builds for the matrix. No viewport change or
upstream attribution followed from competing emulation commands.
