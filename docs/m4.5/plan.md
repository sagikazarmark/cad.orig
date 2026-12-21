# M4.5 · recovery first

Start: `2da8921a6ff5b8712d46e7e296e455ff8b549001`, main, no tracked
changes. Leave three untracked M2, M2.5 and M3 assignment files, private
handoffs, old reports and the viewport experiment alone. Linux x86-64,
devenv Rust/Cargo 1.100.1, wasm-bindgen 0.2.130, Node 24.22.3, Python
3.13.18, Chromium 157.0.8103.78, Podman 6.1.4. Bare PATH lacked the
toolchain; the pinned shell also lacked just. Use installed just 1.59.0.
Historical `just summary` passed. Run live M4 smoke separately.

1. Internal generator-side project module: wire limits, identity and
   independent history, migration, comparison. Headless release tests.
2. Portable files: CLI pack/list/validate/extract, synthetic example,
   negative and fresh-output tests. Validate before writing.
3. Studio: explicit session/local choice, IndexedDB compare-and-swap,
   previous snapshot, failure and conflict controls, isolated editor
   switches. Check wasm, race and storage tests.
4. Replay real profiles, CLI geometry, disclosure controls, legacy and
   configurator gates. Measure 20+ samples per case and live allocations
   at equal states through 1,000 actions (M3.5 limits: 64 KiB, 256 blocks
   after warmup and no sustained growth). Separate raw observations,
   omissions and decision. Lost acknowledged input, silent overwrites,
   wrong exports, leaks or unbounded retention block a go.

All work stays private. No mechanical qualification or change of limits.
