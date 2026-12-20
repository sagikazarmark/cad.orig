# Reproducing M1

Use the [quickstart](../../README.md#local-quickstart) for interactive use.
Everything runs locally. The source-only path below needs no design ZIP,
reference STEP files, manufacturer models or fixture directory. Historical
comparisons are separate. Do not copy private inputs into a source archive.

## Prerequisites

Run `devenv shell` at the repository root. See [devenv.nix](../../devenv.nix)
and [rust-toolchain.toml](../../rust-toolchain.toml). The tested Linux
x86-64 setup used stable Rust 1.100.1, wasm-bindgen 0.2.130, Node 24.22.2,
Chromium 157.0.8103.78, Podman and the pinned Linux amd64 cross image
in [worker.sh](../../scripts/worker.sh). Supply a C++ toolchain, Chromium
and a running container engine. Cargo, npm, the SDK and OCCT downloads need
network or pre-populated caches. `out/env` in some private replay logs is
a local shortcut for this shell and host-specific paths; no project script
requires it.

```bash
export ENGINE=podman                   # or docker
export CHROME="$(command -v chromium)" # or absolute path
sh scripts/check1.sh
```

For headless functional checks on this Linux installation I also set
`SOFTWARE=1`, `VK_DRIVER_FILES` and `VK_ICD_FILENAMES` **before** running
the script. Both Vulkan variables point to the `vk_swiftshader_icd.json`
shipped with this Chromium. These flags enable an unsafe software test
profile. Use them only for the loopback tests. `SOFTWARE=1` alone may
suffice on another installation. For hardware measurements use the
[separate instructions](benchmarks.md#reproduce-the-hardware-series).

`check1.sh` lists the exact commands: fmt, npm clean install, release tests,
strict native Clippy, both CLI binaries and their checks, WASM UI Clippy,
release builds of forms, Studio and three lab variants, then worker release
and Clippy inside the SDK. It runs `forms1`, `routes1`, `test1` and
`recovery05` on temporary HTTP servers. The last test deliberately waits
for an actual watchdog expiry. Preview crate fixture tests are excluded
from this source-only run. The same crate is linked into the UI, worker
and CLI throughout.

### Isolated reproduction

Run the following inside the developer shell with the environment above.
Use a new directory each time. The server and the benchmark driver need
only the static files; the benchmark's revision field can be absent
outside a Git checkout.

```bash
set -euo pipefail
mkdir -p out
work=$(mktemp -d "$PWD/out/m1-source.XXXXXXXX")
git archive HEAD | tar -xf - -C "$work"
export OCCT_CACHE="$PWD/target/occt-cache" CARGO_BUILD_JOBS=6
cd "$work"
sh scripts/check1.sh
ROUNDS=1 EDITS=1 COMPLEX_EDITS=1 PICKS=1 SWITCHES=1 ORBIT_MS=400 \
    RESULTS=out/bench1-check node scripts/bench1.mjs
python3 scripts/summary1.py out/bench1-check/results.json >out/bench1-check/summary.md
```

`OCCT_CACHE` supplies compressed inputs only. The wrapper verifies the
digest and extracts a fresh tree for each invocation. The first run used
`git archive a587348`, fresh build directories, existing global dependency
caches and the verified archives. All 39 tests, linters, builds, CLI, forms,
Studio and recovery checks passed, followed by the reduced benchmark. The
worker WASM matched the workspace SHA-256. Studio's WASM differed by 640
bytes; the runtime checks passed in both directories. No claim of
bit-reproducible binaries. `routes1` was added after that first run.

I repeated the procedure from a second `git archive bdb7029`, reusing the
first archive's `target` cache. [Test names, result extracts and output
hashes](evidence/tests.json) cover the final source. All 39 tests and the
complete `check1.sh` run passed, including every direct URL and all eight
recovery scenarios. The reduced benchmark completed 24 downloads without
page errors. The CLI quickstart, NUC8 tray, Controller enclosure, washer,
STEP inspection and both technical projections also ran from this copy.
The worker again matched the workspace binary. Studio was again 640 bytes
smaller. Compare the [workspace hashes](evidence/payload.json).

I also served the workspace's release files on Python's loopback HTTP
server at port 8785. The direct URLs, M0 A/B delayed startup and fixed
scenes, remounts and M0 recovery checks passed. Run `browser.mjs` in a
scratch copy because it writes into `docs/m0/evidence`. I did not repeat
the full historical desktop or M0 benchmark campaigns.

## Evidence regeneration

After `check1.sh`, from a build root, avoiding any concurrent benchmark:

```bash
RESULTS=out/forms1 node scripts/forms1.mjs
node scripts/routes1.mjs
RESULTS=out/studio node scripts/test1.mjs
node scripts/recovery05.mjs
sh scripts/cli1.sh
cargo test --locked --release -p cad-runtime -p generators -p parameters
python3 scripts/m1-licenses.py >out/licenses.tsv
```

* **A**: [form checks](evidence/forms.json) exercise keyboard handling,
  numeric drafts, errors, conditional visibility and disabled controls,
  nested and reorderable values, a custom color picker, presets and layout.
* **B–E**: `routes1` starts each model directly without diagnostics.
  Supply `ROOT=http://127.0.0.1:8785` to test an existing static server.
  `test1` saves downloads, screenshots and browser JSON. Compare
  [NVIDIA](evidence/browser-rtx.json) and [SwiftShader](evidence/browser-swiftshader.json).
  Visual checks include [rack](evidence/rack.png), [box](evidence/enclosure.png),
  [exploded](evidence/exploded.png), [three views](evidence/multi.png),
  [phone](evidence/mobile.png), [tablet](evidence/tablet.png) and
  [washer](evidence/washer.png). They combine manual inspection with width,
  color, selection and revision assertions. There is no cross-driver
  pixel-perfect baseline or assistive technology certification.
* **F**: the [CLI script](../../scripts/cli1.sh) creates a fresh `out/cli1-*`
  directory. See the [CLI reference](cli.md), [technical preview example](exports.md#technical-preview-experiment)
  and [generator tutorial](adding-a-generator.md). Use a new directory
  for each `generate`. For a minimal replay of all five checked designs:

```bash
run=$(mktemp -d out/replay.XXXXXXXX)
for id in rack enclosure washer nuc-gauge nuc8; do
    target/release/cad generate "docs/m1/evidence/$id-config.json" \
        --format zip --out "$run/$id"
done
```

* **Independent verification**: use a Python 3.13 environment with native
  GL, X11, expat, zlib and C++ runtime libraries available. OCP is a
  different build of the same kernel family. See [verification](verification.md)
  for tolerances, negative controls and Nix-specific paths. Run with
  assertions enabled and only trusted exports:

```bash
python3 -m venv out/check
out/check/bin/pip install cadquery-ocp-novtk==8.0.1.1.0 lib3mf==2.5.0
for id in rack enclosure washer nuc-gauge nuc8; do
    out/check/bin/python scripts/verify1.py --require-lib3mf \
        "$run/$id/bundle.zip" "out/studio/$id.zip" >"$run/$id.json"
done
```

* **G**: [benchmark commands](benchmarks.md), [sampling boundaries](benchmark-method.md),
  [clock investigation](workload-timing.md) and [recovery](runtime.md).
  `python3 scripts/summary1.py docs/m1/evidence/rtx-gl.json` regenerates
  the GL table; substitute `rtx-webgpu.json` for GPU. Both regenerated
  tables compared byte-for-byte with the checked-in Markdown.
  To recreate the static payload inventory on a clean build:

```bash
python3 - <<'PY' >out/payload.json
import gzip, hashlib, json, pathlib
root = pathlib.Path('dist')
files = {}
for folder in ('cad', 'studio'):
    for path in sorted((root / folder).rglob('*')):
        if path.suffix in ('.js', '.wasm', '.html'):
            b = path.read_bytes()
            files[str(path.relative_to(root))] = dict(
                bytes=len(b), gzip9=len(gzip.compress(b, compresslevel=9, mtime=0)),
                sha256=hashlib.sha256(b).hexdigest())
print(json.dumps(files, indent=2))
PY
```

* See [compatibility](compatibility.md) for alternate browsers,
  [reference measurements](reference.md) for the private ZIP check and
  [distribution research](distribution.md) for archive and relinking tests.
  Large generated CAD files remain under `out/`. Preserve the source
  designs, manifests and raw measurements when comparing two builds.

## Historical checks with the private fixtures present

```bash
scripts/verified.sh cargo test --release --locked -p preview -p model \
    -p cad-cli -p cad-kit -p parameters -p generators -p cad-runtime \
    --features cad-runtime/native -p dioxus-parameters
RESULTS=out/legacy node scripts/test05.mjs
for model in nuc7 nuc8; do
    target/release/cad-cli generate --model "$model" --gap-mm 0.30 --out "out/$model"
done
out/check/bin/python scripts/verify.py --packed auto05 webgpu05 >out/gauge-check.json
```

Run the original CLI only in a scratch directory with new `out/nuc7` and
`out/nuc8` paths; it can overwrite old files. `--packed` changes the
expected XY origin only for the worker STLs. Supplied references and
original native artifacts retain their centred bounds. See the
[geometry report](evidence/gauge-check.json), [baseline 12 cases](evidence/browser-baseline.json)
and [migrated 12 cases](evidence/browser-legacy.json).

## Outcomes and exclusions

|Status|Scope|
|---|---|
|Passed|33 original native baseline tests; 54 integrated release tests with the private preview fixtures, including 14 native runtime tests. The kernel-free selection passed 15 overlapping tests. CLI discovery, presets, invalid document handling, occupied paths, exports and STEP inspection passed.|
|Passed|Chromium Studio and legacy lab on software, Studio on flagged NVIDIA WebGPU, NVIDIA GL workload, Firefox WebGL2 on both applications, five paired independent bundle comparisons, strict 3MF and assembly checks.|
|Failed|The paired rack exceeded the 1 s edit target. Headed WebGPU/Xvfb exceeded 33 ms orbit p95. WPE WebKit showed stale selection screenshots on both generators.|
|Blocked|GTK MiniBrowser absent. No installed slicer for independent slice validation. Public redistribution awaits the [release gates](distribution.md).|
|Untested|Safari, macOS/Metal, Windows, physical GPU display cadence, real mobile devices, long-duration resource stability, print/fit/load/thermal performance, production packaging and a recipient-side final OCCT source rebuild.|
