# Prepare the five PS1 objects

Use a private local profile and the [localhost quickstart](../../README.md#local-quickstart).
Open [Gridfinity layout](http://127.0.0.1:8785/studio/?model=gridfinity-layout)
or import [the loose example](../../examples/gridfinity-layout.json). **Make a private
backup before saving a plan**: older Studio versions refuse project v2.

1. In Design the four bins sit in their baseplate. Choose **Prepare**.
   The first visit measures the print meshes. Choose **Bambu Lab A1**,
   5 mm edge and gap, then **Arrange all**. The five arrows show print
   turns. Check the [centered result](evidence/browser/arranged.png) against
   the table below. Download **Plate 1 · 3MF**.
2. Drag #4 a short way right into #5. Both downloads should disable and
   [report a collision](evidence/browser/collision.png). **Undo** restores
   one whole drag. **Esc** during drag cancels it. Move #4 up about 10 mm,
   then #5 up 8 mm. Both use `bin-3`; check each remains where you left it.
   Try **Duplicate**: one additional unplaced copy blocks all-plate export.
   Undo. **Remove** on a source copy excludes it until **Include**.
3. Select #2, **Rotate 90°**, enter X `25`, Y `155` and leave each field.
   **Validate**. Check [Perspective](evidence/browser/perspective.png)
   and **Bed view**. In the bed, focus a selected copy and use arrows
   (1 mm) or `r`. **Lock** pins a placement; **Fix angle** lets Arrange
   translate without turning it. **Reset pose** restores zero turn and
   free rotation at the current XY.
4. **Save plan**, agree to local storage, wait for **Saved locally**.
   **Private backup** includes the project, even inactive documents,
   trash and embedded STEP sources. Close the browser. Reopen
   [Studio without a model query](http://127.0.0.1:8785/studio/) on
   the same origin and profile. **Prepare** shows the stored poses.
   Download the edited plate. Returning to **Design** leaves the bins in
   their original cells. Change c's height in Design and revisit Prepare:
   export stays blocked until source review. Reconciliation keeps matching
   quantities and clears changed placements. Reset changed parts to one
   only if you intend to discard the superseded copies.
5. In Projects import [Two plates](../../examples/prepare-small.cadproject.json).
   The 150 × 150 × 256 mm test bed has 140² = 19,600 mm² usable;
   the five bounding rectangles total 20,959 mm² before spacing.
   At least two beds are necessary under this rule. Inspect the
   [3 + 2 split](evidence/browser/multi.png). **Partial** exports only
   the selected valid plate. **All plates · ZIP** contains both files.
   Extract first; open each separately. For manual edits try **+ Plate**,
   **Move to plate**, **Arrange current**, **Remove empty** and **Undo**.
6. Open [Modular subrack](http://127.0.0.1:8785/studio/?model=modular-subrack).
   Prepare → Arrange all leaves the [420 mm rail visibly unplaced](evidence/browser/oversize.png).
   The field study is restricted. Return to Design and select **Fit coupon**
   to prepare the four nominal specimens together.

|Physical object|Default lower left (mm)|Turn from print orientation|XY size after turn (mm)|
|---|---:|---:|---:|
|1 baseplate|18.5, 63|0°|126 × 84|
|2 a|149.5, 63|90°|41.5 × 83.5|
|3 b|196, 63|0°|41.5 × 83.5|
|4 c|149.5, 151.5|0°|41.5 × 41.5|
|5 d|196, 151.5|0°|41.5 × 41.5|

Group bounds: (18.5, 63) to (237.5, 193), center (128, 128).
The [edited example](../../examples/prepare-edited.cadproject.json)
records #4 Y 161.992 and #5 Y 159.369. Compare the
[world coordinates](evidence/geometry.json) on import. Follow the
[offline GUI card](3mf-compatibility.md#manual-card).
Both tested A1 GUIs recentered the edited group by −5.246 mm in Y.
Recheck margin, exclusions, process
and geometry independently. No slicing or printer connection is needed.

## Local files and CLI

In the [reader environment](testing.md), `just m5-cli` then
`RESULTS=out/prepare-handoff just m55-fixtures` reproduce the complete
set in a **fresh** directory. Check it with `sha256sum -c SHA256SUMS`
inside that directory. [Recorded hashes](evidence/SHA256SUMS).

|File under the destination|Use|
|---|---|
|`a1/plate-001.3mf`, `edited/plate-001.3mf`|Default and edited five-object geometry|
|`small/plate-001.3mf`, `small/plate-002.3mf`, `small/plates.zip`|Two single files and their archive|
|`shared.3mf`, `distinct.3mf`, `baked.3mf`|Three synthetic importer controls|
|`prepare-*.cadproject.json`|Private editable sources; keep separate from geometry|

For individual exports the native executable alone suffices. Use fresh
output directories. Substitute your browser backup for `$p` to replay it.

```sh
cad="${CARGO_TARGET_DIR:-target}/release/cad"
"$cad" prepare arrange examples/gridfinity-layout.json --printer a1 --edge 5 --gap 5 --out out/plan --json
p=out/plan/project.cadproject.json
"$cad" prepare inspect "$p" --json
"$cad" prepare validate "$p" --json
"$cad" prepare export "$p" --plate 1 --out out/one --json
"$cad" prepare arrange "$p" --bed 150 150 256 --out out/two --json
"$cad" prepare export out/two/project.cadproject.json --all --out out/both --json
```

Arrange can save an incomplete plan. Inspect `valid`, `diagnostics`,
`excluded`, `unplaced` and `partial`. `--review` on arrange explicitly
accepts reconciliation **and repacking**. If reconciliation would discard
copies, review in Prepare or use `--review --reset-changed` to reset changed
parts to one. Validation fails on incomplete
plans. The selected plate can be valid while the full plan is invalid.
Keep geometry local under the [distribution hold](../m1/distribution.md).
