# M6.45 · private walkthrough

Use a new browser profile and a loopback origin. Keep private project backups.
Open `/studio/?parts&new` from the [release build](decision.md). Without
`parts` there is no solid editor or in-context edit button. The dimensions
here are synthetic. Do not infer fit, strength or printability.

## From blank to a plate

1. Choose **Rounded box**. Use `140mm`, `130mm`, `5mm`, `5mm` for width,
   depth, height and radius. Apply. `/` focuses Find operation when outside
   an input. Filter history by label, type, symbol or ID. Select a row to
   see its inputs and consumers; the arrow buttons jump between them.
2. Choose **Parameter table**. Enter each symbol and expression in its own
   field, in order. Apply once. Leave both fields empty to skip a row.
   Expressions can refer to previous rows. Use Add parameter for an
   individual entry or custom label. Undo reverses the complete table.

   | Symbol | Expression | Symbol | Expression |
   |---|---|---|---|
   | foot | 12.5mm | clearance | 0.6mm |
   | across | 95mm | rows | 90.8mm |
   | offset | 0mm | inset | 8mm |
   | rail | 30mm | extra | 1mm |

3. Select the stock. **Subtract → New Cylinder + placement → Pattern
   this tool**. Set diameter `foot + 2 * clearance`, height
   `height + 2 * extra`, X `-across / 2`, Y `offset - rows / 2`, Z
   `-extra`, pitches `across` and `rows`, counts 2 and 2. Apply.
4. On that subtraction, repeat with diameter `5mm`, X `inset - width / 2`,
   Y `-rail`, pitches `width - 2 * inset` and `2 * rail`. Keep the height
   and Z formulas and 2×2 counts. Apply, then Fit. Click the **parameter**
   rows and apply each expression separately: `rows` → `90.85mm`,
   `offset` → `0.475mm`, `width` → `150mm`, `height` → `6mm`. The
   foot rows are −44.95 and +45.9 along Y. The attachment centres move
   from X ±62 to ±67. Check Tool frames against the signed coordinates.
5. To branch from the first subtraction, select it (f5) and add a new
   **Obround** subtraction using the second pattern's formulas. Width
   `5mm`, overall length `12mm` along Y, Z `-extra`, height
   `height + 2 * extra`. The round branch stays in history.
   Undo and Redo to compare. STEP volumes: 112862.126849 round and
   112022.126849 slotted, in mm³.
6. Choose **Projects → New local project**, wait for **Saved locally**.
   Download a project backup. Reopen on this origin. Review Prepare
   after edits; previous arrangements can be stale. Use the Inspector's
   format selector for STEP, STL and 3MF. STEP preserves assembly world
   poses. Print meshes use a separate placement on the bed.

## Inspect and edit

* **View · Quality** → High requests 1.25× device resolution with 4×
  MSAA. The budget limits resolution. Try Studio, Matte and Satin metal;
  orbit, toggle edges, compare Top and Perspective. Open the FPS badge
  during motion for actual backing size and CPU submissions. Fine mesh
  changes tessellation in a separate worker. Clip Z is an uncapped
  display cut. Isolate, axes, shadows and visibility never change exports.
  Remember display is explicit and local. Clipping, experimental shadows
  and the meter are session-only. Legacy reset clears the preference.
* **Preview valid drafts** is opt-in. The amber display label indicates
  a temporary result. Apply commits, Escape cancels. Edit a shared symbol
  for all consumers, or check Local copy for a field. In text fields,
  Ctrl/Cmd-Z belongs to the field. Outside them use Ctrl/Cmd-Z and
  Ctrl/Cmd-Shift-Z for part history. Finish IME composition before Apply.
* To try a [surface cutter](holes.md), use a separate `40mm × 30mm × 6mm`
  box. Choose Subtract → Surface hole. Confirm the reader requirement.
  Bind thickness to `height`; Z is the **underside**. Choose countersink,
  diameter `4mm`, clearance `0mm`, mouth `8mm`, included angle `90deg`,
  overrun `1mm`. The section should show 2 mm recess. Check the actual
  solid: the section cannot detect other cuts or a wrong reference.
  Use the cutter's row for dimensional edits. Recreate to change head
  family or through/blind mode. Keep ordinary Stepped/Tapered for raw
  tooling; their depths are measured from the extended tool top.
* With a saved local part select **New assembly from snapshot**, Duplicate,
  keep the copy's X at `20`, set Y to `160`, Apply. Select the copy,
  **Edit component**.
  Choose **Independent fork**, change width to `140mm`, Preview component.
  Review the highlighted part, subdued neighbours and world origins.
  Confirm, Undo and Redo. Reopen and check two widths, 150 and 140.
  For a common change choose Shared definition before forking. The source
  document remains separate. Only expressions and subtraction suppression
  are available here. For structural changes extract a copy and replace
  explicitly. If a member would disappear, cancel, detach its dependents
  in place and review before retrying. Never reassign a missing frame by guess.
* On failure retain the backup. Cancel or go back to dimensions. After
  a conflict save a separate recovery copy; do not overwrite another tab.
  Reload matched UI and worker assets together. For rollback use an
  earlier build on another origin, with a compatible **copy**. An M6.4
  reader will reject files containing `surface_hole`, including snapshots.
