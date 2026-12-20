# Parameters and diagnostics

Implement `parameters::Parameters` on the Serde struct itself. `Default`
supplies the complete initial value; `presets()` supplies named alternatives.
Use `#[serde(deny_unknown_fields)]` on each object. An absent required value
fails validation. An `Option<T>` can be missing or null. Use simple enums
with explicit serde names, nested objects and homogeneous structured lists.
Keep UI metadata on the field. Example:

```rust
/// Distance between the inner face and one edge of the device.
#[schemars(title="Side clearance", range(min=0.1, max=0.8),
           extend("x-unit"="mm", "x-step"=0.05, "x-slider"=true))]
side_clearance: f64,
```

`Spec::of::<T>()` derives an inline JSON Schema 2020-12 with Schemars
1.2.3 and preserves field order. The root `default` equals
`Design::new(&T::default()).parameters`. `cad describe MODEL --json`
exposes `id`, `name`, `version`, `description`, `schema`, `defaults`
and `presets`. A remote consumer must still call `cad validate`; JSON Schema
cannot describe every mechanical rule. The [form](forms.md) handles
conditional display, custom fields, option defaults and controlled edits.

## Where a mistake is caught

1. Parse the outer `Design`. Reject unknown keys, missing identity, malformed
   JSON or invalid types. Check format, ID and recipe version.
2. Walk derived `properties`, `required`, `items`, simple nullable arms,
   inclusive `minimum` / `maximum`, string length and array cardinality.
   Serde checks shape, integer width, enum membership and unrecognized keys.
   `serde_path_to_error` 0.1.20 captures a structural error. Multiple simple
   limits can be reported together; type decoding stops at the first failure.
3. Only a well-formed value enters `Parameters::validate`. Return a
   `Diagnostic::error` for an impossible wall, hole, lip or conflicting
   option. `Diagnostic::warning` preserves generation, e.g. for a tight foot.
   Both carry JSON Pointer `path` relative to the parameters (envelope errors
   target the document), stable `code`, readable `message` and `warning`.
4. `Job::generate::<T>` rechecks at execution. A failure from the kernel,
   tessellation or assembly preparation becomes `geometry.build`. A process
   trap or missing worker is a separate session failure.

Step and slider hints are for editing. They never round imported values.
No general `$ref`, arbitrary combinator, regex or cross-document schema
interpreter is supplied. Implement any additional bounds as semantic rules.
The [washer](../../crates/generators/src/washer.rs) demonstrates minimum
radial material once, shared by every interface.

## Units

All mechanical inputs and poses use mm, including clearance **per side**.
Rack foot clearance is radial; both diameter and total side allowances add
twice the entered value. Counts are integers without units. Rotations use
explicit XYZ degrees; kernel rotations and angular mesh tolerance use radians.
GLB is the only output converted to metres. Use explicit `x-unit` labels
for future percentages versus ratios; no implicit percentage conversion.
`uom`-style dimension checks could help once formulas involve loads, mass or
thermal properties. The current solids take raw `f64` millimetres and
`DVec3`; wrappers around every operator would add conversion points.
