# Private stabilization pass · 22 December 2026

Start `a331d95db6c013589f27c3e85e5a3f763465f60a`, clean `main`
(including untracked status); M5 `17e7bd66f55105991e8f1e7f56cce6f70081dee4`.
Keep ignored inputs, frozen releases and handoffs separate. NixOS Linux
7.3.5 x86-64, devenv Rust/Cargo 1.100.1, wasm-bindgen 0.2.130, Python
3.13.18, Node 24.22.3, just 1.59.0, gh 2.105.0. No AGENTS.md found.

1. `just m5-summary m55-summary project-summary` passed offline. Matched
   both live distribution WASM hashes to M5.5, froze a copy, ran the live
   `just m55-bench` and reproduced all eleven `m55-fixtures` hashes.
   The initial `m55-native` attempts passed headless tests but ran out of
   disk space compiling generators and the verified C++ bridge respectively.
   Use fresh temporary storage and serialize builds. Keep the pinned
   kernel archive checks, worker SDK and production export checks.
2. Share a per-plate center prediction, require deliberate acceptance for
   a predicted violation, keep source checks unconditional. Compare against
   both real offline desktop programs and verify saved geometry separately.
3. Compare bounded packing candidates against Edge, including reversed
   input and incomplete plans. Preserve saved plans and historical fixtures.
4. Test recovery, deletion, equal-state retention, cross-browser behavior
   and rack performance. Keep the transaction bridge and version rules.
5. Ship a local, allowlisted synthetic exchange kit and digital PS1 checks.
   Keep the [distribution hold](../m1/distribution.md), physical work,
   process settings, slicing, printer access and modeling editor out of scope.
