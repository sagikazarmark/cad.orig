# M0.5 workload timing · M1 verification

The apparent phase overruns come from taking three independent medians.
For example, the [original table](../m0.5/evidence/workloads-table.md)
shows 487.7 ms solid + 3,870.1 mesh for a 4,233.8 ms native `vents100`.
The solid value came from row 35, the mesh and total from row 56. This
mixes different runs. There were three such cases across the two sweeps.

|Original batch case|Old row indices: solid / mesh / total|Apparent excess (ms)|Same row: solid / mesh / total (ms)|
|---|---|---:|---|
|Native vents100 normal|35 / 56 / 56|123.98|257.6 / 3,870.1 / 4,233.8|
|Native nuc7 fine|29 / 62 / 62|19.45|28.5 / 296.5 / 341.9|
|Chromium nuc7 normal|46 / 45 / 46|6.60|86.3 / 36.1 / 131.4|

I checked all 128 successful [original](../m0.5/evidence/workloads.json)
and 74 [additional](../m0.5/evidence/workloads-parts.json) samples, including
the recovery requests. No negative or nonfinite durations. The six phases
summed to `total` in every raw row (maximum absolute residual 0 ms in
Python). The original measurements and tables remain unchanged.

## Correction

[`scripts/workloads.py`](../../scripts/workloads.py) now checks the
accounting and reports one observed sample per target and request: sort
the three measured rows by total, take the middle row, and show its
zero-based index, solid, mesh and total. Ties retain input order. Total
medians are preserved; the phase columns now describe that sample.
`--summary` applies this reporting change to the archived JSON in memory.

[`model::workloads::run`](../../crates/model/src/workloads.rs) records
`stamps_ms` in order: start, after solid, mesh, packet, STEP, STL and GLB.
All readings use the same local clock within a sample (`Instant` elapsed
or worker `performance.now()`). Total spans first to last. Report creation,
JS copies, I/O, delivery and display remain outside. The harness rejects
backwards or nonfinite readings. Python checks adjacent differences and
the total against the reported phases when stamps are available.
Equal readings are possible: Chromium recorded 54 zero-duration phases
across the two archived suites, all packet, STL or GLB. Interpret those
as unresolved at the clock's precision. No time was added to force them
positive.

## Release rerun

I used an isolated copy of `0091218` with the two timing changes above,
the verified OCCT archives and cached worker dependencies. This isolates
the M0.5 harness from concurrent M1 API changes. Three workload unit tests
passed, including a deterministic clock with a repeated reading, a reversal,
NaN and infinity. Model Clippy with warnings denied and `rustfmt --check`
on the changed Rust file passed. Each target returned the three expected errors followed by
64 successful samples; all seven readings were monotonic per success and
the maximum absolute phase-sum residual was 0 ms. Chromium returned 23
zero-duration phases. The independent verifier passed all 128 generated
STEP/STL/GLB sets. The [timing extract](evidence/workload-timing.json)
contains the full sweep counts and all three repetitions of the three
affected requests on each target.

|Batch case|Native row: solid / mesh / total ms|Chromium row: solid / mesh / total ms|
|---|---|---|
|nuc7 normal|4: 14.9 / 20.0 / 38.4|45: 21.0 / 23.7 / 52.1|
|nuc7 fine|20: 28.2 / 216.5 / 277.7|62: 25.2 / 68.7 / 99.4|
|vents100 normal|56: 108.1 / 1,730.2 / 1,867.5|56: 157.5 / 1,583.8 / 1,816.3|

The first measured Chromium nuc7 still took 454.2 ms overall versus 52.1
and 44.4 later. Warmup exercises a coupon; it cannot guarantee a warmed
gauge path. Machine contention and code warmup were uncontrolled, so the
run supports the accounting check only.

Recheck the archived rows from the root with the [OCP environment](reference.md#reproduce-privately):

```bash
out/check05/bin/python scripts/workloads.py --summary
out/check05/bin/python scripts/workloads.py --parts --summary
```

For the rerun, use a separate directory under `out` so generated files
stay local. After `source out/env` and setting `LD_LIBRARY_PATH` as above:

```bash
mkdir -p out/recheck
git archive 0091218 Cargo.toml Cargo.lock rust-toolchain.toml crates scripts | tar -xf - -C out/recheck
cp --parents crates/model/src/workloads.rs scripts/workloads.py out/recheck/
cd out/recheck
sh scripts/verified.sh cargo test --release --locked -p model workloads::tests
sh scripts/verified.sh cargo build --release --locked -p model --example workloads
sh scripts/worker.sh
node scripts/workloads.mjs
../check05/bin/python scripts/workloads.py
```

This assumes the root's Node dependencies and pinned container prerequisites.
The recorded build copied `target/occt-cache` and the existing worker cache
into the isolated target directory and set `CARGO_NET_OFFLINE=true` for
the builds. Full samples are written to `out/workloads/runs.json` inside
that directory.
