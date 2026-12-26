# Solid part v2

The CLI, both applications and their worker use `format_version: 1`,
`model: "solid-part"` and `model_version: 2`. The [payload schema](solid-v2.schema.json)
describes `parameters`. Validate original bytes with `cad --json validate FILE`:
the [compiler](../../crates/cad-solid/src/compile.rs) also checks IDs, units,
typed ports, graph order and work limits. `cad --json solid explain FILE`
returns the authored `plan.sketches` and evaluated `plan.solutions`, keyed
by feature ID, plus parameter values, dependencies, active features,
signature and construction frames.
It makes no kernel calls.

Try [the plate outline](../../examples/sketch/plate.json). It stores an
80 × 50 mm rectangle as a separate sketch beside a 10 mm control cube.
Only the cube is printable. Open it in `/cad-studio/?parts`, select
**Plate outline** and choose **Edit sketch**. A named profile is a
candidate boundary. The drawing editor checks closure after solving.
This example has one signed width constraint. The remaining seven
degrees of freedom let the rectangle change shape.

For a fully constrained example, open [the mounting plate](../../examples/sketch/mount.json).
Change `width` from `80mm` to `100mm`. The center of the Ø8 through bore
moves from `(68, 15)` to `(88, 15)` while the plate stays 6 mm thick.
Use **Undo** to return to the original width.

## Use a named profile

1. In a blank part, draw the rectangle below and finish the sketch.
   Choose **Extrude**, select the named boundary, set the positive
   direction and enter `6mm`. Apply to create the first solid.
2. Draw a second sketch on XY with one circle at `(68, 15)` of radius
   `4mm`. Finish it, choose **Pocket**, select the plate as target and
   the circle as profile. The negative direction enters from the top.
   Choose a blind depth of `3mm` or **Through all** and apply.
3. To make a boss instead, use **Additive** on the original plate with
   the same circle, positive direction and `3mm` depth. Use **Set output**
   to choose which solid to print. Selecting a history row only inspects it.

The `extrude`, `additive` and `pocket` operations produce one `solid`.
All require `sketch: {id, role: "sketch"}`, a `profile` ID from that
sketch and `direction` (`positive` or `negative`, along the local normal).
`extrude` starts at the datum. Use a single circle or an axis-aligned
rectangle of four edges. `additive` and `pocket` require an explicit
`target: {id, role: "solid"}` before the sketch port. Select a plain
rectangular extrusion on the same datum and one circular tool entirely
inside it. Leave at least 0.1 mm to every side.

`depth` names a millimeter parameter for extrusion and addition.
For a pocket, use `{"blind":"parameter_id"}` with at least 0.1 mm
of stock left, or `"through_all"`. Depth and profile spans must be
0.1–1000 mm. Addition extends the face in the chosen direction; a
pocket enters from the opposite face. `plan.extrusions` reports local
stock and tool ranges and expected volume. The boss tool overlaps half
the stock and the cutter starts 1 mm outside it. A through cutter
overruns both ends by 1 mm.

## Save an edge or side face

1. Open [the mounting plate](../../examples/sketch/mount.json) in
   `/cad-studio/?parts`. Keep a separate original for earlier readers.
   Wait for the standard preview. Clear clipping, measurement, fine
   display and isolation before picking.
2. In Inspector choose **Select edge**. Click a vertical side within
   1 mm of the desired corner, halfway up the plate. Alternatively, tab
   to **Back right · c** and press Enter. **Select face** accepts a point
   inside a vertical side or a named side such as **Right · bc**.
   The names use the part axes: front is minimum Y, left is minimum X.
   Rotating the view leaves those names unchanged.
3. Check the ID and producer, then **Apply**. **Cancel** or Escape
   discards the choice. The saved row belongs to `pocket`. Edit `width`
   from `80mm` to `100mm`. Corner `c` moves from (80, 50) to (100, 50);
   side `bc` stays on the right. A selection adds no material.
4. Choose the saved row and **Reselect** to replace it on the current
   output. Changing the output alone leaves the original reference on
   its producer. Undo and redo restore the exact choices.
5. Try changing the through pocket to a blind pocket. A saved reference
   to the through cut blocks the change. Cancel, then delete the
   blocking selection if you want to proceed. Select again only when
   the desired output supports it. A blind pocket has no pickable sides.

Supported stock is a positive XY rectangular extrusion with four shared
corner point IDs and four boundary lines. A corner joined by a coincidence
constraint is ineligible. One strictly interior circular through pocket
may follow the extrusion. Caps, bore walls, general Booleans and assembly
occurrences are outside this selection tool. A hit near a cap, on the
boundary of a requested face or near two candidate corners can be
ambiguous. A pointer hit must be on a side facing the submitted camera.
If rounding could move a hit across the 1 mm limit, aim closer to the
corner or use the named buttons.
Both methods require the verified preview. A stale or alternate preview
cannot authorize a selection.

`cad --json solid explain FILE` returns `plan.source` and, when available,
`plan.selectable` and `plan.selections`. The source digest identifies
the entire typed Design. The shape signature omits unused selection rows.
For a CLI `select` edit supply that source, a fresh `id`, `label`, the
current root `target` and `reference`. Copy `lineage` from the root's
entry in `plan.selectable` and set `member` to e.g. `{"edge":"c"}` or
`{"face":"bc"}`. Use `reselect` with the existing selection ID and omit
`label` to replace it. Each must be the only edit in its batch. Use the
current session revision. `explain` checks the document; applying a
selection also checks the actual solid in an isolated kernel process.

The `selection` history operation saves only the solid link, lineage
and member. Starting at the minimum X/Y corner, lineage lists points and
sides counterclockwise. It also names the extrusion, sketch, profile and
any through cut, including its direction, sketch, profile, circle and
center. Replacing a participating ID or changing these relationships can
invalidate the selection even at identical dimensions. IDs are local to
one document. Copies with all the same IDs and relationships have the
same identity. An identical Design has the same CLI digest; reopening
in Studio always starts a fresh pick context.

Up to 16 selections share the 32-feature budget. They cannot serve as
construction frames, solid operands or outputs. A saved selection requires
M9.6 or later, including inside an assembly or project. Earlier readers
reject it. To test an older build, open a pre-selection copy in a
separate browser profile.

## Round and bevel the mounting plate

1. Open [mount.json](../../examples/sketch/mount.json) in `/cad-studio/?parts`.
   Save **Front left · a** with **Select edge** and **Apply**. Repeat for
   **Back right · c**. Save both edges on the plate before finishing it.
2. In the Inspector choose **Fillet · Edge a**. You can also search
   for `fillet` and choose **Fillet and chamfer** to find the saved
   edges. Check the highlighted vertical edge. Use **Fit input** if it
   is outside the view. Enter `3mm` for the radius and apply. The through bore
   and the overall dimensions stay the same.
3. Choose **Chamfer · Edge c**. The highlight shows the surviving edge
   on the rounded plate. Set the setback to `2mm` and apply. Both
   adjacent sides shorten by 2 mm. You can also chamfer C on its own.
4. Change `width` to `100mm`. The chamfer follows the back right corner.
   To revise a size, select its history row and enter a length, parameter
   symbol or formula. **Cancel** discards your proposal. **Undo** and
   **Redo** restore accepted steps. Escape during a geometry check stops
   the check and keeps the proposed edit available for correction.

If you missed C, select the plate or through pocket in history, choose
**Set output**, save C, then set the fillet as output again. To change
the identity of an edge, set the original plate as output and remove
dependent operations in reverse order. Reselect or delete the selection,
change the plate, then explicitly save and finish the intended edge.
Keep a backup before removing features.

Only the two vertical corners above are supported, on a selectable XY
rectangle with an optional through bore. Use a constant radius or equal
setback of 0.1–1000 mm. Leave at least 0.1 mm on both adjacent sides.
Each corner's enclosing square must clear the bore by 0.1 mm and the
other square by 0.1 mm along X or Y. The cutting tools, including
overruns and intermediate placements, must fit within 2,000 mm of
the origin. Geometry checks can reject a
numerically ambiguous edge even inside these limits.

For the CLI, send one `finish` edit with `id`, `label`, `source` from
the current plan and `op`. Use `fillet` or `chamfer` with the current
solid `target`, a `selection` link of role `selection`, `expected`
copied from `plan.selections` for that ID, and the parameter ID for
`radius` or `setback`. An optional new `parameter` on the edit must
define that exact ID. The result becomes the output. A finish requires
an M9.7 reader for the part, embedded snapshots and project backups.
Open a pre-finish copy in a separate profile to use an earlier build.

## Revolve a stepped bushing

1. In `/cad-studio/?parts&new`, open **Parameter table**, enter
   `radius = 7mm` and `height = 20mm`, then choose **Stage dimensions**.
   Start a sketch on **XZ**. Use **Line**
   to connect `(4,0) → (10,0) → (10,5) → (7,5) → (7,20) → (4,20) → (4,0)`.
   The first coordinate is radius in mm, the second is height along Z.
2. Turn on construction geometry and draw one line from `(0,0)` to
   `(0,20)`. Fix both ends of this axis and the section points `(4,0)`
   and `(10,5)`. Constrain the six sides alternately horizontal and
   vertical. Drive Distance V from `(4,0)` to `(4,20)` with `height`
   and Distance U from `(0,0)` to `(7,5)` with `radius`. Check that
   all 16 degrees of freedom are constrained. Finish the sketch.
3. Choose **Revolve**, select the named
   six-edge profile and select that construction line as the axis.
   Apply `360deg` to create the full bushing.
4. Select the Revolve row. Set the angle to `90deg` and leave the
   direction positive. The section
   starts on +X and turns toward +Y. Negative turns toward −Y. Change
   `radius` from `7mm` to `8mm`: the upper wall grows from 3 to 4 mm
   while the flange stays Ø20 × 5 mm and the bore stays Ø8 mm.
   Return to `360deg` and check for 3,581.415625 mm³. Undo should
   restore the quarter turn at 895.353906 mm³.
5. In the [example file](../../examples/sketch/bushing.json), if you
   delete the selected axis, Finish identifies the missing line
   (`section.spindle`). Use the drawing's **Undo** to
   restore it or **Cancel** to keep the accepted part. To replace it,
   first add a second eligible line, finish, select the new line in
   Revolve and apply. You can now delete the old line.

`revolve` produces one `solid`. It takes `sketch: {id, role: "sketch"}`,
`profile` and `axis` IDs in that sketch, a degree parameter ID `angle`,
and `direction` (`positive` or `negative`). Select an upward construction
line at U = 0 at least 0.1 mm long. Its infinite extension is the axis.
The solved profile must be a simple loop of six horizontal and vertical
lines with a straight bore and a wider lower flange. Keep all radii
positive. Axis contact and crossing are unsupported. Bore radius, wall
thickness, flange setback and both axial spans must each be at least
0.1 mm. Maximum diameter and total height are 1000 mm each.

Use exactly 90°, 180°, 270° or 360°. `plan.revolves` reports the three
radii, bottom, shoulder and top Z, signed angle and expected volume in
mm³. Both full-turn directions give the same material. A full turn costs
three cylinders, three translations and two Booleans. A partial turn adds
one box and one Boolean. These costs apply to disconnected features too.
Keep the original file for older readers: the `revolve` tag requires
M9.5 or later.

At a dimensional limit, use a direct literal such as `0.1mm` when
possible. Expressions use binary64 arithmetic. For example, `10mm - 9.9mm`
evaluates just below 0.1 mm. Solved length checks allow machine rounding
from the coordinate operations. They cannot recover precision already
lost in an expression. A value within a few rounding steps of a limit
may therefore pass in one constraint order and fail in another.
This allowance does not apply to the angle choices or the axis's U = 0.

## Draw a sketch

1. Select **New sketch** and choose XY, XZ or YZ. The first axis runs
   right and the second runs up. Changing the plane keeps local values.
2. Select **Rectangle**. Drag between opposite corners, or enter start
   `0, 0` and end `80, 50` in millimeters, then choose **Add rectangle**.
   Use **Fit** to see all four sides. For a circle, drag from the center
   to the rim or enter its center and radius. Lines use absolute endpoints.
3. Use **Select** to drag a point or select an entity by ID. Edit point
   coordinates and radii numerically. Enter applies the numeric fields.
   Delete removes a selected edge and any profiles using it. Remove edges
   before deleting a point. References from constraints prevent deletion.
4. Choose **Finish sketch** to keep one change in the part history. On
   a new blank part, the first sketch is local until you add a first
   solid. Leaving the blank part discards it. A sketch never changes
   the printable output by itself. Use **Cancel** to discard the current
   draft. Undo and redo inside the drawing affect only that draft.

Scroll over the drawing to zoom. Pan by dragging with the middle button
or the Pan tool. With the canvas focused, use arrow keys to pan, `+` and
`-` to zoom, and Home to fit. Escape interrupts a drag or closes the
editor. Use Ctrl/Cmd+Z and Ctrl/Cmd+Shift+Z outside text fields for
draft undo and redo. Draft history holds up to 64 changes.

New endpoints snap within eight CSS pixels of an existing point or the
origin. Pointer values round to the nearest 0.001 mm, or a whole mm
within 0.6 CSS pixels. Numeric fields accept a finite number with an
optional `mm` suffix. Identical coordinates reuse a unique existing
endpoint when drawing. Moving a point preserves its identity.

Construction geometry is dashed and ignored when checking closure.
When staging a sketch or saving a drawing change, Finish names the
boundary automatically if the sketch has no profiles and contains one
circle or one simple loop of 3–16 lines. If a parameter edit closes an
already saved sketch with no profile, choose **Edit sketch**, then
**Create profile and finish**. This adds only the profile in a single
undoable edit. Ordinary **Finish sketch** with no drawing changes
preserves the saved sketch and undo and redo history.

Boundary lines must
share point IDs or have explicit solved coincidences, have lengths of at
least 0.1 mm, and avoid branches,
overlap and crossings. Unconnected edges need more than 0.000001 mm
clearance. Twice the absolute area must exceed that clearance times
perimeter. Separate and nested loops are unsupported. Open or degenerate
linework remains editable. Previously stored profile IDs survive geometry
edits; always recheck their boundaries before use. For each group of
coincident points, the full range of U and of V must each be at most
`1e-7` mm. A chain can exceed this limit even if each pair solves within
tolerance. The contour check uses the lowest ASCII ID as representative
and checks the original solved segments too. Adjacent edges that cross
more than `1e-6` mm from either joining endpoint fail the check.

## Constrain a drawing

1. Open **Parameter table**. Add `width = 80mm`, `height = 50mm`,
   `offset = width - 12mm`, `rise = 15mm` and `bore = 8mm` in separate
   symbol and expression fields. Reuse existing symbols if present. In
   `/cad-studio/?parts&new`, choose **Stage dimensions**. You can use
   up to eight rows before the first solid. Formulas can refer to earlier
   rows. Keep a bound symbol in its row, including any symbol used
   indirectly. You can change a formula to use a different input or
   remove the corresponding rule before moving a symbol.
   Finish the staged sketch again if repaired dimensions close its contour.
   Cancelling the table discards that edit. Cancelling the blank part
   discards all staged dimensions and its sketch.
2. Draw the rectangle above. Under **Constraints**, choose **Fix point**,
   select the lower-left point, then **Add constraint**. Add Horizontal
   for each long side and Vertical for each short side. Two degrees of
   freedom remain. Drag the top right point to move both adjacent sides.
3. Use **Distance U** from lower left to lower right, driven by `width`.
   Use **Distance V** from lower right to upper right, driven by `height`.
   The status should read **Fully constrained**. Finish and extrude
   `6mm` along +Z if this is your first solid. Change `width`
   to `100mm` in the part, then reopen. The upper right is now `(100, 50)`.
4. For a separate hole sketch, use a fixed datum point at the origin
   (a construction line can supply it). The circle center and radius
   have three degrees of freedom. Bind Distance U from the datum to the
   center to `offset`, Distance V to `rise` and Diameter to
   `bore`. The center moves from `(68, 15)` to `(88, 15)` with the plate.
   Radius and diameter bindings use millimeters.

Select a rule in the list to locate its entities. **Remove** releases
that constraint. A redundant rule adds no independent equation and can
remain in the drawing. An inconsistent rule blocks Finish. Use the IDs
in the diagnostic to select the participants, remove a rule or undo.
Cancel leaves the saved project unchanged. To change a shared expression,
edit its parameter in the part; this affects all uses, including solids.

### Complete and revise the plate

Set `width` back to `80mm` if you changed it in step 3. In the second
XY sketch, draw a construction line from `(0,0)` to `(68,15)`. Fix the
first point. Select **Circle**, clear **Construction geometry** and
use the second point as the center of a circle of radius `4mm`.
Delete the construction line; its fixed start and the circle's
center remain. Follow step 4, finish the sketch, then cut **Through all**.
With the drilled plate as output, save both vertical edges before making
either finish. Use the [edge workflow](#save-an-edge-or-side-face) to
round the lower-left corner by `3mm` and chamfer the upper-right by `2mm`.
Change `width` to `100mm`. The center should be `(88,15)` and the volume
29,674.818606 mm³. Undo returns to 23,674.818606 mm³.

### Inspect history and recover an earlier output

Press `/` outside an input to find an operation. With no draft open,
Escape clears a nonempty operation search even after you Tab to a
result. **If the search is empty, Escape on a blank part discards all
staged work.** Filter history by label, type or ID. Select a row and
expand **Inputs · Affects** in Inspector.
Each button jumps to an input or a direct or indirect use. The ID
distinguishes repeated labels. The sketch editor also lists affected
features. Moving rows changes their display order; the dependency graph
determines build order.

**Isolate selection** changes only inspection. **Roll back output** on
an output pocket, boss, fillet or chamfer makes its target printable.
To print any other retained solid, select it and choose **Set output**.
Check the output change and model revision in Inspector, then wait for
the current preview before exporting. Inactive operations stay in the
document and must still pass validation. **Suppress** and **Restore**
apply only to Subtract, which can bypass its cutters. Sketches, saved
references and profile operations have no suppression bypass.

To repair a consumed edge, save a copy first. Set the original plate as
output. Rewire any later operations that need the finishes; remove the
dependent finishes in reverse dependency order. Reselect the edge and
create the finishes again. Check their sizes and output before printing.
Use **Cancel check** or Escape to stop a pending check. A rejected
proposal leaves the last accepted document intact.

Outside fields, Ctrl/Cmd+Z undoes a part edit and Ctrl/Cmd+Shift+Z redoes
it. Each session keeps up to 64 changes. Saving and reopening starts a
fresh history. To recover work later, download the editable JSON or
save a local project and download a **Private backup**. Open a copy
in a fresh browser profile with the appropriate reader. Check the active
document and review any stale plan in Prepare before exporting. A STEP
or 3MF download does not contain the editable history.

Drag and numeric edits translate the entire group sharing each free
coordinate. Driven coordinates stay locked. A diagonal drag with only
one free axis projects onto that axis. A driven radius must be edited
through its parameter or released first. Numeric edits and snapping
use solved positions. A draft can have valid constraints and still have
an open or degenerate contour.

`plan.solutions[id]` includes the solved `sketch`, independent `freedom`
count, `redundant` rule IDs, maximum absolute `residual_mm` and `free`
flags per point `[U,V]` and circle `[radius,false]`. Several free flags
may describe one shared translation. In an unanchored group the greatest
ASCII point ID keeps its initial coordinate. Rules are applied in authored
order. A later rule is redundant only when all its equations are implied.
Every residual must be at most `1e-7` mm, including a diameter measured
as twice the radius. A nonzero directed span must keep its sign. A zero
initial span may align or take a direction; subsequent edits to the same
drive must preserve an established direction. To change direction
deliberately, remove that rule, move the points and add a fresh rule.
Editing a parameter leaves the authored coordinates intact.

The residual tolerance applies to equation error. It never permits a
nonzero drive to cross zero. Two points driven to the same coordinate
can display a small residual when another rule determines the position.
Snapping and new distances use the visible positions. When saving an
edit, the editor keeps the seeds of a zero drive equal and preserves
the order of neighboring signed distances. If this would move an anchor,
the editor rejects the new drive. Check the endpoint order and fixed
points before retrying.

## What survives a save

Keep ordered arrays of parameters and features, and one explicit `root`
link. Every parameter, feature and nested sketch member has a distinct
case-sensitive ID matching `[A-Za-z0-9_]{1,32}` across the whole part.
References use IDs, never labels, list offsets or display symbols.
Parameter symbols use the same alphabet with a non-digit first character
and are unique among symbols. Printable nonblank labels take 1–128 UTF-8
bytes and may repeat. Renaming and reordering preserve identity.

Each feature has `id`, `label`, `suppressed` and `op`. Links are `{id,role}`.
The [14 existing operations](../../crates/cad-solid/src/lib.rs) retain their
properties. Primitives, transforms and Booleans produce `solid`. A rectangular
pattern produces `pattern`. Only patterns and ordered subtraction cutters
accept patterns as inputs. Only `difference` can be suppressed, bypassing
to its target. The root must identify a solid. `sketch` produces `sketch`,
cannot be suppressed and cannot feed these operations. A blank editor can
stage the first sketch locally until a solid exists.

Order in the file controls display. Forward references are allowed.
Check every branch, even unused or bypassed ones, and reject cycles.
Repeatedly evaluate the lexicographically first ready ID, respecting
operand order. The active closure starts at the root and follows effective
shape inputs. Its signature includes `solid-part/2`, the root, active
operations and their evaluated dimensions. Editing a disconnected sketch
does not invalidate identical solid geometry. Retain the complete Design
for saving and manufacturing identity. Assembly construction keys start
with `part:v2:`; a frame identifies construction, never a surviving face.

## Sketch coordinates and references

A sketch has one `plane` and five required arrays, empty when unused.
The part origin is local (0,0). Map to part space as `u U + v V` in mm.

| Plane | U | V | Positive normal |
|---|---|---|---|
| `xy` | +X | +Y | +Z |
| `xz` | +X | +Z | −Y |
| `yz` | +Y | +Z | +X |

| Array | Maximum | Fields besides `id` |
|---|---:|---|
| `points` | 16 | `u`, `v` within ±1000 mm |
| `lines` | 32 | `start`, `end` distinct local point IDs; `construction` boolean |
| `circles` | 16 | `center` local point ID; `radius` 0.05–1000 mm; `construction` boolean |
| `constraints` | 48 | `rule` with one tag from the table below |
| `profiles` | 16 | `edges`: 1–16 distinct local line IDs in traversal order or one local circle ID; no construction geometry |

Store finite binary64 authored coordinates and radii as the initial
solution state. Local references stay in their own sketch. No generated
mesh, solver internals, viewport state, cache or kernel handle is persisted.

| Rule tag | Inputs | Scalar equations |
|---|---|---:|
| `fixed` | `point` at its authored coordinates | 2 |
| `coincident` | distinct point IDs `start`, `end` | 2 |
| `horizontal`, `vertical` | `line`, equal V or U respectively | 1 |
| `distance` | distinct points `start`, `end`, `axis` (`u` or `v`), `value` for signed end minus start within ±2000 mm | 1 |
| `radius`, `diameter` | `circle`, `value` for radius 0.05–1000 mm or diameter 0.1–2000 mm | 1 |

`value` always names a parameter of unit `mm`. Use the existing
[expression rules](../m6.1/document.md#expressions) for `mm`, `deg` and
`scalar` values. No implicit unit conversion. Each point costs two scalar
unknowns and each circle one. Cap unknowns/equations at 32/48 per sketch
and 128/192 per document, including inactive history. Limit the whole
document to 64 parameters, 1–32 features, 16 expression levels, 1024
expression nodes, 64 placements, 96 transforms, 32 Booleans, 2000 mm
conservative reach and 128 expanded primitive operands.

## Edits and publication

Use the [command protocol](../m6.1/commands.md): `insert` a sketch feature,
replace its complete same-kind `op` with `properties`, or `delete` the
feature. New members require fresh IDs. A deleted ID stays reserved for
the session including across undo; undo and redo restore whole documents.
Use a new ID to change entity kind. A stale revision or invalid batch
leaves the document, reservations and history unchanged. Limit each
command to 128 edits, transcripts to 128 commands, undo to 64 changes and
sessions to 4096 ID allocations. A Design, command or transcript is at
most 1 MiB. Reject duplicate keys, alternate array encodings of objects,
unknown fields or variants, nonfinite numbers and invalid references.

Open or degenerate linework may be saved as unused sketch intent.
Every edit to or from a part with profile operations requires a successful
isolated kernel preview, including for undo and redo. All profile features
are checked, even outside the output branch. Studio keeps the current
history and project during the check. **Cancel check** immediately
invalidates the result and requests worker termination. The browser
can finish a short calculation internally during shutdown. Repair the
draft or cancel it. The CLI runs each protected command in a
child process before advancing or writing a result. Both have a 15-second
deadline. Export uses a separate build of the accepted part.

Use new output directories. A saved command replay can contain a failed
Boolean; inspect the build result before using it. Unsupported solid versions
fail before replay or project import, even in hidden documents and snapshots.
Keep old originals unchanged. For v1 copies use the verified
[M8.3 browser subset](receipts/M9.6.md#final-verification) in a separate
disposable profile. The original CLI and complete distribution are unavailable.

The blank-part table and history controls require M9.8. They save the
same v2 records as the published editor. Choose a reader that understands
every operation, including inactive history and embedded documents:
M9.1 for sketches, M9.4 for extrusion, boss and pocket, M9.5 for Revolve,
M9.6 for saved edges and faces, and M9.7 for finishes. Use the matched
M9.8 applications, worker and CLI to repeat the complete workflow.

## Repeat the format checks

In the development shell, set `CAD` to the current executable, `DIST` to
the corresponding site and `PRE_DIST` to the preserved M8.3 site. Run
`just sketch-contract out/FRESH_DIRECTORY`. This checks the same raw corpus
in the CLI and worker, then exercises both generations of each application
in fresh Chromium contexts with synthetic records. Use `just solid-replay`,
`just solid-native` and the corresponding worker and reader checks for
the existing solid geometry corpus. With `CAD` and `DIST` still set, run
`just solve-contract out/ANOTHER_FRESH_DIRECTORY` for the constraint
fixtures, worker diagnostics and interactive drawing replay.

For extrusion, set `PYTHON` to an interpreter with OCP and lib3mf and
run `just profile-contract out/FRESH_PROFILE_DIRECTORY`. This exercises
keyboard authoring, validation failures, history and project recovery,
Prepare and CLI replay. The STEP and 3MF readers compare geometry with
the drawing at both widths. Older v2 readers through M9.3 refuse the
new operation tags. Keep original files and a complete matching build.
See the [local Cadrum binding](../../vendor/cadrum/LOCAL.md) for source,
license and the scope of the live single-shell validation query.

With the same environment, run `just revolve-contract out/FRESH_REVOLVE_DIRECTORY`
to check the CLI, both worker entry points, drawing from a blank part,
project recovery, edits and independent STEP measurements.

For both drawings from blank, point `DIST` at the independently built
site containing just `cad-studio/` and `cad/` and use the matched CLI.
Run `just author-contract out/FRESH_AUTHOR_DIRECTORY`. It retains the
first accepted solids, subsequent commands, fresh-profile imports, STEP
and Prepare downloads and assembly snapshots. Repeat an edit sequence
with `cad --json solid replay plate-commands.json --source plate-source.json
--evaluate --out NEW_DIRECTORY` from the results directory. Substitute
`bushing` for `plate` for the other drawing.
