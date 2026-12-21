# M4 plan · private experiment

Start `542b1a59a811935d5f5536c9c153da1c5fe99ff7`, main, clean tracked tree,
untracked M2, M2.5 and M3 coding-agent handoffs retained. No AGENTS.md.
Linux x86-64, devenv Rust/Cargo 1.100.1, wasm-bindgen 0.2.130, Python
3.13.18, Node 24.22.3, Chromium 157.0.8103.78, Podman, verified OCCT
8.0.2 rev0. Keep manifests, lockfiles, runtime defaults and distribution
restrictions. Initial free space 19 GiB: reuse build caches serially.
No P1/P2 archives or cards found. Input: supplied experimental rack-interface
v0.2, 21 Dec 2026. No physical results. Use the P1-derived subset; no P2
equivalence, Q/P geometry, hardware qualification or load claim.

|Order|Acceptance|Checks from devenv shell|
|---|---|---|
|0 baseline|Replay archive and public controls; preserve handoffs and evidence|`sh scripts/check35.sh summary` passed; `scripts/verified.sh cargo test --release --locked -p generators --features kernel` 29 passed. Working dist hash mismatches; `out/gate35/dist` matches M3.5 assets, `NO_GPU=1 DIST=out/gate35/dist sh scripts/check35.sh smoke`|
|A|Typed input → pure validated v2, deterministic identity and grouping, transforms, limits, CLI fork|`cargo test --locked --release -p generators`; `scripts/verified.sh cargo build --locked --release -p cad-cli --bin cad`; defaults, materialize, validate|
|B|Both stacks, fixed datums, rail/key/channel/head and references; coupon; placement cache hits, interference controls|repeat kernel tests, `cad interference`, inspect independent STEP features|
|C|BOM and repeatable private package, separate loose print geometry, source audit|`sh scripts/cli1.sh`, OCP and lib3mf native/worker comparison, slicer inspection only|
|Studio|Draft, commit, undo/redo, responsive occupancy and selection, save/reopen, independent fork|`sh scripts/ui.sh studio`, `sh scripts/worker.sh`, browser tour and screenshots|
|Release|Legacy + new tests on clean tracked archive, real measurements and decision|`sh scripts/check35.sh release` per M3.5 setup, `sh scripts/check4.sh smoke`, `full`, `summary`|

Score latency separately from the NUC target, ≥20 release samples per primary
edit, median/nearest-rank p95; no new immutable uploads on warm motion.
Profile 1,000 edits, compare equivalent saturated checkpoints 200–1,000
within 65,536 bytes/256 live blocks without recurring growth or accumulated
User Timing. Incorrect geometry, unexpected disclosure, data loss or
unbounded retention block acceptance. Physical and attended checks remain open.
