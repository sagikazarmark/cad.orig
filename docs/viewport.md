# Dioxus Viewport in Part Studio

The [workspace](../Cargo.toml) pins the three [0.1.0 crates](https://github.com/sagikazarmark/dioxus-viewport/releases/tag/v0.1.0)
from crates.io. The lockfile covers the UI, worker and native tools. Update all
three versions together.

| Rust import | Package | Used for |
|---|---|---|
| `preview` | `dioxus-viewport-core` | One scene type across consumers. `wire` preserves the internal worker protocol and `stl` enables binary STL. Only decode wire payloads from trusted peers. |
| `view_wgpu` | `dioxus-viewport-wgpu` | Direct rendering in the native experiment and demo B. |
| `dioxus_viewport` | `dioxus-viewport` | Studio uses WebGPU with WebGL2 fallback. Lab can build either backend separately or both together. |

Studio and the allocator build optimize the core at level 3 for scene
decoding and picking. Tailwind scans the locked component sources staged
by `scripts/css.py`. CAD owns the [geometry and compatibility tests](../crates/cad-runtime/tests/geometry.rs).
`cargo test` runs `cad-runtime` by default. `cargo run --release -p cad-runtime
--example picking` compares indexed and linear picks with a synthetic mesh.
On native hosts, append `-- path/to/gauge.stl` for the historical small
gauge workload (up to 2,048 triangles).

## Migration measurements

The original checkout and the registry build used fresh workers from the
pinned SDK. Across 1,500 warm placement changes per worker, all 17 sampled
scene hashes matched (700,113 bytes each). The browser and native exports
passed the OCP and lib3mf checks and PrusaSlicer import. The two builds
produced identical `geometry.json` reports and Studio CSS. Gzip-9 WASM
grew by 1,516 bytes in Studio and 281 bytes in the worker.

All 12 Lab cases and Studio recovery passed with both SwiftShader and
NVIDIA WebGPU. Studio's retry submitted a fresh frame at the same revision
after a simulated allocation failure, device destruction and WebGL context
loss. Chromium required Xvfb for NVIDIA WebGPU on this host: forcing native
Vulkan in headless mode failed because the driver lacked `VK_EXT_headless_surface`.

Six alternating pairs ran on Chromium 157, headless WebGL2 on an RTX 3060,
DPR 1, 20 trials per action per build per pair. Values below are medians
of the six run p95s, in ms. The last column counts individual pairs where
the registry build exceeded the original by more than 10%.

| Action | Original | Registry | Flagged pairs |
|---|---:|---:|---:|
| Width edit | 55.20 | 62.55 | 3 |
| Device edit | 36.20 | 37.00 | 1 |
| Return from editable assembly | 38.10 | 43.50 | 3 |
| Pick to all three submissions | 8.25 | 8.85 | 2 |

Width median latency was 51.40 → 51.85 ms. The width p95 difference
varied by order: median paired delta −0.10 ms when running the original
first, +7.30 ms when running the registry build first. Pooling 120 trials
per build gave 56.2 → 62.8 ms p95. Worker round-trip p95 was 40.8 → 43.7 ms,
decode 3.3 → 3.6 ms, upload 0.5 → 0.5 ms and submission 0.5 → 0.5 ms.
These percentiles come from different trials and cannot be summed.
Pooled return-from-assembly p95 was 44.1 → 43.9 ms.

The four UI/worker combinations agreed on picks and cache behavior. In
this single additional run, width p95 was 63.4 ms with the original pair,
54.7 ms with only the worker updated, 56.1 ms with only the UI updated and
55.7 ms with both updated. Device edit p95 reached 45.5 ms with the original
UI and updated worker, versus 37.7 ms for the original pair and 35.8 ms
for the updated pair. The crossover did not isolate a consistent cause.

Both orders of the three-view motion test passed (640 gestures across
both builds). The worst per-view p95 was 17.1 ms for both builds against
the 33 ms limit. No geometry uploads or worker builds occurred while dragging.
This measures submission cadence; physical frame presentation remains unverified.

Each build ran 1,500 preview cycles and 1,500 assembly cycles. Comparing
median checkpoints at cycles 500–700 and 1,300–1,500:

| Retained metric | Original | Registry |
|---|---:|---:|
| Preview JS heap | +0.29% | +0.27% |
| Assembly JS heap | +0.28% | +0.27% |
| Preview embedder heap | −4.43% | +4.12% |
| Preview embedder heap, repeat | +2.55% | +1.78% |
| Assembly embedder heap | −0.47% | −0.02% |

Worker, live allocation, DOM node and listener counts stayed constant within
each run. Both preview repeats ended with a late median near 4.69 MB for the
embedder heap. The paired and crossover reports still flag timing differences,
and Chromium heap trends need monitoring. The workspace uses the published
crates; these results leave the release performance review open.

## Checking an update

From `devenv shell`, install the locked npm dependencies with `npm ci`.
Use an empty output directory for each run. See the [build instructions](../README.md)
for the worker container and the [M6.46 runbook](m6.46/runbook.md) for
Chromium, native readers and the assembly fixture.

```sh
run=$(mktemp -d)
just viewport-check
just studio-contract
sh scripts/ui.sh studio auto webgl webgpu
sh scripts/worker.sh
ACTION=clippy sh scripts/worker.sh
scripts/verified.sh cargo test --locked --release -p cad-runtime -p cad-kit -p generators -p cad-cli --features generators/kernel
scripts/verified.sh cargo check --locked -p native
SOFTWARE=1 RESULTS="$run/lab" node scripts/test05.mjs
SOFTWARE=1 node scripts/recovery05.mjs
SOFTWARE=1 node scripts/recovery645.mjs "$run/recovery.json"
RESULTS="$run/exports" sh scripts/check4.sh smoke
```

For hardware WebGPU, run the browser checks in an isolated graphical session
with `HEADED=1`, `SOFTWARE` unset and the Vulkan flags from
[`display35.sh`](../scripts/display35.sh). Check the recorded adapter.

For a comparison, build `dist/studio` and `dist/cad` in both checkouts
using their own locked dependencies. Set `base` and `candidate` to their
absolute paths. Run timings sequentially on an idle machine. Record the
adapter reported by Chromium and use the same driver for both builds.

```sh
TOUR=1 node scripts/editor62.mjs "$run/rail" rack rail
fixture="$run/rail/shared.json"
mkdir "$run/logs"
node scripts/worker646.mjs "$base/dist" "$candidate/dist" "$run/logs/worker-packets.jsonl"
(cd "$candidate" && sh scripts/profile35.sh counted dist)
bash scripts/hosts646.sh "$base" "$candidate" "$run/pairs" "$fixture" --stages
python3 -B scripts/paired646.py "$run/pairs" "$base" "$candidate" "$fixture"
python3 -B scripts/motion646.py "$run/pairs"
```

The last two commands return nonzero for timing or retention flags as
well as failed assertions. Review the samples against the
[acceptance criteria](m6.46/ledger.md). The browser reports CPU submissions;
physical display timing requires the [attended checks](m6.46/acceptance.md).

For the crossover, use `base` and `candidate` checkouts directly under
`$run`. Only mix builds that share the same protocol. To compare memory,
repeat the cycle collector against the original build:

```sh
sh scripts/crossover425.sh "$run"
python3 -B scripts/crossover646.py "$run"
(cd "$base" && sh scripts/profile35.sh counted dist)
mkdir "$run/control"
CYCLES=1500 DIST="$base/counted" node scripts/cycles645.mjs "$run/control/assembly.json" assembly "$fixture"
CYCLES=1500 DIST="$base/counted" node scripts/cycles645.mjs "$run/control/preview.json" preview
```

## Rollback

`690ed90a37ce01017267d205414d7c3f705a6076` is the pre-migration revision.
Use a separate checkout at that revision to reproduce the original
extraction recipes and source comparisons in M4.25 and M6.46. For rollback,
rebuild that revision with its own `Cargo.lock`, UI and worker scripts.
Restore `dist/studio` and `dist/cad` together. No project conversion is required.
