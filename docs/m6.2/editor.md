# Interactive solid parts · private experiment

Open `/studio/?parts&new` for a blank canvas. `/studio/?parts` restores
local projects and adds **New Part**. Without `parts` Studio keeps the
M6.1 reader. `?model=solid-part&parts` explicitly requests the catalog
cube; this is separate from blank creation. See the [tutorial](tutorial.md)
and [transactions](transactions.md).

## What is editable

Name rows in the inspector. Use the left tree to choose features or
parameters. **Move up/down** changes display order; ports stay attached by
ID. The tree shows the output, inactive tools and suppressed cuts. The
inspector gives direct dependencies and consumers. After a successful
change its affected set is the compiler's downstream set, expressed as
IDs for comparison with the CLI. Click **Fit** after large changes.
Viewport hits remain inspection only. No historical feature identity is
derived from generated face numbers. Expand **Tool frames** to inspect
part-local construction origins; they do not add printable bodies.

Use the [v1 operation table and limits](../m6.1/document.md). Boxes are
centered on XY at z=0. Rounded box rounds the four vertical edges of the
extrusion. Cylinder takes a diameter. Translate and right-handed Rotate
use part axes and the origin. Rectangular pattern includes the original;
it produces a collection usable only by another pattern or a cutter port.
Choose ordered solid operands for Union or Intersection. These operations
and Subtract default to making the result printable. Other additions
default to tools. Check **Make printable output** or use **Set output**.
There is exactly one printable root. Only Subtract can bypass its cutters.

Select stock before **Subtract**. Choose existing cutters in order, or
choose a new primitive under **Cutter source**. Fill its dimensions,
placement and optional pattern. Review target, tool, offsets, pitches,
counts and output before applying. This is a single batch. Cancel leaves
no tool or parameters. Use ordinary separate tool features for a rotated
cutter. Change an existing port with its selector. To change cutter count
create a replacement operation. **Delete** rejects dangling uses.
**Rewire and delete…** explicitly redirects all shown shape uses and
the root to the selected replacement in one validated transaction. A
parameter must be unbound or have all references repaired before deletion.

## Dimensions

* `20mm`, `90deg`, `2`, `width / 2` use the shared expression parser.
  Scalar counts take no suffix. Input errors stay local; semantic checks
  run on Apply. Parameters show their formula with current symbols.
  Native suggestions list compatible symbols. Typing one directly binds
  its ID. To define a computed value by name choose **Add parameter**.
* New expressions and literals allocate ordinary parameters. Dimensions
  are processed in form order; first available `p1`, `p2`, … and `f1`,
  `f2`, … exclude every occupied or session-reserved ID. The symbol is the
  field name followed, on collision, by the first free suffix from 2.
  Explicitly chosen symbols must be unique. Earlier dimensions can be
  referenced when building the first primitive. No hidden ownership
  convention or implicit cleanup. Discover and delete unused rows by hand.
* Rename a label and change its symbol in the parameter inspector to
  promote a dimension while preserving links. Change the parameter's
  expression there to update all uses. In a feature, a literal or formula
  edits the existing single-use definition. Multiple consumers or repeated
  ports require a **Local copy** for a field-only definition, or explicitly
  rebinding to a named parameter. Local copy creates a new definition;
  symbols inside that expression still refer to their originals. Changing
  a symbol never changes stored expression links. Validation covers even
  suppressed and unused definitions. Reopen starts fresh reservations.

The Studio adapter uses Dioxus signals and native controls styled through
Tailwind/DaisyUI. The existing kit continues to supply generator selection,
export, status, file and viewport controls. One draft spans a variable
set of expression, port, role, axis, output and optional cutter fields;
the same surface handles names. A second fixed form submission cycle would
split this batch. Existing Dioform placement and Schemaform editors are
unchanged. No additional application JavaScript or viewport changes.
Debug mode exposes the most recent accepted command for a local test
observer. It never writes a command log into project data.
