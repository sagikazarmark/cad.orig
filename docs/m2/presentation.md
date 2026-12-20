# Part Studio presentation

The [Studio shell](../../crates/studio/src/main.rs) and
[viewport and export controls](../../crates/studio/src/views.rs) use the
[`dioxus-daisyui-components` library at bc4656c](https://github.com/sagikazarmark/dioxus-daisyui-components/tree/bc4656cef841c87b4483c05aa407de0e34aecf64)
as `daisy`, with default features. The root package targets Rust 1.92+
and Dioxus 0.7. Its `web` feature also enables the upstream preview site;
Studio enables Web on its own Dioxus 0.7.10 dependency. The kit includes
`schemaform_daisyui`, `schemaform_daisyui_collection` and controls that
accept `dioxus-field` 0.9 bindings. See the [placement example](dioform.md).

## Build and update

From `devenv shell`, run `npm ci` and `sh scripts/ui.sh studio forms`.
The [CSS build](../../scripts/css.py) resolves the locked Cargo source,
copies the kit's component sources to `target/css-components`, and invokes
Tailwind 4.3.5 with daisyUI 5.8.3, the kit's minimum supported version.
[web/app.css](../../web/app.css) explicitly scans that directory, both UI
crates and the viewport. Keep utility names whole in RSX. Each route loads
`./app.css` locally, including when hosted below a path prefix.

To update the kit, change the git `rev` in the workspace manifest, refresh
its Cargo.lock entry and review the dependency graph for Dioxus, field and
Schemaform compatibility. Check the upstream CSS minimum and update the
npm pins and lock together if needed. Rebuild both routes and repeat the
keyboard, computed-style and resize checks. The upstream
[controlled select example](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/bc4656cef841c87b4483c05aa407de0e34aecf64/src/components/native_select/docs/examples/controlled.rs)
and [browser specs](https://github.com/sagikazarmark/dioxus-daisyui-components/tree/bc4656cef841c87b4483c05aa407de0e34aecf64/tests/browser)
show the intended value, focus and ARIA behavior.

## Controls and layout

- `NativeSelect` keeps the browser picker for generator, standard view,
  export geometry and format. `.form_value(...)` preserves model IDs,
  orientation names, part IDs and extension strings. **Full assembly** uses
  `*` in the DOM because the empty string belongs to the placeholder and
  part IDs exclude `*`. The worker still receives `None`.
- `Join` groups `Button`, `NativeSelect` and controlled `Toggle` controls
  while preserving individual tab stops. The native picker keeps its own
  arrow-key behavior. `Checkbox` renders a visible button with
  `role="checkbox"` and a hidden native form participant. For example, use
  `page.getByRole('checkbox', {name: 'Show Lid'})` to operate visibility.
  The adjacent part button exposes selection via `aria-pressed`.
- A `Label` gives `FileInput` the compact **Open JSON** caption. Focus
  stays on the native picker; the label displays the focus outline. The
  host clears the file value so a corrected file can be chosen again.
  Import errors use `Alert` with `role="alert"`. `Loading` and `Status`
  supplement the textual worker status. A failed import keeps the draft.
- `?theme=dark` starts the editor in dark mode. **Switch theme** changes
  `data-theme` on `main`; the canvas stage keeps a dark background for
  contrast with the renderer and its axes. No color inversion or injected
  form stylesheet is needed.
- [Studio CSS](../../web/studio.css) owns the editor grid, independently
  scrolling panels, phone focus clearance and canvas tracks. At 1050 px
  and below the output sits below the viewport. At 740 px and below the
  preview comes first, followed by sticky status, parameters and output.
  Browsers without `reading-flow` retain DOM tab order. Three views share
  3:2 row heights; zero-minimum tracks let the resize observer shrink the
  canvas independently of its backing store. **Reset** replaces the keyed
  viewport fragment so all cameras and surfaces can initialize again.

The scheduler rejects superseded tickets and clears a previous rejection
on edit. Only `FailureKind::Modeling` forwards the top-level `diagnostics`
array from `CadEngine::diagnostics()` to `ParameterForm.external`. The
retained manifest can belong to a previous design. The adapter checks the
draft against the supplied design before attaching the findings. Normal
non-debug renders skip trace serialization unless a rejection needs it.

## Upstream feedback: repeatable commands in NativeSelect

One integration gap is a picker where choosing an option runs a command.
This minimal example uses the kit's ordinary persistent selection:

```rust
use daisy::components::native_select::{NativeSelect, NativeSelectOption};
use dioxus::prelude::*;

fn example() -> Element {
    let mut count = use_signal(|| 0u32);
    rsx! {
        NativeSelect {
            aria_label: "Standard view", placeholder: "View",
            options: vec![NativeSelectOption::new(1u8, "Front")],
            on_change: move |_| count += 1,
        }
        output { "{count}" }
    }
}
```

Choose **Front**, then choose **Front** again. The native selection already
has that value, so the browser has no change to report. In CAD the user may
have orbited away between picks. Studio controls the selection with
`ReadSignal::from(standard)` and clears it in an effect after applying the
camera pose. A documented command example, or an opt-in reset-to-placeholder
mode preserving focus after commit, would make that pattern easier to use.
An upstream regression check could verify two callbacks and unchanged DOM
focus after two identical choices.
