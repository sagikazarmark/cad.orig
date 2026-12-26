# M9.0 · directed dimensions

From the repository root in the development shell, with `rustc`, the
`wasm32-unknown-unknown` target and Node available:

```sh
sh experiments/m9/solver/run.sh
```

The script compiles each engine separately with standalone `rustc`, checks
both targets and leaves four binaries and `results.jsonl` in a fresh
`out/m9-solver.*` directory. Rerun `node experiments/m9/solver/check.mjs DIR`
on that directory to repeat just the checks and measurements. The engines
are first-party Rust using the toolchain standard library. The reader uses
Node built-ins. No external solver, package installation, Cargo changes or
new third-party runtime license. Existing distribution restrictions apply.

## What this tests

Both experiments solve [drawing 1](../fixtures.md) as scalar differences
`x[b] − x[a] = d` in mm, including a fixed zero datum. A dimension edit
replays the same rows with a changed width from a displaced seed. AB is
directed along +X and BC along +Y. These signs select the solution branch;
reject a collapsed or reversed result. Width inputs must be finite and
within 0.1–1000 mm inclusive, even for the separate free-circle probe where
width is unused. This experimental bound follows solid v1 primitive spans.

* **Propagation (default):** join two components by translating all scalars
  in one of them until the new equation holds. Track paths to component
  roots for cycle diagnostics. At most 10 rows × 8 scalar visits for merges.
* **Elimination (`--cfg elimination`):** insert rows in order into a dense
  echelon basis, pivot on the first remaining nonzero coefficient, then
  back-substitute. At most 10 rows × 8 pivot checks × 9 entries plus
  28 back-substitution terms. The incidence structure keeps nonzero pivots
  at ±1; provenance masks combine by XOR as repeated path edges cancel.

Both use fixed arrays, binary64 and a final check of all original residuals
against `1e-7` mm. There is no iteration to convergence. Free components
preserve the seed of their highest-numbered scalar. Remaining DOF is the
number of active scalars minus the independent row count. The circle has
three active scalars and no rows. In a cycle the first independent rows
win; report later consistent rows as redundant and inconsistent cycles by
their participating IDs. This gives one witness per offending row, with
no search for all possible repairs.

## Numeric ABI

`probe(case: u32, width: f64, field: u32) -> f64` recomputes from scratch
on each call. There is no shared scratch state or accepted document.

| Case | Constraints |
|---|---|
| 0 | Fix A.x, A.y; horizontal AB, CD; vertical BC, DA; AB width, BC height 50 |
| 1 | Free circle, seed `(68,15,4)` |
| 2 | Case 0 plus duplicate AB width |
| 3 | Case 2 plus AB width + 1 |
| 4 | Case 0 plus DC width + 1 (indirect conflict) |
| 5 | Case 0 without BC height; D.y stays at seed 47 |
| 6 | Circle at `(width−12,15)` with diameter 8; bits 0–2 are x, y and radius |
| 7 | Case 6 plus redundant radius 4 (bit 3) |

| Field | Result |
|---|---|
| 0 | 0 solved, 1 solved with redundancy, 2 conflict, 3 bad input, 4 numerical or orientation failure |
| 1 | Remaining DOF, −1 on rejection |
| 2 | Redundant row IDs as a bit mask |
| 3 | Conflicting row IDs as a bit mask |
| 4 | Maximum absolute residual in mm against the independent solution, −1 if unavailable |
| 5–12 | A.x, A.y, B.x, B.y, C.x, C.y, D.x, D.y; circle uses the first three slots for centre x, y and radius |

Unused or rejected coordinates are zero-filled; only statuses 0 and 1
provide geometry. Unknown fields return −1. IDs are local to the fixture:
bits 0–7 in the order of case 0, bit 8 for the duplicate or DC dimension,
bit 9 for the final conflicting AB. Thus case 3 should give redundancy
256 and conflict 576; case 4 should give conflict 368 including both
verticals. These diagnostic IDs have no persisted meaning.

## Reading the evidence

The reader checks all fields against independent expected arrays, including
the 80→100 edit, a replay after failures, and 32 repeat evaluations per
input on each target. Compare widths 0.1 and 76.34 with their nominal
coordinates to `1e-7` mm; other fixture values admit exact results.
Require exact native/wasm agreement within each engine. `checks` records
`[case, width as text, report]`. `bytes` measures each entire stripped
artifact, including the native CLI and standard library code. Compare
engines within each target.

The timing loop alternates 80 and 100 and reads C.x (field 9) once per
solve. After 10 warmup batches, `median_ns` and `p95_ns` summarize 101
batch means of 1,000 calls each. Native uses `black_box`; wasm includes the
Node call boundary. These are warm solver costs. Worker transfer, document
evaluation, editing, geometry generation, rendering and cancellation are
outside the measurement.

The study covers directed axis distances only. It cannot establish general
Euclidean distance constraints, arbitrary-angle geometry, nonlinear branch
selection, a drag policy, or sketch-scale performance beyond these bounds.
Neither engine changes history, project data, or production code.
