# Solid part v1

The [catalog](../../crates/generators/src/lib.rs) selects `solid-part`
with `format_version: 1` and `model_version: 1`. Its `parameters` object
is defined by the [generated payload schema](schema.json) and
[Rust types](../../crates/generators/src/solid_part/mod.rs). See the
[complete plate](../../examples/solid/plate.json). The M6 `experimental`
payload has no registration or implicit migration.

* `parameters` is a list of `{id,symbol,label,expr}`. `history` is a list
  of `{id,label,suppressed,op}`. Both lists are ordered for display.
  IDs share one namespace, case-sensitive ASCII `[A-Za-z0-9_]{1,32}`.
  Symbols are unique parameter names using the same alphabet, with a
  non-digit first character. Labels may repeat, 1–128 UTF-8 bytes,
  nonblank, no control characters. Keep IDs stable when translating labels.
* Numeric fields of operations bind to a parameter's sole value output by
  **ID**. Shape links and the required `root` are `{id,role}`; roles are
  `solid` or `pattern`. Select exactly one `solid`. Every dependency must
  exist even in inactive branches. Both graphs allow forward references.
  Resolve the smallest ready ASCII ID first, separately respecting operand
  order. The exact feature list is the active closure in this order.
* No transient state, generated meshes, sketches, external inputs or raw
  topology handles. Derived data including frames stays outside the Design.
  Unknown fields fail. Named objects cannot be positional arrays. Units,
  axes, roles and operators must be strings. Use `cad validate FILE --json`
  on raw bytes. A JSON map
  constructed elsewhere cannot recover overwritten duplicate keys.

## Expressions

`{"literal":{"value":3,"unit":"mm"}}`, `{"ref":{"id":"width"}}` or
`{"binary":{"operator":"div","left":{"ref":{"id":"width"}},"right":{"literal":{"unit":"scalar","value":2}}}}`.
Units are `mm`, `deg` and `scalar`. Use `add` and `sub` for like units,
`mul` with a scalar, `div` by a nonzero scalar or like-unit ratios.
There is no implicit mm suffix or squared unit. Resolve each named value
once per compilation. Binary64 with round-trip JSON decoding on both
targets, explicit parse tree order, canonical computed zero, no
reassociation or approximate equality for input signatures. Reject both
signs of zero as divisors, nonfinite results and magnitudes above 10000
at **each** node. Degrees convert only for rotations.

The text adapter recognizes decimal numbers (optional exponent), optional
`mm`/`deg`, ASCII symbols, parentheses, unary minus, then `* /`, then
`+ -`, left associative at equal precedence. Bare numbers are scalars.
`width / 2 - inset` resolves names during the command. A negative literal
is signed; other negation multiplies by scalar −1. Display fully
parenthesizes binary operations using current symbols. No assignments,
functions, loops, file access or code evaluation. Text is limited to 32768
bytes and parser descent 32. The persisted tree alone is authoritative.

## Operations and limits

Right-handed part coordinates, millimetres. See [evaluation](evaluation.md)
for rejection and postconditions.

|`op` variant|Properties and result|
|---|---|
|`box`|`width,depth,height`; centered on XY at underside Z0, rises +Z.|
|`rounded_box`|Same plus `radius`; four straight edges and tangent quarter circles extruded as one closed profile.|
|`cylinder`|`diameter,height`; origin at base, axis +Z.|
|`translate`|`input` solid; signed `x,y,z` in fixed part axes.|
|`rotate`|`input` solid; right-hand `angle` about fixed `axis` (`x`,`y`,`z`) through part origin. For a pivot P translate −P, rotate, translate +P. Apply upstream operations first.|
|`rectangular_pattern`|`input` solid or pattern; `count_x,count_y` scalar integers 1–16 and signed `pitch_x,pitch_y` lengths. Includes the original at (0,0). Y outer, X inner, then each input member; add `(x*pitch_x,y*pitch_y,0)`. Output is a collection.|
|`union`, `intersection`|`left,right` solids in declared order.|
|`difference`|`target` solid and ordered `cutters` (1–32 solid or pattern links). Only this operation supports `suppressed:true`; bypass returns the target.|

* 64 parameters, 32 features, 16 tree levels per expression, 1024 total
  expression nodes. Positive primitive spans 0.1–1000 mm inclusive,
  R≥0.05 and `2R+0.01 < min(width,depth)`. Degrees within ±3600,
  repeated pitch magnitude ≥0.1 mm. Conservative reach ≤2000 mm:
  use half-width + half-depth + height (or radius + height), add absolute
  movements and pattern spans, retain reach on rotation, maximum on a
  binary join, target on subtraction. This can reject a small final shape.
* Checked multiplication of nested counts, 64 placements summed across
  all patterns, 96 rigid movements including those placements, 32 binary
  Boolean calls counting each cutter, ≤128 expanded primitive operands per
  result. Validate even suppressed and unreachable definitions. Cap each
  generated mesh at 200000 triangles after tessellation.
* Raw ingress checks bytes and duplicate keys before decoding a Value.
  Generic safety ceiling: 4096 elements per array, 4096 members per object,
  keys ≤256 bytes, serde_json recursion guard. Existing application models
  use smaller collections. 1 MiB raw standalone and pretty Design; project
  maximum 9 MiB, eight entries including trash. Project format and storage
  unchanged. Files and commands from outside the application must use
  the bounded reader and `generators::preflight` before deserialization.

Schema covers structural types, closed objects, required fields, enums,
recursive `$ref`, `oneOf`, history and parameter cardinality. The shared
Spec walker implements limited bounds and optional-field traversal; Serde
and the semantic compiler enforce the contract. Draft 2020-12 alone cannot
establish units, unique identifiers, graph validity, budgets or shape.
Schemaform's automatic editor cannot render the recursive operation choices.
Studio dispatches to a read-only view. Keep the payload schema for tools.
