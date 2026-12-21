# M3 release replay

The [five-minute tour](../../README.md#five-minute-assembly-tour) uses
the release application. Run automation in `devenv shell` at the repository
root. Use Linux x86-64, Docker or rootless Podman, Chromium and the browser
prerequisites in [the previous release notes](../m2.5/testing.md). The
SDK image is pinned in `scripts/worker.sh`; `scripts/verified.sh` and
the SDK script check the appropriate OCCT archive digest before building.
No CAD service, API key, private design or external asset store is needed.

## Clean release

```sh
export ENGINE=podman CHROME="$(command -v chromium)"
export OCCT_CACHE="$PWD/target/occt-cache" CARGO_BUILD_JOBS=4
mkdir -p out
work=$(mktemp -d "$PWD/out/m3-release.XXXXXXXX")
git archive HEAD | tar -xf - -C "$work"
cd "$work"
SOFTWARE=1 sh scripts/check3.sh
```

This is also the single-command software replay in a fresh checkout after
setting the environment. The recorded run used an empty distribution and
fresh source with `npm ci`, the checkout's absolute `CARGO_TARGET_DIR`,
copied `target/worker` cache and refreshed source timestamps. Avoid
simultaneous builds from different source trees in a shared target.
Leave `SMOKE` unset for all 120 gestures. `SMOKE=1` reduces this loop to
12. For tests with existing static assets:

```sh
SOFTWARE=1 node scripts/assembly3.mjs
SOFTWARE=1 node scripts/reference3.mjs
SOFTWARE=1 node scripts/gestures3.mjs
```

The [release script](../../scripts/check3.sh) includes the M2.5 suite,
locked kernel and headless tests, Rust formatting and target-specific
Clippy, the SDK worker, forms, Studio and lab, version and dependency
checks, backend fallback and device loss, stale requests, repeated camera
presets, keyboard/IME, themes, mobile layout and prefix hosting. In an
archive without the optional private NUC STL fixtures, preview uses the
synthetic geometry suite. Strict CSP blocking JS evaluation is an expected
failure case. The [upgrade evidence](upgrades.md) includes the independent
form consumers. `scripts/payload3.mjs` measures each shipped file.

Run [the external checks](geometry.md) with the reader interpreter and
PrusaSlicer on PATH in that same fresh directory:

```sh
RESULTS=out/legacy-reports sh scripts/geometry25.sh
RESULTS=out/assembly-reports sh scripts/geometry3.sh
```

### Recorded run

* Source archive `14f4bf1`: [build and test log](evidence/tests/m3-release.log),
  [dependency graphs](evidence/tests/graphs.json),
  [asset hashes](evidence/tests/assets.sha256) and
  [adapter regression](evidence/tests/adapters25.json). The first combined
  native run passed 85 tests, including 29 generator and 16 runtime tests.
  The subsequent checks include the kernel-free graph, 14 synthetic preview
  tests, three native viewport tests and the backend-specific builds.
* `check25.sh` and both new browser tours passed. The first `check3.sh`
  then requested a ZIP but tried to inspect a loose STEP. The corrected
  script requests `step` in that CLI check. The M3 portion was rerun on
  the clean distribution, including the later harness additions from
  `442d41c`. [Successful replay](evidence/tests/m3-release-resume.log),
  [SwiftShader assembly](evidence/tests/assembly-swift.json),
  [reference import](evidence/tests/reference.json),
  [contact pairs](evidence/tests/interference.json).
* All [seven historical reports](evidence/legacy-reports) and both
  [slices](evidence/tests/m3-release-legacy.log) passed. The slicer
  found extrusion paths on the plate and two spacers over 13 layers.
  [New geometry reports](evidence/m3-clean-geom): the worst world rim
  mismatch in the [rotated save](evidence/m3-clean-geom/edited.json)
  was below 8 × 10⁻¹² mm in both CLI and worker. The half-turn negative
  control failed the notch check as intended. The [wedge test](evidence/m3-clean-geom/reference.json)
  confirmed the normal and washer centre, and three solids in the
  separate browser import example that also contains the original mount.
* `d3e472a` limits the viewport's browser dependencies to WASM. The
  three native unused-dependency warnings disappeared in the
  [native and WASM lint rerun](evidence/tests/m3-viewport-check.log).
  Two opt-in [native Vulkan tests](evidence/tests/m3-vulkan-retry.log)
  passed on the RTX 3060, driver 595.112.07. The first attempt could
  not locate the Vulkan loader; adding its `lib` directory and
  `/run/opengl-driver/lib` to `LD_LIBRARY_PATH` resolved it.

```sh
sha256sum -c docs/m3/evidence/tests/assets.sha256
cargo test --locked --release -p view-wgpu --features wgpu/vulkan \
  -- --ignored --nocapture --test-threads=1
```

Compare [benchmarks](benchmarks.md) separately, with the same renderer,
viewport, browser version and driver mode. Keep the three frozen `dist`
directories and all raw JSON files separate.

## Browser matrix

* [Assembly WebGL2](evidence/tests/assembly-gl.json) and
  [WebGPU](evidence/tests/assembly-gpu.json): Chromium 157 on Linux,
  ANGLE Vulkan RTX 3060 and NVIDIA Ampere respectively. The three
  viewports check consistent revisions, frozen geometry counters, changed
  instance data and one warm worker request per release. The
  replay additionally corrupts an outgoing drag at the worker boundary,
  waits for rejection, checks all three prior bounds and disabled downloads,
  then undoes the failed placement. The WebGL2 assembly tour and
  Firefox and WPE tours used the candidate build. The clean distribution
  produced identical Studio files; worker WASM differed by 148 raw bytes.
  The updated assembly rejection test and reference tour both passed on
  the clean distribution. Both NVIDIA gesture drivers and the WebGPU
  assembly tour also ran on that distribution. A first optional paced
  WebGPU diagnostic read a pre-cancellation frame: cancellation leaves
  the revision unchanged. It now waits for all three draw counters to
  advance before comparing the restored bounds.
* [Firefox 160.0.1](evidence/tests/compat-firefox.json) used llvmpipe
  WebGL2. [Playwright WPE 27.2](evidence/tests/compat-webkit.json) on
  Linux exposed `Apple GPU WebGL 2.0`; its underlying device is unverified.
  Both passed the enclosure, rack, three-view selection and resize tests,
  and the M3 attachment, marker, handle visibility and 48 mm analytic
  measurement checks. Pointer timing was measured on Chromium only.
  Safari and Metal remain untested.
* [Protocol and recovery](evidence/tests/m3-p1-recovery2.log):
  unversioned and mismatched UI, JS worker and WASM, stale `scene` call,
  matching restart, malformed data, timeout, trap and real WebGL context
  loss. Protocol **1** is required at startup and for the scene API.
  Replace UI and CAD worker files together. Reload to clear old modules;
  **Restart CAD** requests a fresh revision. A stale `auto` lab build
  failed the initial recovery run when paired with the new worker;
  rebuilding `auto` with the same checkout restored the test.

```sh
export FIREFOX="$(command -v firefox)" GECKODRIVER="$(command -v geckodriver)"
# Set WEBKIT to pw_run.sh if Playwright's WPE is installed separately.
M3=1 xvfb-run -a -s '-screen 0 1600x1100x24' node scripts/compat1.mjs
```

For the hardware runs, unset `SOFTWARE` and use the local Vulkan driver.
`NO_GPU=1` hides `navigator.gpu` to exercise WebGL2. Inspect the adapter
in the output. A virtual display does not measure physical presentation.

```sh
export VK_DRIVER_FILES=/run/opengl-driver/share/vulkan/icd.d/nvidia_icd.json
export VK_ICD_FILENAMES="$VK_DRIVER_FILES"
NO_GPU=1 RESULTS=out/assembly-gl node scripts/assembly3.mjs
NO_GPU=1 PACED=1 RESULTS=out/gestures-gl node scripts/gestures3.mjs
flags='--hide-scrollbars --enable-unsafe-webgpu --enable-features=Vulkan --ignore-gpu-blocklist --use-angle=vulkan --use-vulkan=native'
HEADED=1 CHROME_ARGS="$flags" RESULTS=out/assembly-gpu \
  xvfb-run -a -s '-screen 0 1600x1100x24' node scripts/assembly3.mjs
HEADED=1 CHROME_ARGS="$flags" PACED=1 RESULTS=out/gestures-gpu \
  xvfb-run -a -s '-screen 0 1600x1100x24' node scripts/gestures3.mjs
```
