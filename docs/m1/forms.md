# M1-04 · Dioxus parameter forms

The [practice planner](../../crates/dioxus-parameters/src/bin/forms.rs) uses
the same `ParameterForm` as the studio. It displays the current versioned
document beside the controls. Try entering `96.` for Tempo, finish the
fraction, then choose **Slow warm-up**. **Load example** replaces the
document from outside the form. This example needs no CAD library, worker,
GPU or application catalog.

## Run and check

From the repository root with the Rust, wasm-bindgen, Chromium and Node
environment active (`source out/env` in the test workspace) and the project's
Node dependencies installed:

```sh
cargo test --locked -p dioxus-parameters
CARGO_TARGET_DIR=out/forms-target bash scripts/ui.sh forms
node scripts/forms1.mjs
```

The script serves `dist` on a temporary loopback port and opens `/forms/`.
It writes screenshots and JSON in `out/forms1` (override with `RESULTS`).
For manual use, serve `dist` over HTTP with `application/wasm` support.
The [recorded Chromium run](evidence/forms.json) includes a 315px panel and
a 320px viewport. Both had zero horizontal overflow. The test disabled
WebGPU; it also checked that no worker or canvas appeared. `cargo tree -p
dioxus-parameters --target wasm32-unknown-unknown` showed no `generators`,
`model`, `cad-*`, `cadrum`, `preview` or `wgpu` dependency. Native unit tests
and native and wasm32 Clippy checks passed. Other browsers and assistive
technologies were not tested here.

## Embed the editor

Implement [`Parameters`](model-api.md) for a serializable struct and derive
`JsonSchema`. The component is controlled: feed **every** `onchange` value
back into it. Include `CSS` once; its selectors are scoped to
`.parameter-form`.

```rust
use dioxus::prelude::*;
use dioxus_parameters::{CSS, ParameterForm};
use parameters::Spec;

fn app() -> Element {
    let spec = use_hook(Spec::of::<Practice>);
    let mut design = use_signal(|| spec.defaults.clone());
    rsx! {
        style { "{CSS}" }
        ParameterForm {
            spec, value: design(), onchange: move |next| design.set(next)
        }
    }
}
```

The form calls `spec.validate(&value)` on render. It places diagnostics by
JSON Pointer relative to `parameters`, with unmatched messages at the top.
Errors use `role=alert`; warnings use `role=status`. The host must also check
for errors before using the document. An unfinished number such as `-`,
`1e` or `1.` travels as a JSON string and fails typed validation. Complete
values travel as numbers; the focused input preserves spelling such as
`1.00`. Changing the value, applying a preset or resetting updates the
controls. Key by model ID when switching models to reset local UI state.

## Supported fields and hints

* Trusted inline schemas: objects, booleans, strings, string enums, finite
  numbers, integers, nullable fields and homogeneous arrays, including
  arrays of objects. `title` overrides the field name. Doc comments become
  help text. Recursive `$ref`, arbitrary unions and tuple schemas are
  outside this subset.
* Arrow Up/Down in numeric text uses `x-step` (default 1) and inclusive
  bounds. Typed values can be off-step or out of range; the validator
  decides validity. `x-unit` labels the value. `x-slider: true` adds a
  synchronized native range input when both bounds exist.
* `x-advanced: true` groups fields under **Advanced**. `x-visible-if` matches
  all specified sibling values. Hiding a field preserves its value. A
  diagnostic makes the affected conditional field visible again. Set
  `x-disabled-if` to a sibling map to disable a field and its descendants
  on a match, e.g. `{"layout":"coupon"}`. This retains the value. Issues
  in that subtree keep it editable so users can repair invalid inputs.
* Disabling an option writes `null`. Re-enabling starts from its model
  default if present. Otherwise the editor builds a value using schema
  defaults, first enum choices, empty strings, false, zero or a bound, and
  required list length. New list items use the same schema rules and may
  need edits to pass validation. Add/remove respect `minItems` and
  `maxItems`. Reorder buttons move the whole value, including any invalid
  drafts. Row keys stay local to the editor.
* Tab between controls; use Space for checkboxes, Enter for buttons and
  disclosure, and arrows for sliders. The optional `custom` callback takes
  a `Field` and returns `Option<Element>`. Return `None` for built-in
  rendering. The example's `color_picker` uses `field.id`,
  `field.described_by`, `field.invalid` and `field.set(value)` to replace
  just the `/color` control.

Implementation references: Schemars 1.2.3
[`Option<T>`](https://docs.rs/crate/schemars/1.2.3/source/src/json_schema_impls/core.rs)
and [`allow_null`](https://docs.rs/crate/schemars/1.2.3/source/src/_private/mod.rs)
emit nullable type arrays or a null arm in `anyOf`. Dioxus 0.7.10
[`FormData`](https://docs.rs/crate/dioxus-html/0.7.10/source/src/events/form.rs)
provides `value()` and `checked()`. Its
[DOM attribute handler](https://docs.rs/crate/dioxus-interpreter-js/0.7.10/source/src/ts/set_attribute.ts)
avoids rewriting identical input text, preserving the caret.
