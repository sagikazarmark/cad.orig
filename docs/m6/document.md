# Source and edit contract · experimental 1

## What survives

Use a registered `Design` (`format_version:1`, proposed model
`solid-part`, `model_version:1`) with a strict typed payload. One
catalog entry covers many parts. The catalog entry selects trusted
Rust code; input can only select closed data variants. The lab reads
**payloads only** with its own `experimental:1` marker. No production
reader accepts them. Freeze a production vocabulary and explicit importer
after review; never reinterpret an experimental tag as a released version.
No new document kind, per-feature project documents, database, external
script, mutable asset link or sidecar B-rep. A new kind duplicates catalog,
validation and recovery. A shared asset introduces cross-document version,
trash, CAS and availability questions. Revisit only if explicit linked
libraries or large authorized imports justify them.

[JSON Schema 2020-12](../../experiments/m6/schema.json) is structural.
[Rust](../../experiments/m6/src/document.rs) enforces byte limits, names,
types and geometry. Complete [plate](../../experiments/m6/fixtures/plate.json),
[two lugs](../../experiments/m6/fixtures/pair.json),
[key](../../experiments/m6/fixtures/key.json) and
[build failure](../../experiments/m6/fixtures/empty.json). For example:

```json
{
  "experimental":1,
  "parameters":[
    {"id":"w","expr":{"mm":100}},
    {"id":"d","expr":{"mm":60}},
    {"id":"h","expr":{"mm":5}},
    {"id":"r","expr":{"mm":4}},
    {"id":"dia","expr":{"mm":4.5}},
    {"id":"inset","expr":{"mm":8}},
    {"id":"two","expr":{"scalar":2}},
    {"id":"hw","expr":{"div":["w","two"]}},
    {"id":"hd","expr":{"div":["d","two"]}},
    {"id":"x","expr":{"sub":["hw","inset"]}},
    {"id":"y","expr":{"sub":["hd","inset"]}}
  ],
  "history":[
    {"id":"base","label":"Rounded blank","op":{"round":["w","d","h","r"]}},
    {"id":"tool","label":"Through drill","op":{"drill":["dia","h"]}},
    {"id":"cut","label":"Four holes","op":{"pattern":["base","tool","x","y",false]}}
  ],
  "roots":["cut"]
}
```

IDs are case-sensitive opaque ASCII `[A-Za-z0-9_]{1,32}`, unique across
features and parameters here, scoped to a design. Allocate new opaque
IDs for insertion; never recycle on deletion. Preserve on undo. Labels
may repeat; reordering a list or editing a label never retargets a link.
Parameter IDs double as symbols in the lab. Add independent human labels
to production parameters and resolve typed names to IDs before acceptance.
The history owns feature definitions; every feature owns one result
(implicit role). `roots` names distinct finished outputs, including both
consumers of a common input where requested. Ports are immutable values.
No consuming operation mutates the stock, and an intermediate body is
hidden unless explicitly requested for inspection or named as a root.
Temporary drill solids can never be roots. First UI: one final body;
reserve independent stable body IDs pointing to `(feature,port)` when
multi-body root replacement must preserve occurrence links. Never infer
that a deleted/replaced root is the same part by index or shape.

|Lab operation in operand order|Type and local meaning|
|---|---|
|`box(w,d,h)`, `round(w,d,h,r)`|Lengths → rectangular stock (sharp or rounded). Origin center of underside; XY plane, RH +Z. Four lines and tangent quarter arcs for `round`.|
|`fillet(stock,r)`|Sharp stock → rounded stock only. All four original vertical edges.|
|`drill(dia,h)`|Lengths → tool, centered on Z from −1 to h+1 mm.|
|`pattern(stock,tool,x,y,suppressed)`|Stock + equal-height drill and positive lengths → solid; all four signs; true returns stock and no live hole frames.|
|`bore(stock,tool,x,y)`|Same inputs except signed offsets and no flag → one hole.|
|`turn(solid,angle)`, `move(solid,x)`|Stock or solid → solid, rotate about local Z in degrees or translate along +X. These change modeled geometry.|
|`common(a,b)`|Two stock/solid inputs → exactly one solid or build error.|

Use named fields and explicit roles when arity evolves. Migrate by
model version, with tests preserving IDs, inactive features, order,
roots, bindings and failed-but-saveable inputs. Reject future versions
in any project entry before writing anything. Store no compiled order,
computed numbers, worker IDs, undo history, selections or tessellations.
Proposed `datum.xy` is a part-local frame, with X,Y,Z basis and mm origin;
`offset(datum.xy,h)` defines a top construction plane without picking.
These are reserved design extensions, outside the lab grammar.

## Expressions and bounds

One typed node per named value. Fixed binary syntax `{"sub":["hw","inset"]}`
prevents precedence, locale and implicit-unit ambiguity. Resolve even
unused definitions. `mm`, `deg` and `scalar` literals are finite f64.
Add/subtract like dimensions; multiply with at least one scalar;
divide by a scalar preserving type, or divide like types into scalar.
Zero including −0 fails. Negative literals allowed, no implicit unit
conversion. Reject overflow before use. Compute in declared order;
no reassociation, dynamic evaluation, user callbacks, ambient state,
loops, recursion in source, I/O or general interpreter. Human entry
`w/2 - inset` can lower to the shown nodes; programmatic clients submit
the same data. Degree values convert to radians at the kernel boundary.
Use closed arithmetic and a small sorted traversal; [crate comparison](research.md#bound-expressions-and-validate-the-whole-graph-before-replay).

Lab: 1 MiB raw and pretty JSON; strict structs and default serde_json
recursion guard, ≤64 expression nodes/dependency depth, ≤128 features,
≤32 roots, ≤128 UTF-8 bytes per feature label, |value| ≤10,000,
stock spans 0.1–1,000 mm, radius ≥0.05 and `2r+0.01 < min(w,d)`,
drill diameter and h ≥0.1. Require at least 0.01 mm extra margin
between a hole radius and each rectangular tangent limit (half span
minus corner radius); conservative near rounded corners. Positive
pattern offsets ≥ radius+0.01. No coincident through end faces.
Fixed four copies and single binary common; no user-controlled DNF
distribution. Budgets bound structure, not OCCT time or surface growth.
For release cap at 32 features, one root, four pattern members, one cut,
fixed XY frame, no nested patterns or arbitrary common; bound transformed
extents and mesh bytes too. Require the existing worker watchdog.

The [project](../m4.5/format.md) charges pretty **enveloped** designs.
An illustrative envelope around the raw sample measures ~1.9 kB
(two-space JSON); the 100-step stress doc is 6,843 compact bytes.
Check the actual registered pretty writer before commit, including
embedded copies. Recheck 1 MiB each, ≤8 documents **including trash**,
9 MiB total, and existing assembly/source limits separately. Eight
full designs leave little room for plan and metadata growth. Reject
overflow atomically, offer private standalone export. No limit changes.

## Validation and findings

Stage 1 bounded decode and envelope, unknown fields/versions and duplicate
keys; 2 IDs, roots, field shapes and budgets; 3 resolve parameter DAG
and units; 4 resolve typed feature DAG (including suppressed definitions),
validate geometric ranges, cardinality and finite placements; 5 execute
and check exact postconditions; 6 mesh and validate requested output.
For a cycle report the actual link chain, including the closing operand.
Sort findings by stage, ID, pointer and code. Release design:

```json
{"stage":"validate","severity":"error","code":"shape.holes",
 "path":"/history/2/op/pattern/3","feature":"cut","parameter":"y",
 "expected":"y >= dia/2 + 0.01 mm","actual":"1 mm; minimum 2.26 mm",
 "repair":"Reduce inset or diameter","revision":18}
```

Paths are escaped JSON Pointers relative to the payload, except envelope
errors. Keep compact `Diagnostic` mapping in shared Rust and structured
detail internal until a versioned external diagnostic schema is reviewed.
Lab emits a first-error string with code and selected IDs or types; it
doesn't implement this rich envelope, exhaustive cycle tracing or a
generic duplicate-key prepass over a `Value`. Test fixtures include
[invalid files](../../experiments/m6/fixtures/invalid/) and
[in-memory mutations](../../experiments/m6/src/tests.rs).

|Code family|Expected → actual example; corrective action|
|---|---|
|`doc.version`, `doc.syntax`, `doc.budget`|v1 → 2, unknown field or excessive bytes/count. Use compatible reader, remove invalid field or reduce inputs.|
|`doc.duplicate`, `root.invalid`|Unique binding → reused ID; body → tool/absent root. Allocate and explicitly rebind, select finished output.|
|`param.missing`, `ref.missing`|Required ID → absent. Restore or redirect; never skip dependent.|
|`param.cycle`, `feature.cycle`, `history.forward`|Acyclic → back-link or tape forward use. Show links; break cycle or move producer earlier.|
|`param.units`, `param.zero`, `param.range`|Length → degrees, divisor → 0, finite bounded value → overflow. Correct unit or operand.|
|`port.type`, `shape.radius`, `shape.holes`|Drill → body; radius too large; holes intersect or leave stock. Choose typed output or change named dimension.|
|`build.kernel`|Single body → `overlap NotOne(0)`. Show operands; edit separation, suppress where a bypass exists or undo. Never publish partial geometry.|

## One mutation boundary

Proposed command, intentionally separate from persisted data:

```json
{"document":"00000000000000000000000000000004","expected_revision":17,
 "edits":[{"update_parameter":{"id":"w","expr":{"mm":120}}},
          {"rename":{"id":"base","label":"Blank 120"}}]}
```

Compare active document and revision before and after staging. A batch
copies intent, applies edits in order by ID, validates the final candidate,
then commits once or returns all findings with no durable changes.
Reserve IDs during staging; no partial success. `insert(after,feature)`
checks uniqueness; `update(id,fields)` excludes identity;
`rewire(consumer,port,producer,role)` checks type and cycles; `suppress`
only with declared bypass, fail on live consumers of lost outputs;
`rename` is presentation only. `delete` returns downstream IDs including
roots/anchors unless the same batch removes or rewires them. No implicit
cascade. `reorder(id,before)` preserves connectivity, shows execution
implications. Undo/redo use accepted snapshots including IDs, issue
fresh increasing revisions, clear redo on a new branch, bound to 64 and
a byte budget; no kernel handles. Invalid drafts stay local and block
export. Valid intent that fails in OCCT remains saveable with Undo.
Only a current successful build can manufacture. See [evaluation](evaluation.md).
