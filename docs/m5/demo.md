# Six cells in Part Studio

Follow the [localhost setup](../../README.md#local-quickstart). Use the
same browser profile, host and port throughout. This is a private nominal
fit experiment. Keep projects, loose files, exports and backups local.

[Create menu](evidence/create.png) · [Desktop](evidence/desktop.png) ·
[360 px, dark](evidence/narrow.png)

1. **Start.** In Studio, choose **Create → Gridfinity → Gridfinity layout**,
   or [open the layout](http://127.0.0.1:8785/studio/?model=gridfinity-layout).
   Choose **Projects → New local project**, name it Drawer, call the
   document Original and review the storage prompt. Wait for **Saved
   locally**, then close the list. The 3 × 2 plate has six occupied cells:

   ```
   y=1    c   d   b
   y=0    a   a   b
          0   1   2   x
   ```

   Bin a spans two columns, b spans two rows. The last two share one
   recipe. The [bill of materials](../../examples/gridfinity-bom.json)
   contains four definitions and five physical copies, including the plate.
2. **Move.** Click c, press Right (collision) then Left (outside). Both
   leave the model unchanged. Remove c. Drag d left into the hole or select
   it and click the empty cell. Tab and Enter operate cell buttons. Arrows
   move the selected bin and R turns it in 90° steps while a cell has focus.
   Drag a long bin by either end: the grabbed cell stays under the pointer.
   The separate arrow and Rotate buttons work without a keyboard. Undo once
   to put d back and again to restore c. To see the long bin turn, remove
   c, select a and rotate. Duplicate keeps the same orientation when there
   is room for a copy. Undo both actions before continuing.
3. **Vary.** Projects → Duplicate document → Tall. Select c and press
   Height +. Only c should read 4 U. Compare with Original from Projects.
   Undo the change, enable **Edit all identical bins**, and press Column +
   to split both singles. Clear the checkbox before editing one again.
   The scope matches equal recipes at the time of the edit, including
   copies that became identical after earlier edits.
4. **Resume and fork.** Wait for Saved locally. Restart on
   [Studio without a model query](http://127.0.0.1:8785/studio/).
   Open Tall as an editable assembly. Its plate and four attachments
   are now ordinary v2 geometry. Edit its plate position. Changing or
   trashing Tall later leaves this fork intact. Use **Download private
   backup** for the whole project; Save JSON writes one design. See
   [recovery](../m4.5/recovery.md) before clearing site data.
5. **Copy snapshots.** In a separate session import the
   [sample project](../../examples/gridfinity.cadproject.json) via Projects.
   In **Six-cell layout** remove c, then choose **Copy Four pockets**
   to put a divided bin in the empty cell. A copied
   plate must contain the occupied cells. Edit a snapshot or its source
   independently. For a new bin use **Create → Gridfinity bin**; keep
   `PS1`, set width/depth in cells and height in 7 mm units. See
   [dimensions and limits](profile.md). The optional lip adds 3.8 mm.
6. **Export Original.** Full STEP and GLB show the world assembly.
   For an individual copy select, for example, Gridfinity bin (bin-3)
   and 3MF. Its bed bounds are 41.5 × 41.5 × 24.8 mm. The full 3MF uses
   a single 354 mm row with gaps, too wide for a 256 mm bed. All files
   ZIP includes editable input, BOM text and JSON, plus local part files.
   Bed size alone cannot establish printability.

## CLI equivalent

In the development shell, use a fresh output directory:

```sh
just m5-cli
cad="${CARGO_TARGET_DIR:-target}/release/cad"
mkdir -p out
work=$(mktemp -d "$PWD/out/drawer.XXXXXXXX")
layout=examples/gridfinity-layout.json
"$cad" list --json
"$cad" schema gridfinity-bin
"$cad" defaults gridfinity-bin --preset Divided
"$cad" validate "$layout" --json
"$cad" quantities "$layout" --json
"$cad" materialize "$layout" >"$work/assembly.json"
"$cad" interference "$layout" --json
"$cad" generate "$layout" --out "$work/set"
"$cad" inspect "$work/set/assembly.step" --json
"$cad" project list examples/gridfinity.cadproject.json
"$cad" project pack "$layout" examples/gridfinity-bin.json examples/gridfinity-baseplate.json --out "$work/project"
```

See [project exchange](../m4.5/format.md) for extraction and
[testing](testing.md) for the automated run.
