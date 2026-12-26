# Runtime model forms (M1)

Run `just model-forms-m1` with the checkout's pinned Rust, WASM and Node
tools. Set `CHROME` to a local Chromium executable to skip the Playwright
browser download. This builds `dist/forms` and writes each run to a fresh
`out/model-forms-m1.*` directory. No worker, GPU or OCCT is required.

Serve `python3 -m http.server 8080 --bind 127.0.0.1 --directory dist`,
open <http://127.0.0.1:8080/forms/?dynamic>, paste this object and click
**Load model**. Try `0`, `-`, then `10` for the width. Load another object
in the same tab to replace the entire editor.

```json
{
  "identity": {"source": "local", "id": "plate", "revision": "1"},
  "name": "Plate",
  "description": "Set the stock width and material.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "type": "object",
    "properties": {
      "material": {"type": "string", "enum": ["Steel", "Brass"]},
      "width": {"type": "number", "exclusiveMinimum": 0, "x-unit": "mm"}
    },
    "required": ["material", "width"],
    "additionalProperties": false
  },
  "field_order": ["width", "material"],
  "defaults": {"width": 40, "material": "Steel"},
  "presets": [{"name": "Narrow", "values": {"width": 20, "material": "Brass"}}]
}
```

## Host contract

1. `parameters::descriptor::ModelDescriptor` owns all metadata. For built-ins
   use `ModelDescriptor::from(&spec)`. Keep the `Spec` for typed validation,
   including `validate_source`. `Design` v1 and its wire format are unchanged.
   The source scopes the local ID; providers should change the revision when
   the definition or its semantics change. Labels are display text.
2. Call `dioxus_parameters::FormModel::new` once per load. Handle its
   `Diagnostic` on failure. Clone the returned handle across renders and give
   `DescriptorForm` the handle and an object `value`. Increment `reset_id` to
   replace the seed on the same handle. Installing a fresh handle always
   replaces the form, even with identical metadata. Parent echoes are safe.
3. `onstate` includes initialization and validity changes. `onchange` reports
   edits, including preset/reset/undo. `Draft.values` holds canonical JSON;
   `blocked` keeps literal input text by JSON Pointer. Use `projected()` for
   display and submit only valid data. Attach a provider's `Findings` to the
   exact `Draft.id` it checked. Late results are ignored. Warnings are advisory.
   The legacy `ParameterForm` uses the same mounted renderer and retains
   `Spec` checks. Its untagged `external` prop still requires the caller to
   discard stale build replies.

The demo preflights raw JSON (including duplicate keys). The supported
draft 2020-12 subset uses named object properties, explicit root field order,
numbers, integers, booleans, strings, string enums, required fields and
inclusive/exclusive bounds. The dialect defaults to 2020-12. Existing nested
objects, homogeneous arrays, nullable fields, local `#/$defs/` references and
CAD hints also go through Schemaform. Sliders need finite increasing inclusive
bounds and a positive step. Descriptor limits include 256 KiB, 32 levels,
8192 JSON nodes across schema and seeds, 256 root fields and 64 presets.
Missing values stay absent; schema `default` annotations do not populate the
seed. Presets replace the whole value. Schema validity cannot establish
model-specific constraints or guarantee a successful geometry build.

For the separate worker-backed check, run `just project-build` and
`RESULTS=out/model-forms-m1-previews-1 node scripts/model-forms-m1-apps.mjs`
with a new destination. This checks a Customizer washer edit and both
occurrences of a shared spacer in `examples/mount.json`. Runtime loading is
confined to the forms demo; there is no script execution or persistence.
