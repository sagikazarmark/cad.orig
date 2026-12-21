# Studio release choices

Studio UI WASM fell **37.51%** and the complete Studio + CAD release
fell **20.12%** at gzip level 9. These are actual release assets at
`7714f45`, including the renderer and worker changes. The controlled
profile experiments below keep M2 source fixed.

| Asset | M2 raw | M2 gzip | M2.5 raw | M2.5 gzip |
|---|---:|---:|---:|---:|
| Studio UI WASM | 18,627,110 | 4,480,158 | 8,241,711 | 2,799,712 |
| CAD worker WASM | 25,133,542 | 7,052,067 | 22,072,004 | 6,396,024 |
| **Studio + CAD, all 14 web assets** | 44,267,133 | 11,612,480 | 30,820,281 | 9,275,989 |
| Standalone Forms WASM | 13,095,957 | 3,139,700 | 5,667,359 | 1,923,177 |
| Forms including its own CSS, HTML and JS | 13,482,183 | 3,201,965 | 6,053,592 | 1,985,454 |

The [per-file inventory](evidence/perf/comparison.md) includes snippets
even when the browser skips them. The [actual request lists](evidence/perf/routes.json)
and [cold route results](evidence/perf/counters.md) separate transfer and
startup from installed size.

The [controlled dependency matrix](attribution.md) accounts for the M1 → M2
increase. The validator is the largest measured addition. With the dependency
graph held fixed, the configured validation path alone adds about 1.52 MB
gzip over a working Dioxus shell. Adding the kit to the already rendered
schema costs about 0.16 MB. CSS is 44,103 bytes in M2. Each comparison
changes the reachable program; the differences overlap.

We kept both form integrations and both renderer backends. Direct feature
edits cannot turn off features required elsewhere in the graph. The matrix
checks natural and unified builds, validator configuration, decimal parsing,
regex engines, Unicode tables, duplicate crate versions, and the difference
between a linked dependency and an exercised control. Removing validation,
changing number semantics or dropping WebGL2 would change the product.
The byte evidence gives no reproducible defect in the three authorized
upstream projects.

## Release profiles on identical M2 source

`78309fc`, Studio only. Bytes after wasm-bindgen; compressed columns use
Node gzip level 9 on the complete file. Named and stripped differ only by
the optional `name` section. Binaryen is a separate branch from named.
See [raw sizes, export lists and timings](evidence/profiles/report.json)
and [individual digests](evidence/profiles/).

| Rust release | Named raw | Named gzip | Stripped raw | Stripped gzip | Binaryen 133 `-Oz` gzip |
|---|---:|---:|---:|---:|---:|
| Default (3) | 18,627,110 | 4,480,158 | 13,050,189 | 3,851,360 | 3,912,455 |
| 3, fat LTO | 16,471,112 | 4,299,218 | 13,418,747 | 3,907,458 | 3,817,562 |
| s, default LTO | 18,205,891 | 3,835,989 | 9,631,774 | 2,900,421 | 3,038,882 |
| s, fat LTO | 11,190,736 | 3,190,217 | 8,213,885 | 2,787,617 | 2,777,189 |
| z, fat LTO | 10,250,074 | 2,815,263 | 6,656,762 | 2,313,553 | 2,308,087 |
| **s, fat LTO, preview/bvh/glam at 3** | 11,204,475 | 3,193,322 | 8,227,856 | **2,791,567** | — |

### Interaction determined the choice

The [rack probe](../../scripts/rack25.mjs) alternates profiles on each
edit in separate Chromium 157 sessions on RTX 3060 WebGL2, always using the
same M2 worker. It warms both left devices, then alternates them for 20
cache-hit edits per profile. It checks matching packet lengths, triangle
counts, adapter and zero solid builds. Times start at receipt on the UI
thread. Receipt → submit includes decode and waiting for the frame.
Median / nearest-rank p95, ms. There was concurrent build activity; compare
within a run and treat small differences cautiously.

| [Run 1](evidence/profiles/rack.json) | Decode | Receipt → submit |
|---|---:|---:|
| M2 | 5.20 / 6.70 | 14.25 / 17.60 |
| s fat stripped | 11.50 / 15.10 | 18.45 / 26.60 |
| s fat `-Oz` | 11.40 / 13.90 | 17.95 / 23.10 |
| z fat stripped | 17.10 / 20.90 | 24.50 / 33.80 |
| z fat `-Oz` | 16.55 / 18.30 | 23.80 / 26.40 |

| [Run 2](evidence/profiles/rack2.json) | Decode | Receipt → submit |
|---|---:|---:|
| M2 | 6.80 / 9.60 | 17.75 / 21.20 |
| s fat stripped | 12.90 / 14.90 | 20.95 / 31.00 |
| **s fat + speed overrides, stripped** | **6.85 / 8.60** | **16.20 / 20.70** |
| 3 fat stripped | 6.05 / 7.20 | 15.35 / 20.30 |

The overrides cost 3,950 compressed bytes and recovered most of the
decode time. Forms uses s + fat LTO alone. The worker and native CLI retain
their original Rust profiles. These are command-scoped settings in
[ui.sh](../../scripts/ui.sh). Fat LTO adds link time and memory pressure.
The Cargo wall times in the report reflect a mixture of dependency rebuilds,
warm caches and shared CPU time.

Binaryen's five `-Oz` results compiled in Node, retained the same export
names as their controls and ran in Chromium with a gauge edit. See the
[first](evidence/profiles/screen.json) and [second](evidence/profiles/screen2.json)
screens (4 and 5 fresh sessions per option, reversed order on alternate
rounds). These small screens catch startup failures; use the [full release
comparison](benchmarks.md) for timings. An initial `--all-features -Oz`
trial failed Node compilation (`unknown import kind 0x7f`); no such
feature override was used for the working probes. At s fat, `-Oz` saved
10,428 additional gzip bytes, with a 24 s extra pass on this host. We
declined that extra toolchain step. No worker module went through Binaryen.

### Worker and delivery

[`strip25`](../../scripts/strip25.mjs) removes only the `name` custom
section in memory and checks byte equality with the separately emitted
module, plus equality of JS glue. The [final UI builds](evidence/ui-names.json)
saved 403,498 gzip bytes for Studio and 250,547 for Forms from names alone.
[M2 controls](evidence/baseline/names.json) and the [new worker](evidence/worker-names.json)
cover the legacy EH sysroot,
constructor hook, code, data and exports. The new worker falls from
7,052,627 to 6,396,024 compressed bytes with this flag alone. Use
`WASM_NAMES=1 sh scripts/worker.sh` and `WASM_NAMES=1 sh scripts/ui.sh studio forms`
for function names in diagnostic builds; rebuild without it before measuring.

The comparison lab is already a separate binary and route. An [isolated
link experiment](evidence/profiles/workload.json) removed only the worker's
standalone `Workload` binding. It saved 452,754 compressed WASM bytes but
removed four exports used by the existing workload harness. We kept the
contract. A separately distributed benchmark worker could realize that
saving at the cost of another SDK build and deployment variant. Studio
needs both the forms and CAD on the first useful preview. Further lazy
loading could postpone work while introducing an offline failure after
initialization. Forms already loads separately without the worker.

### Repeat the experiments

Inside `devenv shell`, with the [browser and SDK prerequisites](testing.md),
Node dependencies installed, `wasm-opt` 133 on PATH and an unused baseline
destination. Profile builds write exclusively under the archived tree.

```sh
sh scripts/baseline25.sh
export NO_GPU=1
CARGO_BUILD_JOBS=3 BINARYEN_CORES=2 python3 scripts/profiles25.py out/m25-base
SAMPLES=4 node scripts/screen25.mjs out/m25-base default default-strip s-fat-strip z-fat-strip z-fat-oz s-fat-oz s-strip >out/screen.json
SAMPLES=5 node scripts/screen25.mjs out/m25-base hybrid 3-fat-strip 3-fat-oz s-oz default-oz >out/screen2.json
node scripts/rack25.mjs out/m25-base default s-fat-strip z-fat-strip z-fat-oz s-fat-oz >out/rack.json
node scripts/rack25.mjs out/m25-base default s-fat-strip hybrid 3-fat-strip >out/rack2.json
sh scripts/workload25.sh >out/workload.json
```

`workload25.sh` extracts the worker source from `8233176` under `out/`,
builds the paired modules and prints their sizes and workload exports. The
worker code is identical at the release checkpoint. Keep the build cache
for a rerun or remove the printed experiment directory after inspection.
