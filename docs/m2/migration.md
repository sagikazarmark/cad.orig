# Studio migration

## What we integrated

No sibling checkouts were available. Inspected read-only shallow clones
under `out/upstream/`, their manifests, README files, examples, browser
tests and source. `cargo search` confirmed the two published form releases.

| Project | Pin and interface inspected |
|---|---|
| [Dioform](https://github.com/sagikazarmark/dioform/tree/b756aafe48f513be56f55700df3752035e1f0609) | 0.10.0, `dioxus-field` feature; [input helpers](https://github.com/sagikazarmark/dioform/blob/b756aafe48f513be56f55700df3752035e1f0609/docs/input-helpers.md), `parsed_inputs.rs`, `tracer_bullet.rs`. Typed paths, field metadata and parse blockers. [Placement example](dioform.md). |
| [Schemaform](https://github.com/sagikazarmark/schemaform/tree/dfb76c2e90700e749d54d443bfae66ea5fbf17d3) | `schemaform` + `schemaform-dioxus` 0.9.0, defaults. [Adapter guide](https://docs.rs/schemaform-dioxus/0.9.0/schemaform_dioxus/), `handle.rs`, `render.rs`, `scalar_array_facade.rs`. Trusted Draft 2020-12 only. |
| [Dioxus DaisyUI Components](https://github.com/sagikazarmark/dioxus-daisyui-components/tree/bc4656cef841c87b4483c05aa407de0e34aecf64) | Cargo library at that full Git revision (0.1.0, no preview); `schemaform_daisyui` composition example, control matcher and browser tests, `schemaform_daisyui_collection`, `Slider`, `InputField`. Its primitives pin is `8db95e8d6e024f3181547100ba74724db0793780`. |

All three declare Rust 1.92 minimum. The workspace stays on 1.100.1, one
Dioxus/core/hooks/signals 0.7.10, dioxus-field 0.9.0, wasm-bindgen
0.2.130. `dioxus-field` conveys value, metadata, commit and focus exit.
Only Dioform owns occurrence properties. Schemaform owns every generated
field, including the washer schema from `generators` with kernel disabled.
Browser focus and IME resynchronization need the Dioxus document provider;
the adapter's `document::eval` bridge needs CSP permission for `unsafe-eval`.

## Build and update

Use the existing `devenv shell`, `npm ci`, then `sh scripts/ui.sh forms studio`.
The CSS-only command is `studio-css` or `python3 scripts/css.py`. Tailwind
and its CLI are 4.3.5; daisyUI 5.8.3 is the kit's documented minimum. To
update, review a new Git revision, edit the workspace pin, resolve and
review `Cargo.lock`, update the exact npm pins and lock together, then
repeat the browser matrix. `cargo metadata --locked` locates the actual
kit. The build stages component Rust sources without examples at
`target/css-components`; `web/app.css` scans that path and the three UI
crates. `app.css` ships next to each UI with relative links. There is no
CDN, `dx` build or styling step in the worker.

## First release proof

Before switching Studio, `sh scripts/ui.sh forms` and
`RESULTS=docs/m2/evidence/slices node scripts/slices2.mjs` exercised
`/forms/?washer`. `target/release/cad validate docs/m2/evidence/slices/design.json
--json` returned `{"valid":true,"diagnostics":[]}`. The test checks actual
computed borders, sizes, radii, theme backgrounds, Enter, Tab, Space, Escape,
rejected submission, cancel, apply and reset. No worker or canvas.
[Light](evidence/slices/light.png) · [dark](evidence/slices/dark.png) ·
[measured styles](evidence/slices/slices.json) · [M1 baseline](baseline.md).

## Generated forms

The old `Field`, JSON updater, row key map, recursive renderer, numeric
buffer, schema helper module and `form.css` are retired. The host now uses:

```rust
ParameterForm {
    spec: spec.clone(), value: design(), reset_id: load_id(),
    onchange: move |next| edit(next), external: current_worker_diagnostics,
}
```

`reset_id` changes on an accepted external load. The adapter keys an iterator
fragment by that ID and recipe. A key on a static child left the previous
form mounted in Dioxus 0.7.10: fill `-`, then load Evening practice; the
JSON changed to 112.5 and the input stayed `-`. `scripts/forms1.mjs` now
checks both. Reset and presets use `reinitialize`, with complete model
data, preserving neither stale buffers nor stale errors. Worker replies
only replace revision-scoped external findings. The host still checks
`Spec::validate` before scheduling. The worker and CLI recheck on execution.

`live.rs` uses `FormDefinition::compiler` with UI schema `Auto` and explicit
property order, `use_form`, `RenderConfiguration::bind`, `SchemaForm` and
the kit's renderer, presenters and collection add-on. The shell omits
submit for continuous editing. `reader().read()` subscribes; `form_data()`
alone does not. Parse findings point to the exact blocked edit buffers,
including moved rows. Only the outgoing draft projects blocked text as a
string so M1 validation cancels work and invalidates downloads. Domain
findings carry the original code, JSON Pointer, severity and message.
`x-unit` decorates the label. Arrow keys use `x-step`; the optional Slider
feeds the same node. Advanced, conditional hiding and disabling leave data
intact and yield to errors to keep the fix accessible. Collection limits,
row identity, reorder focus, keyboard controls and announcements belong
to Schemaform. Its built-in optional-object presence buttons take daisyUI
styles via CSS because 0.9 has no fixed-object renderer slot.

Schemaform 0.9 rejects nullable containers. In the planner we translate
Schemars' optional `["object","null"]` into an optional object in the
UI copy, use absence for a disabled count-in and project back to null.
The explicit creation default supplies beats and accent. The color picker
uses the `format_input_type` override. The CLI's schema stays unchanged.
The headless structural limits and Serde checks remain authoritative.
The default Schemars settings inline subschemas. The additional
`schemaform_resolves_local_references_in_an_extension_schema` test
passes an explicit Draft 2020-12 dialect and a local `$defs` pointer
through this same compiler, checking both sides of a nested minimum.
This tests Schemaform's reference support. The M1 headless subset still
expects inline schemas.
The washer wall check compares `outside >= bore + 2.0` directly in mm:
one rounded sum, inclusive comparison, no clearance epsilon. Regression
tests include adjacent representable diameters around 4.1.

## M1 compatibility

The four original catalog schemas, defaults, presets, model versions and
diagnostic paths and codes are unchanged. The inclusive wall fix changes
which inputs receive `washer.wall`: 4.1/2.1 mm now passes, and the next
smaller outside diameter still fails. `Design` also derives `JsonSchema`
so the new assembly schema can describe nested designs. The catalog now
includes `assembly`; the manifest adds cache counters. Existing Design
files need no conversion. Schemaform supplies its own presentation and
parse messages for incomplete input. The [headless diagnostics](../m1/parameters.md)
still determine whether a complete document can run.

## Upstream opportunities

* **Schemaform:** A `reader().draft()` projection of canonical data, blocked
  paths/text and validity would avoid stitching together three readers. To
  reproduce, type `5.` into a number; `form_data()` retains the last valid
  number, while `FindingProjection::Parse` and `node(target)` supply the
  current text. A documented live-edit example would also help. Compile
  `{"type":"object","properties":{"x":{"type":["object","null"],"properties":{"n":{"type":"number"}}}}}`
  to see the nullable-container limitation. A null/absent creation policy
  and a container renderer slot would simplify the planner.
* **Workspace compatibility:** with `serde_json/arbitrary_precision`,
  deserialize `{"kind":"preview","capacity":1,"manifest":"{}","encoding":0.1}`
  into the flattened tagged `Response` in `cad-runtime/src/web.rs`. The
  previous `encoding: f64` failed with `invalid type: map, expected f64`.
  Integral times sometimes masked it. Decode via `serde_json::Number`
  for both timings. Normalize outgoing floating spellings to the worker's
  binary64 form for revision checks. Schemaform documents this Cargo
  feature interaction; a link beside its quick start would help adopters.

## Checkpoint verification

The [shell and control notes](presentation.md) and [Dioform reproducers](dioform.md)
cover the other upstream changes worth considering. Test profile:
Chromium 157, `SOFTWARE=1`, both Vulkan ICD variables pointing at Chromium's
SwiftShader ICD. From the developer shell:

```sh
npm ci
sh scripts/ui.sh forms studio auto
ENGINE=podman sh scripts/worker.sh
cargo test --locked --release -p dioxus-parameters -p generators
cargo clippy --locked --release --target wasm32-unknown-unknown -p studio -p dioxus-parameters -- -D warnings
python3 scripts/graphs2.py
node scripts/forms1.mjs
node scripts/slices2.mjs
node scripts/routes1.mjs
node scripts/test1.mjs
node scripts/recovery05.mjs
```

The checkpoint used the existing M1 lab for recovery. See [graphs](evidence/graphs.json),
[Studio checks](evidence/migration/browser.json), [planner checks](evidence/migration/forms.json),
[recovery](evidence/migration/recovery2.log), and [direct URLs](evidence/migration/m2-routes2.log).
Compare [M1](baseline.md) with the migrated [rack](evidence/migration/rack.png),
[enclosure](evidence/migration/enclosure.png), [washer](evidence/migration/washer.png),
[three views](evidence/migration/multi.png), [phone](evidence/migration/mobile.png)
and [planner](evidence/migration/planner.png).
