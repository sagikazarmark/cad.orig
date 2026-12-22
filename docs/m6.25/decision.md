# M6.25 · private review only

Code 274a676 / 1e7bc4a, harness 987837c. Keep the existing default
renderer. Hold broader rollout. [Plan](plan.md) · [Walkthrough](guide.md).

On the plan host with Chromium 157, Playwright, WebGPU deliberately
hidden, ANGLE reported NVIDIA RTX 3060 WebGL2. These are headless CPU
submission intervals. No claim about scanout or GPU time. Baseline
assets were the local M6.2 build. After: locked release Studio and
verified Podman worker, prior CLI for unchanged geometry. The UI bundle
preceded a Clippy closure simplification; the final source passed
`just studio-contract`, worker Clippy and the separate staged `just fmt
test browser` with dx 0.7.10 and Binaryen 133.

|20 warm observations, ms, median / nearest-rank p95|M6.2|M6.25|
|---|---:|---:|
|Plate input|19.85 / 26.3|21.4 / 26.9|
|Plate apply to current frame|99.2 / 132.1|97.45 / 126.6|
|Plate local save|194.5 / 203.7|194.3 / 202.6|
|Long apply|51.45 / 151.1|60.55 / 99|
|Long input|15.6 / 68.4|23.95 / 43.9|

Cold page to eligible 1519 / 1436 ms (one each). Orbit 179 intervals,
single and multi main p95 16.9 / 16.9 before, 17.3 / 17.7 after,
16.9 / 18.2 with meter. Idle frame counters stopped. A development run
under concurrent builds reached 49 ms; no universal timing guarantee.
At 704×605, Fast used 458×393, High resolved 880×756 at 4×. Fine
increased 1,564 to 3,836 triangles. Firefox 160.0.1 smoke: 7500 mm³
revision/frame 2. Run `just studio-adapter DIR studio-motion DIR
studio-summary DIR` after `just studio-build` in an isolated tree with
the OCP/lib3mf reader environment. See the final bundle for raw data.

Baseline and new blank builds required 80 click and 110 input events,
7 then 19 scroll events through thickness. The grouped commands take
more height. No demonstrated human speedup. Measured volumes for
140×5, 150×5 and 150×6 were 87551.772374, 94051.772374 and
112862.126849 mm³. One shell, signed locations, rim coverage, print
transforms and volume checked on browser and CLI exports. Flipping
the offset or using zero failed the reader. Minimum nominal straight
side ligament is 8−2.5 = 5.5 mm. No fit or strength inference.

Limits: narrow panes still scroll; grouping is a heuristic. Sectioning
has no cap or section measurement. Isolation covers single solid outputs.
Lighting uses presets; silhouette is approximate. Fine and draft views
can incur another worker startup and full rebuild. Motion sampling only
exercised the main camera in the three-view layout. Physical display,
attended testing, broad browser/device coverage and long-run interactive
preview churn remain open. See [study](card.md) and [ledger](upstream/issues.md).
Rollback: close disposable sessions and run matching 405ea98 assets in a
fresh profile; keep private backups and never overwrite newer records.

### Deferred measurements completed

The separate instrumented build ran 1,000 full-history edits after
warmup: 1,190,846 → 1,190,918 live Rust bytes, 20,170 allocations at
both ends, two renderer entries. Another 1,000 failure/recovery, undo
and document switch cycles: 1,145,200 → 1,145,227 bytes and 18,758
allocations at both ends, one entry. Worker capacity ended at 8,716,288
bytes in both. These exercise committed generation with preview off.
OCP and lib3mf also checked the arranged browser and native plate.
