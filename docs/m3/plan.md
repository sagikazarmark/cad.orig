# M3 progress

Started on `main` at `f4940c7178e0fc3cf22cfefe08d85b85d485d7e2`.
Only `M2-coding-agent.md`, `M2.5-coding-agent.md`, `M3-coding-agent.md`
were untracked. Leave them, private inputs and all prior evidence alone.
Local development only. No upstream writes or publication.

| Priority | Checkpoint | Status |
|---|---|---|
| P0 | Baseline: review integration contracts, locked headless tests, existing release assets | 26 native tests, adapter and injected diagnostic checks passed; strict CSP expected failure |
| P0 | A: pin libraries, retire redundant glue, verify both applications, commit separately | `2422f71` passed; [all eight standalone replays](repros/README.md) in `ebb25ac` |
| P0 | B: shared rigid poses, versioned graph, editor, local gestures, plate demonstration | `4f7edb6`, acceptance and independent geometry passed |
| P1 | Inspection, interference and bounded reference investigation | `da12b9e`, `14f4bf1`; CLI contact and separation, browser measurements, STEP import and manual frame passed |
| Verification | Native/SDK/browser release, independent exports, paired workload, gestures and decision | [Release results](testing.md), [timing and memory](benchmarks.md), [scope and limitations](decision.md) |

For the [complete replay](testing.md), run `SOFTWARE=1 sh scripts/check3.sh`
in the configured developer shell. See the [five-minute demo](../../README.md#five-minute-assembly-tour)
and [decision](decision.md). The optional physical-display validation is outstanding.

Original stage checks inside `devenv shell`: `cargo test --locked --release -p dioxus-parameters
-p generators -p parameters -p cad-runtime`, `npm ci`, `python3 scripts/graphs2.py`,
`sh scripts/ui.sh forms studio`, `ENGINE=podman sh scripts/worker.sh`, then
`node scripts/{forms1,slices2,adapters25,assembly2}.mjs` (one at a time).
Final replay in clean source: `sh scripts/check25.sh`, `sh scripts/geometry25.sh`,
`node scripts/compat1.mjs`, paired `scripts/bench2.mjs` and M3-specific checks.
Use `scripts/verified.sh` for native kernel commands. Compare frozen M2.5,
checkpoint A and final release separately. See [M2.5 prerequisites](../m2.5/testing.md).

## Integration order after A

1. Keep Design format 1. Validate assembly v1 before migration. Preserve
   the original v1 generator for historical exports. Share f64 quaternion
   composition and semantic anchors between the UI, worker and CLI.
   Test the asymmetric notch and noncommuting angles as well as hole axes.
2. Isolate pointer projection and capture in the viewport. Keep document
   identity, cancellation, preview and history in Studio. Reuse local mesh
   indexes, freeze camera framing during gestures and keep per-device cache
   limits. Collect worker requests and cumulative GPU counters at both ends.
3. Gate inspection work on the plate acceptance test. Keep print placement
   independent, exercise both renderers and compare imported and generated
   geometry with independent readers. Label software and display limitations.
