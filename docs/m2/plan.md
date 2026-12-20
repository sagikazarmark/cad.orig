# M2 execution tracker

Start: `bc13a41551fd8d6a239ae3e84d3fa26e6395305d` (M1); only the
untracked assignment was present. Keep the assignment and private fixtures
in place. No upstream writes, distribution or M3.

Linux x86-64, devenv 2.4.0+b904dcb, Rust/Cargo 1.100.1, wasm-bindgen
0.2.130, Node 24.22.3, npm 11.19.1, Podman 6.1.4. Use `devenv shell`.
`cargo test --release --locked -p dioxus-parameters -p generators -p parameters
-p cad-runtime` passed 17 baseline tests. Known M1 issues: inclusive washer
wall roundoff, two-bay latency, Xvfb WebGPU pacing, Linux WPE selection.

- [x] Inventory contracts, tests, lockfiles, scripts and upstream APIs. No
  sibling checkouts; inspect shallow clones in ignored `out/upstream/`.
- [x] Prove washer + placement, numeric drafts, keyboard and themes on release.
  `scripts/slices2.mjs` passed in Chromium 157; `cad validate` accepted the
  [browser document](evidence/slices/design.json).
- [x] Migrate planner and all four Studio routes. Retain headless validation,
  M1 file/worker boundaries, hints, list identity, stale-job protection.
  Browser regressions passed. Independent migration checkpoint `9374003`.
- [x] Add bounded definitions and occurrences, interactive editing, history,
  CLI and export. Extract typed rack components. `40153f4` adds exact and
  mesh caches; `177a4fb` adds the versioned registry and execution adapters.
  The first RTX WebGL2 assembly run passed 20 placements with no solid builds.
- [x] Profile before optimizing, compare clean builds, instrument reuse,
  exercise faults, 100 edits, two backends and dependency separation.
  The M1 one-bay profile attributed 74% to solids. `65b9454` passed the
  functional flow and all cache assertions but missed one-bay p95.
  `7fdb9fd` schedules validated choices immediately. [Final p95](benchmarks.md)
  was 847.50 ms for one bay and 1,708.80 ms for shared clearance.
- [x] Reproduce from archived source, document commands, evidence, upstream
  issues, decision and remaining limits. See the [verification matrix](testing.md),
  [independent export checks](geometry.md), [extension trial](authoring.md)
  and [decision](decision.md). No upstream changes, publication or deployment.
