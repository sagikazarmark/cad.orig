# µcad 0.7.1 in the browser

Run `just model-forms-m5-wasm` with the checkout's pinned Rust, WASM and
Node tools. Set `CHROME` to an existing Chromium executable to skip the
Playwright download. The recipe produces two private builds with the same
catalog and configuration reader.

**Offline file:** open `target/mucad-0.7.1/mucad-preview.html` directly in
Chromium. It works from a fresh browser without a server or prior page load.
Keep a copy of this HTML beside the JSON files you want to reopen. Rebuilding
overwrites the HTML under `target/`. The HTML includes executable code and
the reviewed model sources; only open a trusted build. Keep it private
pending distribution and licensing review.

**Local development site:** to serve the separate assets instead, run:

```sh
python3 -m http.server 8081 --bind 127.0.0.1 --directory target/mucad-0.7.1/site
```

Open <http://127.0.0.1:8081/>. After the first preview, disconnect and
change **Plate width** to 100 mm. Try `-`, `0`, `12`, **Compact**, then
**Reset**. Switch **Model** to **Tubular spacer**, set **Bore diameter**
to 21 mm and recover with **Long**. Switching models discards edits and
starts the selected model at its defaults. The development site needs the
server at first load, on reload and when restarting the compiler worker.
The offline file embeds both WASM binaries, JavaScript and styles.

For **Polygon standoff**, change **Number of sides** from 6 to 3, then set
**Radius to corner** to 6 mm. A triangle that size has 3 mm from its
center to each flat. The 6 mm bore would leave no material there. Clear
**Through bore** to make a solid triangle, or increase the radius to
8 mm to leave a 1 mm wall. Try **Solid square** and **Drilled octagon**.

For **Socket insert**, keep **Bore size** at 10 mm and set **Outer diameter**
to 14 mm. The default **Hexagonal** bore fits. Choose **Square** under
**Bore shape**: the corners now extend beyond the outside wall. Choose
**Round** to restore a valid preview. Bore size measures the distance
across opposite flats for polygons and the diameter for a circle.

For **Drill guide**, set **Hole spacing** to 37.5 mm and clear **Two holes**.
The spacing field disappears and a single centered hole replaces the pair.
Download the JSON and reopen it. Check **Two holes** to restore the saved
spacing. With the default block and hole sizes, spacing must be 8–50 mm
to leave 2 mm between the holes and at each end.

For **Slotted plate**, drag **Slot angle** through zero or type `-22.25`.
Positive angles turn counterclockwise in the top view. The slider moves
in 0.5° steps and the text field accepts finer values. At the default
slot dimensions, `80` leaves too little material along the long edges.
Choose **Clockwise** for a valid −45° slot.

For **Square tube**, pin the default preview and change **Wall thickness**
from 2 to 3.125 mm. **Inside width** decreases from 16 to 13.75 mm because
both walls grow inward. Choose **Top** and check **Overlay pinned edges**
to see the opening shrink while the outside stays 20 mm wide. Set
**Outside width** to 8.25 mm for the smallest allowed opening (2 mm).
At 8 mm the preview is rejected.

For **Recessed frame**, pin the default preview and increase **Rim width**
from 6 to 8 mm. The recess narrows from 48 to 44 mm. The opening depends
on the recess, so it narrows from 40 to 36 mm. Choose **Top** and check
**Overlay pinned edges** to see both changes. Now increase **Ledge width**
to 5.125 mm. Only the opening narrows again, to 33.75 mm.

For **Open tray**, pin the default preview and change **Wall thickness**
from 3 to 5 mm. The floor shrinks from 74 × 44 mm to 70 × 40 mm.
**Floor area** drops from 3,256 to 2,800 mm² while the outside dimensions
stay the same. Choose **Compact** for a 24 × 25 mm floor, exactly the
600 mm² minimum. Reducing **Outside depth** to 30 mm takes it below
the limit.

For **Square bin**, pin the default preview and increase **Outside height**
from 43 to 53 mm. The floor stays 50 × 50 mm. **Capacity** measures the
space up to the rim and grows from 100,000 to 125,000 mm³. **Mesh volume**
measures the material in the walls and floor and grows by 6,360 mm³.
Choose **Small bin** for exactly 10,000 mm³ of capacity. Reducing the
height from 28 to 27.999 mm takes it below the minimum.

The read-only dimensions below the inputs show each calculation and update
with every accepted preview, including undo, variations and restored pins.
Dashes replace the values while an edit is pending or invalid. Saved files
contain only the inputs for each model. Reopening a file recalculates the
dimensions.

## Size a square tube by its opening

On the default **Square tube**, enter `17.25` in **Minimum inside width
(mm)**. Choose **Set width** to widen the outside from 20 to 21.25 mm
with 2 mm walls. **Undo**, select **Wall**, then choose **Set thickness**
to get the same opening with a 20 mm outside width and 1.375 mm walls.
Both choices keep the tube 40 mm long.

Enter at least 2 mm with up to three decimal places. **Width** finds the
smallest outside width that fits. **Wall** finds the thickest walls that
fit. The step is 0.001 mm per wall, so the opening changes by 0.002 mm.
For example, a 17.125 mm target at 20 mm outside width gives 1.437 mm
walls and a 17.126 mm opening. Applying a suggestion makes one undoable
edit. Saved configurations contain the resulting dimensions only.

## Size a recessed frame by its opening, recess or both

The **Opening width** measures the square hole through the ledge. The
**Recess width** measures the larger pocket above it. Use **Size by** to
choose which width matters for the fit.

### Fit the through-opening

On the default **Recessed frame**, leave **Opening width** selected and
enter `44` in **Minimum opening width (mm)**. All three choices give a
44 mm opening. Use **Undo** between choices to start each one from the
same 60 mm frame.

| Adjust | Suggested change | Outside width | Recess width |
| --- | --- | ---: | ---: |
| Width | Increase outside width to 64 mm | 64 mm | 52 mm |
| Rim | Narrow the rim from 6 to 4 mm | 60 mm | 52 mm |
| Ledge | Narrow the ledge from 4 to 2 mm | 60 mm | 48 mm |

Choose **Ledge** to keep an existing pocket the same size. Choose **Rim**
to keep the ledge width, or **Width** to keep both the rim and ledge.
Enter at least 4 mm with up to three decimal places. The tool finds the
smallest outside width or widest rim or ledge that meets the minimum,
in 0.001 mm steps. The 5 mm recess depth and 3 mm ledge thickness stay
fixed. Applying the suggestion makes one undoable edit.

### Fit an insert in the recess

Select **Recess width** under **Size by**. On the default frame, enter
`50.25` in **Minimum recess width (mm)**. Choose **Set width** to widen
the frame to 62.25 mm. Or **Undo**, select **Rim** and choose **Set rim**
to keep the frame 60 mm wide and narrow the rim to 4.875 mm. Both options
keep the 4 mm ledge and produce a 42.25 mm through-opening.

The smallest recess the model permits is 6 mm: a 4 mm opening plus a
1 mm ledge on each side. The current ledge can require more space. For
example, requesting a 6 mm recess by adjusting **Width** on the default
frame gives a 12 mm recess because the two 4 mm ledges need 8 mm. The
suggestion shows both widths and flags when the opening sets the limit.

### Fit both widths within a fixed frame

Select **Recess and opening** under **Size by** to keep the outside width
fixed. On the default 60 mm frame, enter `52` for **Recess** and `46` for
**Opening**. **Set rim and ledge** changes the rim to 4 mm and the ledge
to 3 mm in one undoable edit.

Enter minimum widths with up to three decimal places: at least 6 mm for
the recess and 4 mm for the opening. The tool finds the widest rim that
fits both, then the widest ledge that still leaves the requested opening.
Check both suggested widths before applying. For example, entering `48`
for both gives a 50 mm recess because the opening needs a 1 mm ledge on
each side. On a 60 mm frame, the largest recess is 58 mm and the largest
opening is 56 mm.

Each mode remembers its own inputs while you edit. Switching modes leaves
the geometry alone. Only the active targets apply when you submit an edit.
Saved configurations contain the three frame dimensions. Reopening one
starts with **Opening width** and a blank target.

## Size an open tray by floor area or inside dimensions

### Fit a floor area

On the default **Open tray**, enter `3500` in **Minimum floor area (mm²)**.
Choose which dimension to adjust, then press Enter in the target field or
use the **Set** button. Starting from the same 80 × 50 mm tray with 3 mm
walls, each choice gives a different way to fit at least 3,500 mm²:

| Adjust | Suggested dimension | Usable floor area |
| --- | ---: | ---: |
| Width | 85.546 mm | 3,500.024 mm² |
| Depth | 53.298 mm | 3,500.052 mm² |
| Wall | 1.983 mm | 3,500.149156 mm² |

Width and depth give the smallest outside dimension that fits. **Wall**
keeps the outside dimensions fixed and finds the thickest walls that fit.
The floor shares the wall thickness. The tray stays 20 mm tall.

Enter at least 600 mm² with up to three decimal places. The suggestion
uses 0.001 mm steps and updates as you edit the tray. **Undo** restores
the previous dimensions so you can try another option with the same
target. The target and choice stay out of downloaded configurations.

### Fit a rectangular item

Under **Size by**, choose **Inside dimensions**. Enter the minimum
**Width** and **Depth** in millimetres, including any clearance you need.
With **Outside size** selected, `84.125` × `54` and the default 3 mm walls
give a 90.125 × 60 mm tray with 4,542.75 mm² of floor space. **Set width and
depth** changes both outside dimensions together. **Undo** restores both
in one step. The wall and floor thickness and the 20 mm height stay fixed.

Enter positive lengths with up to three decimal places. Each outside
dimension rounds up to the next 0.001 mm if necessary and must be at
least 20 mm. Check the suggested inside measurements before applying.
If the resulting floor is smaller than 600 mm², increase either target.
The tray can be up to 160 mm wide and 120 mm deep.

If the tray must fit an existing space, choose **Wall** under **Adjust**.
On the default 80 × 50 mm tray, enter `76` × `44` and choose **Set
thickness**. The walls and floor shrink to 2 mm, leaving 76 × 46 mm
inside. The width sets the limit here. With `40` × `42`, the depth
sets the limit and the thickest walls that fit are 4 mm.

Switching back to **Floor area** restores its previous target and choice.
Both sets of targets stay in the editor. Reopening a saved tray starts
with **Floor area** and blank targets.

## Size a square bin by capacity or inside dimensions

### Fit a minimum capacity

With the default **Square bin**, enter `125` in **Minimum capacity (mL)**
below the calculated dimensions. The proposed outside height is 53 mm.
Choose **Set height** or press Enter to apply it. The width stays 56 mm
and the walls stay 3 mm thick. **Undo** restores the 43 mm height.

If the bin must stay 43 mm tall, choose **Width** under **Adjust** after
undoing the height edit. Keep the 125 mL target. **Set width** changes
the square base to 61.902 × 61.902 mm and gives 125.001344 mL. The
height and wall thickness stay fixed.

If the outside dimensions are fixed, choose **Wall**. The tool finds the
thickest walls and floor that leave at least the requested capacity.
On the default 56 × 56 × 43 mm bin, enter `90` and choose **Set thickness**.
The walls and floor grow from 3 to 3.985 mm, leaving 90.002958 mL. A
thickness of 3.986 mm would leave less than 90 mL. The 1 mm minimum
thickness limits this bin to 122.472 mL.

Enter at least 10 mL, with up to three decimal places. If a target is too
large, the hint shows the maximum for the selected dimension. The tool
uses 0.001 mm steps, rounding height and width up or wall thickness down.
If the bin holds more than the target even at the smallest outside
dimension or thickest wall, the suggestion stops at that limit.

Typing a target or switching dimensions leaves the design untouched.
The suggestion updates with each accepted preview. Applying it sends
one edit through the usual form and compiler checks. If the preview
fails, **Restore last valid** recovers the previous design. The target and
dimension choice stay in this editor through undo and redo. Saved files
contain the resulting dimensions only.

### Fit an item in a square bin

Under **Size by**, choose **Inside dimensions**. Enter the minimum
**Width** across the square base and the minimum **Height** from the
floor to the rim. Include any clearance you need. With **Outside size**
selected, `60` mm wide and `45` mm high gives a 66 × 66 × 48 mm bin with
the default 3 mm walls. It holds 162 mL. **Set width and height** changes both outside
dimensions in one undoable edit and keeps the wall and floor thickness.

Enter positive lengths with up to three decimal places. Outside width
ranges from 20 to 120 mm and outside height from 10 to 100 mm. The
suggestion shows the resulting inside dimensions and capacity. If the
bin would hold less than 10 mL, increase either target. Switching back
to **Capacity** restores its previous target and adjustment. Reopening
a saved bin starts with **Capacity** and blank targets.

Choose **Wall** to keep the outside width and height fixed. On the
default 56 × 56 × 43 mm bin, enter `52` for **Width** and `40` for
**Height**. **Set thickness** gives 2 mm walls and a 2 mm floor. The
52 × 52 × 41 mm interior holds 110.864 mL.

On both models, **Wall** finds the thickest walls and floor from 1 to
8 mm in 0.001 mm steps. The hint explains when the tray's 600 mm²
floor minimum or the bin's 10 mL capacity minimum limits the thickness.
Switching between **Outside size** and **Wall** keeps the two targets.
Only applying a suggestion changes the model.

## Undo and redo

Use **Undo** and **Redo** beside **Parameters** to move through up to 20
accepted changes. Outside text fields and selects, press **Ctrl+Z** to
undo and **Ctrl+Shift+Z** or **Ctrl+Y** to redo. On a Mac use **⌘Z**
and **⇧⌘Z**. A slider drag counts as one change, even if several previews
finish during the drag. Presets and **Reset** also participate.

History pauses while an edit is pending or invalid. Correct the input
or use **Restore last valid** to resume. A different accepted design
clears the redo steps. Each step retains the checked scene and its complete
parameters in memory. Navigation keeps the camera and comparison pin,
works with the compiler stopped, and updates the configuration available
for download. Opening a configuration, switching models or reloading
starts a fresh history.

## Keep named variations

Under **Variations**, enter `Original` and choose **Save** or press
**Enter**. Change **Plate width** from 80 to 100 mm and save `Wide`.
Choose **Pin** beside `Original` to see the differences while keeping
the wider plate on screen. **Unpin** clears that comparison.

**Apply** brings back a variation as one undoable edit, keeping the camera
and pin. It reuses the checked mesh and all parameters, including hidden
values. A variation stays available even after it leaves the undo history.
Removing one leaves the current design, undo history and pin intact.

Each editor holds up to six distinct designs in memory. Names must be unique
after trimming spaces and ignoring case. Saving, applying and pinning need
a current preview. Opening a configuration or switching models asks before
clearing the list. Closing or reloading the page loses all variations.
To keep a design, apply it and choose **Download JSON**. The file contains
only that design's parameters and catalog identifiers.

## Compare two previews

On the default mounting plate, choose **Pin for comparison** under
**Preview measurements**, then set **Plate width** to 100 mm. The table
shows the pinned measurements and the change from that preview: +20 mm
in X and +6,000 mm³ in volume. Changes use the unrounded mesh measurements
and display two decimal places. The parameter list also shows changes
that leave those measurements unchanged, such as rotating a slot or
changing the stored spacing on a single-hole drill guide.

Choose **Top** and check **Overlay pinned edges**. The pink outline shows
the 80 mm plate and its bore at X = 68 mm. The solid shows the 100 mm
plate with its bore at X = 88 mm. Each bore stays 12 mm from the right
edge. On **Slotted plate**, compare 30° with −30° to see a change that
leaves the bounding dimensions and volume unchanged.

The overlay draws the pinned mesh's feature edges through the solid in
every view. **Edges** controls the current solid separately. Picking,
measurements and **Fit** use the current solid, so a larger reference
can extend beyond the view. Zoom out or change orientation to inspect it.
The overlay pauses with comparison, follows a replacement pin and turns
off when you clear the pin. It works with the compiler stopped.

To compare a saved design, download the 100 mm plate, reset to 80 mm,
then select the downloaded file with **Compare JSON**. The filename appears
above the table. The saved design is the reference, so X now shows −20 mm
and volume shows −6,000 mm³. Your inputs, displayed mesh, camera and undo
history stay in place.

The file must match the current model and its catalog fingerprint.
The browser checks the parameters and compiles the saved design locally
before replacing the pin. A failed check keeps the previous pin. Another
file selection, an edit, undo, redo or a manual change to the pin supersedes
a pending comparison.

Choose **Restore pin** to apply the pinned parameters and checked mesh as
one undoable edit. In the example above the width returns to 100 mm.
**Undo** brings back the 80 mm plate. Restoring keeps the camera and pin,
clears any redo steps and works with the compiler stopped. It is available
when the current preview is valid and any parameter differs, including a
hidden value. **Update pin** does the reverse: it replaces the reference
with the current preview. **Clear pin** removes the reference.

The pin retains one checked scene, its parameters and an optional file
or variation name in memory, even after the design leaves the 20-step
history. Comparison pauses while an edit is pending or invalid and resumes
after a valid edit or **Restore last valid**. Opening a configuration with **Open JSON**,
switching models or reloading clears the pin and history. Downloads contain
only the current configuration.

## Recover from an invalid edit

Set **Plate width** to 100 mm, wait for **Preview current**, then enter
`12`. Choose **Restore last valid** in the status bar. This replaces all
inputs with the values behind the displayed mesh, including any hidden
parameters. Width returns to 100 mm. **Reset** would return to the
catalog default of 80 mm.

Restore is available after a blocked or rejected edit when a previous
preview exists. It discards unfinished input and cancels any pending file
opening. The form validates the restored values under a fresh draft ID
and reuses the accepted scene. Downloads work again even if the worker
has stopped. The next valid edit starts a new worker if necessary.
Switching models or reloading clears this in-memory recovery state.

## Save and reopen parameters

Set **Plate width** to `100.125` and wait for **Preview current**. Choose
**Download JSON**. Switch to the spacer, then use **Open JSON** to select
`mount.mucad-config.json`. The plate opens at the saved width. **Reset**
restores the catalog default of 80 mm. Both actions work offline after
the catalog loads. Keep the matching catalog build alongside saved files.

The private `mucad-config` version 1 file contains the model identity,
a definition fingerprint and all published parameter values. It needs
the installed browser catalog. It carries no source, mesh, project data
or manufacturing instructions. The [native launcher](model-forms-m5.md)
and regular apps do not read this format.

- A download is available only for the current accepted preview. The
  reader requires a UTF-8 JSON object up to 8 KiB. Duplicate keys, extra
  or missing fields, incompatible versions and incorrectly typed values
  are rejected. Counts use JSON integer literals and switches use `true`
  or `false`. Choices store the exact catalog string, e.g. `"Square"`.
  Angles use signed JSON numbers in degrees, e.g. `-45`.
  Adding a model leaves the other definitions and their saved files valid.
- The worker uses Web Crypto to calculate SHA-256 over the
  UTF-8 `JSON.stringify` representation of each generated entry (part,
  descriptor, source and optional derived dimensions). A change to that
  representation, including a source comment or label, invalidates the
  file even under the same ID and revision. This checks compatibility;
  it does not authenticate files.
- The reader checks the candidate mesh before replacing the editor and
  asks before discarding edits. A failed or cancelled opening preserves
  the old preview and input text. A new edit, model switch or file
  selection supersedes pending work.

## Why the earlier build failed

| Published crate | `wasm32-unknown-unknown` result |
| --- | --- |
| `microcad` 0.5.1 (CLI) | E0599 in `microcad-lang-base/src/lib.rs:40`. `ResourceLocation` calls `Url::to_file_path()` unconditionally at compile time. The locked `url` 2.5.8 only provides that method for selected OS targets. A runtime `file:` scheme check cannot make the method available. |
| `mucad` 0.7.1 (CLI) | The URL issue is fixed. E0433 in `commands/watch.rs:28`: the driver omits `Watcher` on WASM, while the CLI still builds `watch`. |
| `mucad-wasm` 0.7.1 | Builds and runs with the published lockfile and `wasm-bindgen` 0.2.130. Uses an embedded standard library and a virtual filesystem. |

In [0.7.1](https://codeberg.org/mucad/mucad/src/tag/v0.7.1),
`mucad-lang-base/src/source/location.rs` uses a target-specific fallback
based on `url.path()`. In an isolated copy of the CLI, applying the driver's
`#[cfg(not(target_arch = "wasm32"))]` to the `watch` module, its re-export,
the `Watch` command variant and the dispatch arm let both `cargo check` and
the release build succeed. That only proves the CLI can link. Its native
process and filesystem interface is unsuitable for a browser.

The recipe builds the upstream [WASM crate](https://crates.io/crates/mucad-wasm/0.7.1)
directly. `scripts/mucad-wasm.sh` verifies the archive checksum, isolates
the extracted manifest from this workspace and builds with `--locked`.
No CLI patch, native launch bridge, OCCT installation or application
dependency change is required. The AGPL-3.0-or-later compiler and example
stay under `target/`, outside the application distribution. Review license
obligations before publishing or hosting.

The [offline packager](../scripts/mucad-offline.mjs) follows the pinned
glue's relative imports and WASM URLs and compresses the binaries with
Node's gzip. The [file loader](../scripts/mucad-offline.html) uses
`DecompressionStream` and local blob URLs. In Chromium, a worker started
from a `file:` page cannot import modules through the page's blob URLs.
A classic worker creates its own URLs, imports the same compiler module
as the HTTP site and hands it the initial request. No service worker,
browser cache, special browser flags or additional build dependencies
are required. Recheck the packager if the generated import syntax changes.

## Adding a reviewed model

The browser compiler has no general parameter schema. The original spike
read dimensions printed by the plate. The [catalog builder](../scripts/mucad-catalog/src/main.rs)
now reads declarations with `mucad-lang-parse` 0.7.1 at build time. It
has its own Cargo workspace and lockfile. No `std::print` calls or
per-model JavaScript are needed.

1. Add `examples/microcad/<id>.mu` alongside [mount.mu](../examples/microcad/mount.mu)
   and [standoff.mu](../examples/microcad/standoff.mu). Use imports and one
   documented `pub part` with up to 16 parameters. Use literal defaults
   without explicit type annotations. Keep the source within 16 KiB and
   omit the top-level invocation.
2. In [catalog.json](../examples/microcad/catalog.json), add a unique ID,
   display name, revision, ordered field list and complete presets.
   The declaration supplies the part name, description and defaults.
   The field list selects parameter names and supplies labels, bounds
   and steps. Unlisted parameters keep their source defaults. Bump the
   revision whenever the source or bindings change.
3. Use `std::assert` for relationships between fields. Prefix its message
   with a published parameter name and `: ` to show it beside that field.
   Extend the browser geometry checks and rerun the recipe.

Every field needs a `parameter` and `label`. Its policy must match the
literal in the declaration:

| Default | Additional catalog keys | Accepted input |
| --- | --- | --- |
| `10mm` | `minimum`, `maximum`, `step` | Length in mm, bounded within 0.001–500. Step controls editing. |
| `30°` | `"type":"angle"`, `minimum`, `maximum`, `step` | Degrees within −360 to 360, with a slider and numeric input. |
| `6` | `"type":"integer"`, `minimum`, `maximum` | Whole count, bounded within 1–500. Step is 1. |
| `true` | `"type":"boolean"` | Checkbox with no bounds or unit. |
| `"Hexagonal"` | `"type":"choice"`, `"options":["Round","Square","Hexagonal"]` | Dropdown with 2–16 distinct, case-sensitive options. |

For an angle, use a literal with the `°` suffix, optionally prefixed by
minus. The worker appends `°` when building the named argument. In
[slot.mu](../examples/microcad/slot.mu), `Rect(width = length, height = width)`
sets the long side along X before rotation. Explicit names matter here:
µcad binds the variable `width` to the rectangle's width in a shorthand call.

For a choice, use an ASCII letter followed by up to 63 ASCII letters,
digits or underscores. The names `constructor` and `prototype` are reserved.
Cover every option with the default or a preset so the worker compiles a
valid example of each at startup. The generated schema exposes a string
`enum`. The file reader and worker check membership before the worker
quotes the selected token in a named argument. See
[socket.mu](../examples/microcad/socket.mu) for the corresponding branches.

To show a field conditionally, add `"visible_if":{"paired":true}` to its
catalog entry. Use exactly one earlier, always-visible checkbox or dropdown
and a value of the matching type. The builder emits the shared form's
`x-visible-if` rule. Hidden values remain required and range-checked in
presets, worker calls and saved files. Invalid input stays visible for
correction. In the part, apply any geometry constraints for that field
only in the relevant branch, as in [guide.mu](../examples/microcad/guide.mu).

To display a calculated length, add `"derived":{"local":"inner","label":"Inside width"}`
to the model entry. In [tube.mu](../examples/microcad/tube.mu) the first
statement is `inner = outer - wall * 2.0;`. The builder reads the operands,
sign and multiplier from the parsed assignment. The supported forms are
`a - b * n` and `a + b * n` with a whole-valued float literal from `1.0`
to `16.0`. The two operands must differ. Lengths default to `"unit":"mm"`.
Keep calculated dimensions out of fields and presets.

For several dimensions, list up to eight assignments in source order at the
start of the part. For example, [frame.mu](../examples/microcad/frame.mu)
uses `recess` to calculate `opening`. Its catalog entry includes:

```json
"derived": [
  {"local":"recess", "label":"Recess width"},
  {"local":"opening", "label":"Opening width"}
]
```

To display an area, use `"unit":"mm²"` and multiply two lengths directly.
For example, [tray.mu](../examples/microcad/tray.mu) calculates
`floor_area = inside_width * inside_depth;`. Its third entry is
`{"local":"floor_area","label":"Floor area","unit":"mm²"}`. Both operands
can refer to the same length for a square.

To display a volume, use `"unit":"mm³"` and multiply an earlier listed
area by a length. µcad 0.7.1 rejects direct multiplication of `Area` and
`Length`. The builder recognizes the explicit conversion used in
[bin.mu](../examples/microcad/bin.mu):

```text
capacity = (floor_area / 1mm²) * (inside_height / 1mm) * 1mm³;
```

Keep the operand order, parentheses and unit literals as shown. The
builder checks all three conversions. Only a volume can use an area,
and volumes cannot feed another calculation.

The [sizing tool](../crates/customizer/examples/model-forms-m5/sizing.rs)
supports revision 1 of the square tube, recessed frame, open tray and
square bin. It normally uses the last calculated output: inside width,
opening width, floor area or capacity, respectively. For recess sizing it
checks the frame's two linked outputs in one evaluation. Both must meet
their minimums, and both grow together when the outside width increases
or the rim narrows. A local binary search starts at the smallest outside
dimension or the widest wall, rim or ledge.
Increasing an outside dimension or narrowing a wall, rim or ledge increases
the result. Before enabling another revision, recheck the output,
monotonicity and model minimums, including the frame's 1 mm ledge.

For [inside dimensions](../crates/customizer/examples/model-forms-m5/inside_fit.rs),
the two spans are independent at fixed wall thickness. Add two walls to
the width and tray depth, and one floor to the bin height. Round each
allowance up to whole micrometres separately. For example, a 3.0005 mm
wall adds 6.001 mm to the outside width and 3.001 mm to the bin height.
Apply the schema limits, then check the calculated spans and floor area
or capacity together. Submit both inputs in a single draft so neither
intermediate shape needs to meet the model minimum.

At fixed outside dimensions, each requested span sets an upper bound
on thickness. Subtract the span from the available whole micrometres
and divide by two for a pair of walls or one for a floor. Search up to
the tighter bound for the thickest wall that also preserves the minimum
area or capacity. Evaluate that constraint with the full outside inputs.

For paired frame sizing, first reserve room for the larger of the recess
target and the opening target plus two minimum ledges. Split the remaining
width between the two rims, rounding down to 0.001 mm and respecting the
rim limit. Use the resulting recess to size the ledge the same way. Count
only whole micrometres of available width when choosing the two offsets.
Use the full outside width for the calculated outputs and the edit.

The search uses the unrounded projection. For the tube and frame, if all
fixed inputs to a width are also on the 0.001 mm grid, that width must be
a whole number of micrometres. The search corrects binary subtraction
error on that grid so, for example, 8.008 mm outside with 3.004 mm walls
gives exactly 2 mm inside. A finer fixed input retains its full precision.
Check the frame widths separately: the ledge affects only the opening.

Each length operand must be an always-visible length input or an earlier
listed length. The builder rejects mismatched units, duplicate names,
duplicate labels, forward references and cycles. The editor uses the
accepted inputs for display and comparison, rounding only the final text
to six decimal places. The compiler runs the original assignments for the
geometry. Keep the existing single-object form for models that use it:
switching to an array changes the definition fingerprint.

The builder rejects duplicate JSON members, unknown bindings, invalid
bounds, type mismatches and incomplete presets. It packages the reviewed source and
descriptor together in `catalog.mjs`. At startup the worker compiles
and checks the meshes for every default and preset before returning
data-only descriptors to the form. It checks the ID, revision, fingerprint
and complete typed values, then calls the part by named arguments.
The source is visible in the static site. Only use reviewed checkout
files: the worker is not a sandbox for uploaded programs. The catalog
is a build input, separate from the portable native template format.

## What the browser test covers

- Clearance diagnostics attach to `/width` on the plate and `/bore` on
  the spacer. Invalid edits preserve the last accepted mesh and measurements
  for that model. A delayed plate reply cannot replace a spacer preview.
- The [comparison checks](../scripts/mucad-compare.mjs) verify signed
  measurement changes, parameter labels and units, and that pinning,
  updating and clearing the reference submit no new edits or worker jobs.
  File comparisons exercise the same strict reader as opening, including
  mismatched definitions, invalid inputs, clearance failures and malformed
  meshes. The offline test compares a saved plate and a rotated slot.
  Restoring a pin reuses its frame without another compiler
  job. The editor assigns distinct frame revisions to compared files and
  form builds, so the viewport can distinguish a restored file from the
  opening design even when their measurements match.
- The [overlay checks](../scripts/mucad-overlay.mjs) measure the projected
  bore, pick through the pinned outline and check perspective and three
  views. The example retains `Packet::feature_edges()` on each checked STL
  packet so the viewport can draw its X-ray layer from the same scene.
  Toggling it leaves the solid's revision unchanged and requires no new
  GPU uploads or compiler jobs.
- The [variation checks](../scripts/mucad-variations.mjs) cover duplicate
  names and designs, the six-design limit, eviction from history, removal
  and pinning. Offline checks apply saved plates and a rotated slot while
  the compiler is stopped. Switching models and opening a file exercise
  both cancellation and confirmation.
- The [history checks](../scripts/mucad-history.mjs) verify that navigation
  advances the edit counter while reusing the selected frame revision.
  They cover shortcuts, the 20-step limit, redo after recovery, branching
  and cancellation of pending file openings. The offline check downloads
  both designs after undo and redo with no worker running.
- The [restore checks](../scripts/mucad-frame.mjs) verify that the edit
  counter advances while the frame revision, vertices, volume and worker
  job count stay unchanged. Delayed edits and file openings cannot replace
  a recovered draft. The offline test also restores and downloads the plate
  after a forced worker failure, before starting another worker.
- The [standoff checks](../scripts/mucad-standoff.mjs) count the corners
  and measure the bore on each end face, then compare the mesh volume
  with the polygon area minus the optional circle, times the height.
  Fractional side counts stop at the form. The model checks the distance
  to each flat (`radius × cos(180° / sides)`) when drilling and attaches
  clearance errors to `/radius`.
- The [socket checks](../scripts/mucad-socket.mjs) measure the opening on
  both end faces, check the volume for each shape and verify that a shape
  change violating the 1 mm wall rule preserves the previous preview.
- The [drill guide checks](../scripts/mucad-guide.mjs) measure hole centers
  and diameters on both faces. Reopening the single-hole guide offline
  and enabling the pair moves the centers from 0 to −18.75 and +18.75 mm.
  The tests also cover invalid spacing text, both clearance errors and
  missing, mistyped or out-of-range hidden values.
- The [slot checks](../scripts/mucad-slot.mjs) undo the requested rotation
  on both faces and verify the four corners, distinguishing opposite
  rotations that remove the same volume. They exercise keyboard and pointer
  edits and reopen a negative whole angle in the offline file.
- The [tube checks](../scripts/mucad-tube.mjs) measure both square loops
  on both ends and check volume, the 2 mm opening limit, delayed replies
  and changes from a pin. They verify the same 17.25 mm opening by changing
  either width or thickness. The offline check sizes both ways and restores
  a variation after a failed resize. The configuration checks reject attempts
  to supply the calculated width before submitting a compiler job.
- The [frame checks](../scripts/mucad-recess.mjs) measure the corners at
  Z = 0, 3 and 8 mm, check volume and the 4 mm opening limit, and verify
  that rounded display values never feed later calculations. They compare
  three ways to get a 44 mm opening and check which ones alter the recess.
  They also check two ways to get a 50.25 mm recess and a smaller target
  constrained by the 4 mm opening. They fit both widths on a 60 mm frame,
  undo both offsets together and check a fixed outside width just below
  60 mm. The offline check switches targets, recovers from a failed rim
  and ledge edit and restores a variation with the compiler stopped.
- The [tray checks](../scripts/mucad-tray.mjs) measure the inside floor
  from the mesh vertices and check its area, the remaining material
  volume, the 600 mm² limit and comparisons in square millimetres. They
  size by width, depth and wall thickness, check that the search uses
  unrounded lengths and verify one compiler job per applied suggestion.
  They also resize a 24 × 25 mm floor to 20 × 30 mm and undo both changes
  together. They check both spans as limits on wall thickness, including
  an exact 600 mm² floor. The offline check fits both spans, thins the walls,
  recovers from a failed resize, restores a pinned tray and downloads its inputs
  with the worker stopped.
- The [bin checks](../scripts/mucad-bin.mjs) measure the cavity from the
  floor and rim vertices. Capacity plus material volume must equal the
  volume of the outer box. They check the 10,000 mm³ minimum, rounding,
  comparisons and recovery. They check that typing a target and switching
  dimensions submit no jobs, applying a suggestion submits just one, and
  a delayed response cannot overwrite a newer height. They also verify
  that both thicker and thinner walls preserve the outside dimensions.
  They resize a 25 × 25 × 16 mm interior to 20 × 20 × 25 mm in one edit
  and check both at exactly 10 mL. The offline check sizes a bin to
  147.015 mL by height, widens it to 150 mL and thickens the walls to
  leave 135.936 mL. It then fits a 50 × 50 × 40 mm interior, thins the
  walls and floor to gain 1 mm of usable height, recovers
  from a failed resize and restores a variation with the worker stopped.
- At 0.1 mm resolution, `renderMeshes()` returns 280 triangles for this
  plate, including eight with repeated vertices. `exportStl()` gives those
  faces non-finite normals. The display adapter drops only exact repeats,
  checks the remaining directed edges pair and volume is positive, and
  lets the viewport compute normals. A 24 mm spacer with a 22 mm bore
  reaches the limits of 2,056 raw and 2,048 retained triangles. This is a
  mesh preview only; exact solid export and print preparation are unavailable.
- The test switches Chromium offline after the first frame and measures
  the actual displayed vertices. Width 80 → 100 mm moves the bore center
  68 → 88 mm and adds 6,000 mm³, matching the [native example](model-forms-m5.md).
  It measures both spacer radii, length and volume, switches back to the
  default plate, and checks presets, blocked input, stale replies, broken
  mesh recovery and mobile width.
- The [configuration checks](../scripts/mucad-config.mjs) reopen downloads
  offline, including in a fresh browser profile, change a source without
  changing its identity, and exercise invalid, cancelled and superseded
  openings. The recipe saves each model's `*.mucad-config.json` file,
  `descriptors.json`, screenshots and `summary.json` in
  `out/model-forms-m5-wasm.*/runtime/`.
- The [offline check](../scripts/mucad-offline.test.mjs) copies just the HTML
  into a fresh directory and launches Chromium offline twice. It measures
  the plate, downloads and reopens its JSON, simulates a failed worker,
  verifies the next edit recovers, reloads, and opens all ten configurations
  from the HTTP tests. See `offline/summary.json` in the same run for
  startup times, byte count, requests and geometry.
