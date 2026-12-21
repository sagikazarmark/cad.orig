# M2.5 execution plan

Start: `78309fcdea99e786a17674e8d791828deab48ed8` on main; tracked tree
clean, two untracked instructions (`M2-coding-agent.md`, `M2.5-coding-agent.md`).
Keep both and the M2 evidence intact. Compare a fresh archived build against
the recorded `7fdb9fd` assets before using it as control.

Host: Linux x86-64, Ryzen 5 5500, 12 threads, 31 GiB. devenv supplies
Rust/Cargo 1.100.1, wasm-bindgen 0.2.130, Python 3.13.18 and Node 24.22.3.
Podman SDK, Chromium 157.0.8103.78, Firefox 160.0.1, Playwright WPE,
Binaryen and PrusaSlicer are locally available. Identify actual adapters
in the runs; this host has no physical Safari/Metal test setup.

1. In parallel: synthetic upstream consumers, tracker and policy review;
   isolated pinned dependency builds; record M2 uploads and release hashes.
   Review proposed public text and recheck each tracker before filing.
2. Measure changes to UI release settings independently of worker code.
   Keep the minimum verified configuration. Test cache identity, invalidation,
   counters and forced cold rendering. Profile rack and retained memory.
3. Replay clean source, compare matched release workloads, automate browser,
   adapter and geometry checks. Preserve raw evidence, document limitations
   and decide whether to retain each change. No editor expansion or M3.
