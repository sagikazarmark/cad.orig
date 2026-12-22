# Import positions and independent editing · 22 December 2026

**Keep distinct Core mesh objects, one transformed build item per copy,
one file per plate.** Keep the editable plan separately. Check the destination
bed even after a clean import estimate. The two desktop applications can
move a complete group across a fixed exclusion.

## What Prepare predicts

For each nonempty file take the union of included objects' manufacturing
bounds after their print basis and allowed Z quarter-turn. The writer puts
each rotated minimum at its saved lower-left XY and seats Z at zero. Use
the measured high minus low extent for the group, before rounding. For
each horizontal axis the estimated translation in mm is
`(physical_bed_size − group_min − group_max) / 2`. The physical bed starts
at (0,0). Neither the usable rectangle nor any exclusion moves. A lock
constrains Arrange; a downstream importer cannot see that lock.

The [shared checker](../../crates/generators/src/prepare.rs) runs the same
source and translated tests on outward-rounded µm rectangles. Boundary
contact is allowed (numerical tolerance 10⁻⁸ mm); pairwise differences
use integers because a common shift cancels. It preserves bed height,
restricted part, inventory, orientation, revision and coupon checks.
`invalid_source` takes precedence over `import_risk` and
`no_risk_detected`. Stale or malformed projects can fail before prediction.
This model assumes a single import into an empty matching bed. Project
loading, additional files, other profiles and importer versions can differ.

**Preview import** offsets the 2D copies. **Show original** restores them.
Fields, plan, history, file transforms and project versions stay unchanged.
The [warning](evidence/risk.png) lists affected plates, copies and reasons;
[390 px view](evidence/risk-narrow.png). A risky file requires explicit
acknowledgement. The ZIP checks every nonempty plate; a valid safe partial
plate remains available independently. Changing selection, editing a pose
or profile, undoing or reopening clears acceptance. Source errors still
block the affected export. The browser test checks the actual screen
translation, restoration, both downloads and cancellation of acceptance.
The [native controls](evidence/risk-report.json) include a safe selection
on a mixed-risk plan. The test also covers an unplaced copy elsewhere.

```sh
target/release/cad prepare predict examples/prepare-edited.cadproject.json --plate 1 --json
```

For a reproducible warning, use a copy of that synthetic project; set
`documents[0].plan.profile.name` to `Custom` and `keepouts` on that
profile to `[[20000,58000,500,500]]` (µm). The original plate starts at
Y=63; after the shift it starts at 57.754 and intersects exclusion 1.
`prepare export FILE --plate 1 --out NEW` or `--all` refuses it. Adding
`--accept-recentering` permits the **original** positions. Moving the
exclusion to Y=64000 µm instead invalidates the source, including with
the flag. Use `predict --plate N` to inspect just one file; the usual
plan report includes a whole-plan prediction and `partial` separately.

## Linux desktop evidence

[Bambu Studio 02.09.02.65](evidence/bambu.json) ·
[OrcaSlicer 2.5.4](evidence/orca.json) ·
[Core contract, release source and profiles](../m5.5/3mf-compatibility.md).
Rechecked the tagged `Plater.cpp` centering paths (13553 / 10020) and
`bbs_3mf.cpp` instance splitting (~2420 / 2143). Both official AppImages
were hash-checked. Isolated Xvfb and bubblewrap, disposable HOME, no
network or printer access. For each file: File → New Project, Open
Project or Add, then Save Project As. No arrangement, orientation, repair,
multipart or dimension conversion was requested. Bambu reported importing
geometry and color only. Each matching save confirmed the profile polygon,
height 256, one plate and no vendor bed exclusions. `PS150` inherits the A1
0.4 preset with a 150 × 150 polygon for this test only.

|Pinned input|Items|GUI XY change in mm, both applications and both routes|
|---|---:|---|
|Saved A1 on A1|5|0, 0|
|Edited A1 on A1|5|0, −5.246|
|Small files 1 and 2 on PS150|3, 2|0, 0 each|
|Small files 1 and 2 on A1|3, 2|+53, +53 each|
|Distinct / shared / baked keys on A1|3 each|+62.5, +71.5 each|

These are the [pinned synthetic files](../m5.5/evidence/SHA256SUMS);
the new [Arrange output](evidence/arranged.png) has separate
[native/browser geometry evidence](evidence/geometry.json). The desktop
CLI controls (`--arrange 0 --orient 0 --info --export-3mf`) preserved
positions. The matching GUI observations agree with Rust for every PS1
item's world minimum within 0.001 mm. The independent reader composes
external component and item transforms, checks positive determinant,
printability, membership, seating, bounds, counts, bijective vertex match
and oriented triangle multiplicities modulo renumbering. Maximum recorded
error on the A1 import routes: 0.00000526 mm. Vendor saves are local test
observations only. Portable inputs undergo strict lib3mf 2.5.0 and direct
package checks. Native and WASM tessellation can use different diagonals;
cross-target checks compare all vertices, volume, triangle count and closed
oriented topology independently.

### Single-object edits

After startup import of edited A1, a separate canvas drag changed only
`part-004`: Bambu (−18.077649, +0.707107), Orca (−17.655177, −0.000006)
mm. Fresh Open runs selected that single bin and set uniform scale to 110%.
Both saved 45.65 × 45.65 × 27.28 mm from 41.5 × 41.5 × 24.8 with XY
minimum change (−2.075, −2.075). All four siblings including `part-005`
retained shape and position. [Bambu panel](evidence/bambu-scale.png).

For **each** key encoding, Open scaled item 3 (rotated) from 12 × 18 × 5
to 13.2 × 19.8 × 5.5, minimum change (−0.6, −0.9); Add scaled item 2
from 18 × 12 × 5 to 19.8 × 13.2 × 5.5, change (−0.9, −0.6). All stayed
seated. The other two objects retained every world vertex and oriented
face within tolerance. Orca still leaves the third shared name blank
([panel](evidence/orca-scale.png)). The distinct PS1 names survived.
Uniform scaling establishes independence for that operation only.

Initial automated scale attempts that left objects unchanged failed the
saved-file comparison. Recalibration used explicit field focus and slower
input, then fresh runs. Negative tests also reject a scaled sibling, wrong
target, missing object, nonuniform change, shifted sibling, vertex damage,
flipped winding and invalid transforms. For manual replay inspect names
and bed first, deselect all, select only the target, enable uniform scale,
enter 110 and save a separate project. Inspect all siblings against the
original. Stop before any slicing or printer operation.
