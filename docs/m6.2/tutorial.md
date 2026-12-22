# Five minutes · four-hole plate

Use the [local build](testing.md). Open
[New Part](http://127.0.0.1:8785/studio/?parts&new). The example uses
millimetres. Include `mm` on lengths. There is no printer connection.

1. **Stock.** Choose **Rounded box**. Set width `100mm`, depth `60mm`,
   height `5mm`, radius `4mm`. Name it Plate and Apply. Fit if needed.
   The first two dimensions are already `width` and `depth`. Select
   `height` in Parameters. Set Name to Thickness and Symbol to `thickness`.
   Apply. Choose **Add parameter**, Name Inset, Symbol `inset`, Expression
   `8mm`. Apply.
2. **Drills.** Select Plate, then **Subtract**. Verify Target is Plate.
   Set Cutter source to **New Cylinder + placement**. Choose **Pattern
   this tool**. Leave **Make printable output** checked. Enter:

   |Field|Expression|
   |---|---|
   |diameter|`4.5mm`|
   |height|`thickness + 2mm`|
   |x|`inset - width / 2`|
   |y|`inset - depth / 2`|
   |z|`-1mm`|
   |pitch_x|`width - 2 * inset`|
   |pitch_y|`depth - 2 * inset`|
   |count_x and count_y|`2` each|

   Apply once. Expand **Tool frames**. Look for X ±42, Y ±22, Z −1.
3. **Edit.** Select `width`. Try `width /` in Expression; Escape discards
   the draft. Enter `120mm` and press Enter. X becomes ±52. Change
   `diameter` to `6mm`. Select Subtract, **Suppress**, then **Restore**.
   Check frame count and holes. Use Undo and Redo outside a text field.
4. **Save.** Projects → New local project. Name it, review local retention
   and confirm. Wait for **Saved locally**. Download a private backup.
   Reopen `/studio/?parts` on the same origin. History rows survive;
   previous Undo steps do not. Edit a value and wait for Ready.
5. **Digital output.** Choose Geometry **Solid**, then STEP, STL or
   3MF and **Download**. STEP uses part coordinates. The mesh prints
   translate the plate to positive coordinates. Prepare → Arrange all →
   Save plan. After another part edit, review and reconcile; place any
   changed copies again and inspect import warnings. No printer operation.

## Attended exercise · open

Use a disposable profile with synthetic data. Obtain consent; no screen
recording, personal identifiers or printer access. Start at the blank
canvas without this recipe visible. Give the participant a drawing with
the four dimensions, through diameter and edge inset. Ask them to build
it, widen it to 120, explain shared values, repair an incomplete
expression, undo an unwanted change, reopen, and identify the current
download. Ask what they would do if storage failed or Prepare requested
review. Repeat at 390 px with keyboard input. Stop after ten minutes
per size or on request. Record observations separately from automation.

|Size and task|Elapsed seconds|Errors and recovery|Assistance (verbatim)|Outcome / confidence|
|---|---:|---|---|---|
|Desktop| | | |Pending|
|Narrow| | | |Pending|

Count wrong operands, accidental sharing, unnoticed stale previews,
unintended loss and inaccessible controls separately. Verify the actual
files and reopen before marking success. No attended observations yet.
