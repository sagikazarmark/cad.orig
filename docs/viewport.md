# Dioxus Viewport in Part Studio

The [workspace](../Cargo.toml) pins the three [0.1.0 crates](https://github.com/sagikazarmark/dioxus-viewport/releases/tag/v0.1.0)
from crates.io. The lockfile covers the UI, worker and native tools. Update all
three versions together.

| Rust import | Package | Used for |
|---|---|---|
| `preview` | `dioxus-viewport-core` | One scene type across consumers. `wire` preserves the internal worker protocol and `stl` enables binary STL. Only decode wire payloads from trusted peers. |
| `view_wgpu` | `dioxus-viewport-wgpu` | Direct rendering in the native experiment and demo B. |
| `dioxus_viewport` | `dioxus-viewport` | Both apps use WebGPU with WebGL2 fallback. Lab can build either backend separately or both together. |

Both apps and their allocator builds optimize the core at level 3 for scene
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
embedder heap. These observations prompted a second timing series and
a longer preview test.

### Follow-up on the published build

We repeated the six pairs with the registry build first in odd-numbered
pairs, reversing the original order. We checked the asset hashes against
the first series and used its instrumented subrack benchmark, browser,
adapter and 20 trials per action. Pick identities, packet sizes, build
counts, cache hits and uploads matched. The table shows nearest-rank p95
in ms, original → registry. Each series has 120 trials per build.

| Action | Repeat: median of six p95s | Repeat: pooled p95 | Both series: pooled p95 | Pairs over +10% |
|---|---:|---:|---:|---:|
| Width edit | 58.25 → 57.90 | 62.9 → 59.8 | 58.8 → 62.5 | 4/12 |
| Device edit | 38.85 → 36.20 | 40.4 → 37.8 | 38.4 → 37.9 | 1/12 |
| Return from editable assembly | 42.90 → 44.00 | 43.7 → 44.6 | 43.9 → 44.2 | 5/12 |
| Pick to all three submissions | 8.40 → 8.25 | 9.0 → 15.0 | 10.2 → 12.4 | 4/12 |

The original 13% width p95 increase did not repeat. Across 240 edits per
build, median latency changed by +0.30 ms and pooled p95 by +6.3%. The
estimate is sensitive to slow trials: 11 original and 14 registry edits
took over 60 ms. In that subset the median worker round trip was 45.8
and 45.4 ms respectively, compared with 37.5 and 37.6 ms on faster edits.
Across all edits the p95 of decode, upload and submission **summed per
edit** was 4.3 ms on each build. This gives no clear target for a renderer
change. Resampling whole pairs within each series and order (10,000
draws) gave a 95% percentile interval of −5.7% to +12.3% for the pooled
width p95 change. A regression over 10% remains possible.

For picks, the first click's median rose from 7.7 to 9.4 ms across 12
sessions per build. The remaining 228 picks per build had p95 of 11.3
and 9.6 ms. The table includes every click.

A separate selection check alternated the build order over 24 fresh
browser sessions per build. First-pick median/p95 was 8.40/14.9 ms
originally and 8.75/14.7 ms after migration. Six of those sessions per
build continued to 100 picks with `PICK_COUNT=100 node scripts/pick425.mjs`.
Across all 600 picks per build, p95 was 9.0 → 8.9 ms. Two of six individual
pairs exceeded +10%; the worst observed latency was 16.7 → 18.7 ms. The
slower pooled p95 from the short sessions did not persist.

### Extended preview retention

Each build completed 3,000 cycles with two collections per checkpoint.
The table compares medians of five checkpoints at cycles 500–900 and
2,600–3,000. The second sample follows two idle animation frames.

| Metric | Original | Registry |
|---|---:|---:|
| JS heap, both readings | −1.72% | −1.71% |
| Embedder heap, first reading | −0.67% | −1.38% |
| Embedder heap, second reading | −0.35% | +0.28% |

Both builds held two workers, three geometry entries, 1,366 DOM nodes
and 63 listeners at every checkpoint. Live UI allocations stayed at
19,284 and 19,285 respectively. The registry build's second embedder
reading fell 1.97% by cycles 1,500–1,900, then rose 2.30% from that
window to the last. The earlier growth did not persist over the full
interval. These measurements cover browser and UI memory; they do not
establish driver memory usage.

**Decision:** keep the published integration. The repeat series did not
reproduce a consistent slowdown above 10% or sustained heap growth above
1%. Keep the individual timing flags visible in future comparisons.

### Browser coverage

On Linux with Xvfb, Firefox 162.0 and Playwright WebKit 27.2 (WPE) passed
the enclosure and rack checks for visible highlights, edit invalidation
and JSON/STEP downloads. Both passed three-view enclosure resize and
picking, assembly attachment and a 48.000 mm measurement. Firefox also
submitted revision 2 for the edited 7,500 mm³ solid. Firefox reported
software WebGL2; WebKit masked its adapter. Physical presentation and
Safari on Metal still need separate testing.

## Checking an update

From `devenv shell`, install the locked npm dependencies with `npm ci`.
Use an empty output directory for each run. See the [build instructions](../README.md)
for the worker container and the [M6.46 runbook](m6.46/runbook.md) for
Chromium, native readers and the assembly fixture.

`just viewport-smoke` builds only Lab's automatic backend and runs the
three-view scene in Chromium with WebGPU hidden. It checks WebGL2 fallback,
visible pixels, keyboard reset, linked picks, independent cameras and
selection clearing after a scene change. It needs `wasm-bindgen` matching `Cargo.lock`
and either `CHROME` or Playwright's installed Chromium headless shell
(`npx --no-install playwright install --only-shell chromium`). The smoke test
uses synthetic geometry and needs no CAD worker, private STL or Docker.

```sh
run=$(mktemp -d)
just viewport-check
just studio-contract
sh scripts/ui.sh customizer cad-studio auto webgl webgpu
sh scripts/worker.sh
ACTION=clippy sh scripts/worker.sh
scripts/verified.sh cargo test --locked --release -p cad-runtime -p cad-kit -p generators -p cad-documents -p cad-cli --features cad-documents/kernel
scripts/verified.sh cargo check --locked -p native
SOFTWARE=1 RESULTS="$run/lab" node scripts/test05.mjs
SOFTWARE=1 node scripts/recovery05.mjs
SOFTWARE=1 node scripts/recovery645.mjs "$run/recovery.json"
RESULTS="$run/exports" sh scripts/check4.sh smoke
```

For hardware WebGPU, run the browser checks in an isolated graphical session
with `HEADED=1`, `SOFTWARE` unset and the Vulkan flags from
[`display35.sh`](../scripts/display35.sh). Check the recorded adapter.

For Linux Firefox and WebKit, set `FIREFOX` to stock Firefox, `GECKODRIVER`
to its WebDriver and `WEBKIT` to Playwright WebKit's `pw_run.sh`. Use the
release Customizer and worker with an isolated X display:

```sh
RESULTS="$run/compat" M3=1 xvfb-run -a -s '-screen 0 1600x1100x24' node scripts/compat1.mjs
```

### Comparing releases

For a comparison, build `dist/customizer`, `dist/cad-studio` and `dist/cad` in both checkouts
using their own locked dependencies. Set `base` and `candidate` to their
absolute paths. Run timings sequentially on an idle machine. Record the
adapter reported by Chromium and use the same driver for both builds.

```sh
TOUR=1 node scripts/editor62.mjs "$run/rail" rack rail
fixture="$run/rail/shared.json"
mkdir "$run/logs"
node scripts/worker646.mjs "$base/dist" "$candidate/dist" "$run/logs/worker-packets.jsonl"
(cd "$candidate" && sh scripts/profile35.sh counted dist cad-studio)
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
(cd "$base" && sh scripts/profile35.sh counted dist cad-studio)
mkdir "$run/control"
CYCLES=1500 DIST="$base/counted" node scripts/cycles645.mjs "$run/control/assembly.json" assembly "$fixture"
CYCLES=1500 DIST="$base/counted" node scripts/cycles645.mjs "$run/control/preview.json" preview
```

For a longer preview check, take a second heap reading at each checkpoint.
`SETTLED_HEAP=1` keeps the first collected sample, waits two animation frames
with edits paused, collects again and stores the second reading in `settled`.
Compare the same reading and cycle range on both builds. Extra collections
can affect later samples, so analyze this separately from the standard run.

```sh
for side in candidate base; do
  SETTLED_HEAP=1 CYCLES=3000 DIST="$run/$side/counted" \
    node scripts/cycles645.mjs "$run/$side-preview.json" preview
done
```

## Rollback

`690ed90a37ce01017267d205414d7c3f705a6076` is the pre-migration revision.
Use a separate checkout at that revision to reproduce the original
extraction recipes and source comparisons in M4.25 and M6.46. For rollback,
rebuild that revision with its own `Cargo.lock`, UI and worker scripts.
Restore `dist/studio` and `dist/cad` together. No project conversion is required.

## Historical checkouts

The [M4.25 staging decision](m4.25/decision.md) and [M6.46 evaluation](m6.46/decision.md)
document the earlier local copies. Commit `1d8fdab` moved Studio to crates.io.
For current component development see the [upstream repository](https://github.com/sagikazarmark/dioxus-viewport).
`just summary` still checks the archived M4.25 measurements offline.

To inspect the old workspace and its extraction recipes, use a separate
checkout. For a specific measurement use the exact revision in its runbook.

```sh
archive=$(mktemp -d)
git worktree add --detach "$archive/cad" 690ed90a37ce01017267d205414d7c3f705a6076
git -C "$archive/cad" ls-files projects/dioxus-viewport crates/preview crates/view-wgpu crates/dioxus-viewport
```
