# Bounded packing comparison

**Use the eight-candidate portfolio on explicit Arrange.** The default PS1
group now occupies 176.5 × 130.5 mm on one nominal A1. Its enclosing area
fell 19.1%, from 28,470 to 23,033.25 mm², matching the known witness.
The parts still occupy 20,959 mm². No optimality claim. The 150 mm bed
still needs two plates (3 + 2); 140² usable mm² cannot hold all five.
Opening, saving, validating, previewing and exporting preserve existing
poses. [Recorded placements](evidence/geometry.json).

The original area-first Edge is first and wins ties. All candidates use
the same bounded integer supports and restrictions. Repeat area-first with
a 4:3 landscape objective and with a longest-side objective (normal or
odd first turn). Repeat longest-side-first ordering with area or perimeter
scores (normal or odd first turn). Use an odd turn only if allowed and
feasible. Compare invalid placement, missing quantity, nonempty plates,
then sum of per-plate enclosing areas including fixed copies. Stable
occurrence and copy IDs break ordering ties. Keep locks, other plates on
Arrange current, inclusion, gap, rotations, height, exclusions, source
and quantity limits. No new runtime dependency or serialized strategy.

## Production replay

`just follow-packing` compiles the production planner by path into an
isolated native and wasm32 harness. [Measurements](evidence/packing.tsv)
are median and nearest-rank p95 µs, 50 release trials per valid input,
including plan clone and source checks, excluding kernel and rendering.
Each trial equals reversed input after restoring vector order. An isolated
checker also verifies uninflated rectangles, masks, locks and inventory.
Both targets match the [transcript](evidence/placements.tsv) on every
ID, plate, turn, XY, missing set and non-timing column. Pose rows give
case, method, copy, plate (0 for missing), quarter turns and XY in µm.
Combined deterministic transcript SHA-256:
`9f2ef0c05c41a1de54eb96be1a3305f2005fc6e189e1d3eacd8f4e06cb6b751a`.

The [17 original cases](../m5.5/packing-research.md) use the production
µm grid, with an explicit locked copy for the pin and a profile rectangle
for the keepout. Eight further cases use seed 20261222, 48 alternating
thin rectangles, 1–8 mm gaps, one fixed angle per four and a keepout.
Duplicate identity is rejected. Fixed-angle, oversize, 420 mm rail and
over-height controls keep their missing item. All placed plates pass the
independent final layout checks. Plate and missing counts tied throughout.
Eleven areas improved (cases 0, 1, 2, 9, 10, 18–21, 23, 24), thirteen
tied. Coupon enclosure changed from 35 × 97 to 35 × 93.7.

|PS1|Native median / p95 µs|Node WASM median / p95 µs|
|---|---:|---:|
|Edge|1.72 / 3.99|7.19 / 18.45|
|Portfolio|15.25 / 17.46|71.32 / 107.37|

Worst recorded portfolio p95: 1.732 ms native, 1.619 ms WASM.
There is a tradeoff: on case 24 the more compact valid plan gains a
predicted import hazard; cases 10, 17, 20 and 22 have hazards under
both methods. Destination risk is assessed separately and requires
acknowledgement. Inspect the estimate whenever the usable area is
asymmetric or contains obstacles. No automatic shift is written.
