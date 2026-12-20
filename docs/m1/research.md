# M1-01 · Choosing the model, form and export boundaries

**Keep the proven Rust/OCCT worker and CLI.** Derive an inline form schema from
each typed parameter struct. Use one explicit catalog for discovery, decode
back to that struct before building, and share complete versioned JSON files.
Use one ZIP dependency for bundles and a small 3MF Core writer.

Timeboxed source review, 2026-12-20. Versions below identify the upstream
sources examined; release dates and repository status are maintenance signals.
Only [M0.5](../m0.5/decision.md) supplies local execution evidence here.
These are recommendations for [M1](plan.md), without comparative build,
performance or conformance claims. **Dual** means MIT OR Apache-2.0.

## Authoring solids and assemblies

| Candidate | Evidence and consequence |
|---|---|
| [cadrum 0.9.3](https://docs.rs/crate/cadrum/0.9.3) (MIT, Dec 2026) | Headless static OCCT, STEP and tessellation on native and browser WASM. Existing [workload checks](../m0.5/workloads.md) justify retaining it. Keep direct `Solid` access, small cut/pattern helpers and separate quality policies. Static OCCT, archive provenance, relinking and design rights remain [release blockers](../m0.5/distribution.md). |
| [opencascade 0.3.0](https://github.com/bschwind/opencascade-rs) (LGPL-2.1, Aug 2026) | Embedded OCCT build or system dynamic linking; attractive for desktop packaging. A switch would require requalifying the wrapper, browser toolchain and geometry. |
| [Truck](https://github.com/ricosjp/truck) (Apache-2.0) | Rust NURBS/B-rep, JS bindings and [STEP I/O](https://github.com/ricosjp/truck/tree/master/truck-stepio). Repository active in Dec 2026; [truck-modeling 0.6.0](https://crates.io/crates/truck-modeling/0.6.0) dates to Sep 2024. Strong alternative if static OCCT blocks release; first repeat boolean, fillet, shell and STEP round trips on both targets. |
| [Fornjot](https://github.com/hannobraun/fornjot) (`fj` 0.49, 0BSD) and [Fidget 0.6](https://docs.rs/crate/fidget/0.6.0) (MPL-2.0) | Fornjot's early B-rep repository is archived. Fidget released Dec 2026 and targets implicit surfaces; extracting a mesh leaves exact STEP construction unresolved. |

Both Python references are Apache-2.0 projects with STEP and 3MF export.
[build123d 0.15.0](https://pypi.org/project/build123d/0.15.0/) (Dec 2026,
`nanocct` 8.0.x) offers explicit algebra or contextual builders and a
[labelled compound tree with local/global locations](https://github.com/gumyr/build123d/blob/v0.15.0/docs/how_to/assemblies.rst).
[CadQuery 2.8.0](https://pypi.org/project/cadquery/2.8.0/) (Jun 2026,
`cadquery-ocp` 7.9.x) chains [workplanes and selectors](https://github.com/CadQuery/cadquery/blob/v2.8.0/doc/primer.rst)
and supports [assembly constraints](https://github.com/CadQuery/cadquery/blob/v2.8.0/doc/assy.rst).
Borrow explicit part functions, named placements and repeated features.
Store one solid per definition, separate occurrence and print transforms,
and stable application IDs independent of face order. Defer a constraint
solver and implicit selection stack. Either Python stack adds a second
runtime; pin its kernel separately when checking reference dimensions.

## From Rust fields to editable values

Use [Serde 1.0.230](https://github.com/serde-rs/serde-rs.github.io/blob/master/_src/container-attrs.md) and `serde_json`
1.0.157 (dual) for the wire contract. Pin [Schemars 1.2.3](https://docs.rs/crate/schemars/1.2.3)
(MIT, Oct 2026): upstream explicitly allows the generated structure to
change within semver. Derive `JsonSchema` on the type; sampling a default
misses enum alternatives. Select the [2020-12 deserialization contract](https://docs.rs/schemars/1.2.3/schemars/generate/struct.SchemaSettings.html),
`inline_subschemas = true` and `preserve_order`. Inlining repeats definitions
but avoids a resolver for small models. Recursive definitions can still
emit `$ref`. Snapshot every registered schema and check the supported
vocabulary on upgrades.

* **Form subset:** nested closed objects, required fields, booleans, strings,
  string enums, finite numbers/integers, homogeneous arrays, nullable values
  (including `anyOf` with null), inclusive numeric bounds and length/count
  limits. Keep recursion, arbitrary unions, remote references and schema
  logic outside the contract. Flag unsupported shapes during registration
  tests. Accept only trusted compiled schemas.
* **Metadata:** derive descriptions from docs, ranges from attributes and
  defaults from `Default`. JSON Schema [`default` is an annotation](https://github.com/json-schema-org/json-schema-spec/blob/2020-12/jsonschema-validation.xml#L1153).
  Use [Schemars `extend`](https://docs.rs/schemars/1.2.3/schemars/derive.JsonSchema.html)
  for `x-unit`, `x-step`, `x-slider`, `x-advanced` and sibling equality via
  `x-visible-if`. A step is an editing hint. Visibility never waives a
  constraint. Keep hints optional for CLI consumers.
* **Validation:** check envelope/version and supported bounds, decode with
  `deny_unknown_fields` on each object and [serde_path_to_error 0.1.20](https://docs.rs/serde_path_to_error/0.1.20/)
  (dual), then run typed cross-field checks before the kernel. Report
  [JSON Pointer](https://www.rfc-editor.org/rfc/rfc6901) paths, stable codes,
  severity and actionable text. For example, reject a wall that consumes
  the cavity; warn separately about unverified fit. Repeat in worker and CLI.

| Other 2026 releases reviewed | Trade-off |
|---|---|
| [Facet 0.46.5](https://docs.rs/crate/facet/0.46.5) + [facet-json-schema 0.46.1](https://docs.rs/crate/facet-json-schema/0.46.1), [bevy_reflect 0.20.1](https://docs.rs/crate/bevy_reflect/0.20.1) (dual) | Rich field metadata or runtime reflection for a general inspector; adds a second type description system. A custom derive would also have to follow Serde renames, optionals and nesting. |
| [serde-reflection 0.7](https://docs.rs/crate/serde-reflection/0.7.0) (dual), [ts-rs 12](https://docs.rs/crate/ts-rs/12.0.1) (MIT) | Wire-format tracing can require samples; TypeScript declarations target JS clients. Neither supplies our field limits and form controls directly. |
| [validator 0.21](https://docs.rs/crate/validator/0.21.0) (MIT), [garde 0.23](https://docs.rs/crate/garde/0.23.0) (dual), [serde_valid 3.2](https://docs.rs/crate/serde_valid/3.2.0) (MIT) | Nested/custom rules, contextual validation or schema-style derives. Schemars recognizes selected validator/garde attributes. Revisit if field rules grow; cross-part errors and nonblocking warnings still need a domain contract. |
| [jsonschema 0.66.1](https://docs.rs/crate/jsonschema/0.66.1) (MIT) | Full dialect validator useful for independent fixture checks or broader schemas. Disable default HTTP/file retrieval for offline use. The narrow M1 checks make no claim of general JSON Schema compliance. |

## Forms

Build a kernel-free Dioxus component on [0.7.10 `FormData`](https://docs.rs/dioxus-html/0.7.10/dioxus_html/events/struct.FormData.html)
(dual, Jul 2026). Bind `value()` and `checked()` to controlled inputs.
Keep raw text such as `-` or `1.` by field path while editing; block new
jobs and exports on invalid drafts, retain the last good preview, and clear
drafts on reset, preset, import or model changes. Give list rows stable
keys and remap indexed diagnostics after removal.

* [dioxus-forms 0.1.0](https://docs.rs/crate/dioxus-forms/0.1.0) (Dec 2025,
  dual) supports Dioxus 0.7, touched state, validation and dynamic arrays
  with manual registration. [dioxus-form 0.1.3](https://docs.rs/crate/dioxus-form/0.1.3)
  (Jan 2025, dual) serializes structs to forms but targets 0.6 and documents
  vector editing limitations. Both leave integration work for this schema.
* [RJSF 6.11.1](https://github.com/rjsf-team/react-jsonschema-form/blob/v6.11.1/packages/docs/docs/api-reference/uiSchema.md)
  (Apache-2.0, Nov 2026) pairs a field-shaped `uiSchema` with widgets and
  [AJV validation](https://github.com/rjsf-team/react-jsonschema-form/blob/v6.11.1/packages/docs/docs/usage/validation.md).
  [JSON Forms 3.9.0](https://github.com/eclipsesource/jsonforms/blob/v3.9.0/packages/core/src/models/uischema.ts)
  (MIT, Dec 2026) uses pointer-scoped controls, layouts and
  [conditional rules](https://github.com/eclipsesource/jsonforms/blob/v3.9.0/packages/core/src/util/runtime.ts).
  Borrow UI hints and conditions. Embedding a JS renderer adds another
  state bridge; reconsider separate layout documents for multiple layouts
  per model.

## Catalog, replay and sharing

Use [typed `Parameters` and `Build`](model-api.md) with one explicit list
of registrations. Erase the type only for catalog metadata, validation and
dispatch through a JSON envelope. Test duplicate IDs, defaults, presets
and identical discovery with and without the kernel. A closed enum couples
every consumer to each model. [inventory 0.3.27](https://docs.rs/inventory/0.3.27/inventory/#webassembly-and-constructors)
supports WASM with constructor caveats; [typetag 0.2.23](https://docs.rs/crate/typetag/0.2.23)
inherits them. [linkme 0.3.40](https://docs.rs/crate/linkme/0.3.40) uses linker
sections and omits WASM from its platform table. All three are dual and
released in 2026. Distributed registration buys little for a compiled list.

[OpenSCAD's Customizer](https://github.com/openscad/openscad/blob/master/src/core/customizer/ParameterSet.cc)
stores named sets and a file version; [confique 0.5](https://docs.rs/crate/confique/0.5.0)
(dual, Nov 2026) merges layers. For repeatable jobs, expand the chosen
preset into a complete `format_version`, `model`, `model_version`,
`parameters` document. Reject conflicting sources, missing required values
and unsupported versions. Require explicit migration for incompatible changes.
Share by local file; URL [fragments](https://developer.mozilla.org/en-US/docs/Web/URI/Reference/Fragment)
avoid sending parameters in HTTP requests but expose them to page scripts,
history and copied links. Keep private designs off public links.

Record normalized inputs, generator revision, kernel/archive identity, units,
quality/tolerances and artifact checksums with the job. Compare decoded values
and geometry within tolerances across targets. ZIP timestamps, timings and
STEP headers can vary. For future cross-language content IDs use a defined
encoding such as [RFC 8785](https://www.rfc-editor.org/rfc/rfc8785);
preserving form order alone cannot provide canonical JSON.

## Manufacturing archives

Use [zip 4.6.1](https://docs.rs/zip/4.6.1/zip/write/struct.FileOptions.html)
(MIT, Sep 2025; [upstream](https://crates.io/crates/zip) reached 9.10 in
Dec 2026). Keep defaults off and select only the Rust Deflate backend;
review the older pin on upgrades. Fix entry order, timestamps and safe
relative names. Keep the general bundle with configuration, manifest and
artifacts separate from the slicer's 3MF package.

[3MF Core 1.4.0](https://github.com/3MFConsortium/spec_core/blob/1.4.0/3MF%20Core%20Specification.md)
allows Stored or Deflate ZIP. Write `[Content_Types].xml`, `_rels/.rels`
with the StartPart relationship and `3D/3dmodel.model` in millimetres.
Escape XML, give mesh resources positive unique IDs and reference them
from build items. Convert placement to the spec's row-vector order; test
rotation plus translation. Use fine geometry, excluding reference bodies.
Reconcile shading seams: each manifold edge must share the same two
vertex indices in opposite directions. Check outward winding, degeneracy,
counts, bounds and poses with an independent reader. Core geometry carries
no guarantee of printable layout, slicer profiles or editable B-reps.

Alternatives: [threemf 0.8.1](https://docs.rs/crate/threemf/0.8.1) (0BSD)
describes limited functionality. [lib3mf 0.1.7](https://docs.rs/crate/lib3mf/0.1.7)
(MIT) and [lib3mf-core 0.4](https://docs.rs/crate/lib3mf-core/0.4.0)
(BSD-2-Clause) include broader reading, writing and extension handling.
All three published in 2026. Revisit for import or materials. Prefer the
separate [Consortium lib3mf 2.5.0](https://github.com/3MFConsortium/lib3mf/releases/tag/v2.5.0)
(BSD-2-Clause, Feb 2026) as a native interoperability check; embedding
another C++ SDK would expand worker provisioning. Owning the small writer
leaves spec compliance and regression checks with us.
