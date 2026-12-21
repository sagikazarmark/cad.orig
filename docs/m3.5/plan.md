# M3.5 stabilization plan · 2026-12-21

Start `973d7608325a55e2a2b87afb2b01a58aca849523` on main, clean tracked
tree; M2, M2.5 and M3 coding-agent handoffs untracked. Preserve those,
private inputs, pins, archive and redistribution restrictions. Bare shell
lacked python3; `devenv shell -- python3 scripts/summary3.py` reproduced
the 1358 ms tail and rising UI capacity. Existing dist passes all archived
M3 asset hashes. Freeze it as a unit. NixOS 26.11 x86-64, Ryzen 5 5500,
powersave, RTX 3060 595.112.07 display inactive, tty, Chromium 157,
Rust 1.100.1, bindgen 0.2.130, Python 3.13.18, Node 24.22.3, Podman 6.1.4.

1. Profile UI live allocations in a separate build. Compare inverse cycles
   on attached, reference-free and repeated synthetic STEP documents;
   include cancellation, history and replacement controls. Predeclare
   plateau: between equal-state checkpoints 200 and 1000, absolute net
   live change ≤64 KiB and ≤256 allocations **and** no repeatable positive
   linear trend. Investigate sustained growth even below those thresholds.
   Capacity and JS heap alone are inconclusive. Test fixes against controls.
2. Audit save/export, exercise independent readers and sentinel, warn
   before source-bearing downloads. Test limits, hierarchy and recovery.
3. Freeze clean candidate separately. After builds, replay matching
   release pairs, alternating order, 20 matched clearances each way in
   isolated caches, warm-up excluded. Report nearest-rank p95 (1 s).
   Separate historical workload, motion and idle pacing, per-view CPU
   submission p95 (33 ms), virtual, software and physical results.
4. Search upstream ledgers, issues and PRs, isolate suspected defects in
   standalone consumers before any public report. Never send project data.
5. Replay clean check3 with software and no SMOKE, geometry and browser
   matrix. Archive raw evidence, limitations and timed human checklist.
   Hold for data loss, manufacturing errors, unsafe disclosure or unbounded
   routine retention; decide on M4 without starting it.
