# M4 upstream disposition

No independently confirmed new upstream defect. Zero submissions, drafts
or upstream changes. No private inputs, logs or designs were posted.
The [M3.5 investigation, reproducers and removal tests](../../m3.5/upstream/issues.md)
remain applicable at the same pins:

- [dioxus-field #28](https://github.com/sagikazarmark/dioxus-field/issues/28):
  keep explicit mounted select bindings until the fallback probe plateaus
  on a candidate release and the form/soak tests pass.
- [dioxus-daisyui-components #72](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/72):
  retain controlled visibility checkboxes until independent checkbox and
  keyboard/soak controls pass.
- [Dioform #152](https://github.com/sagikazarmark/dioform/issues/152):
  retain keyed placement conversions until conversion, focus, cancellation
  and draft recovery tests pass on a fixed version.
- Schemaform 0.10.0: the existing catalog submission test includes the
  new schema, defaults and presets. No additional finding. Keep the existing
  fractional adapter and controlled number paths. Dioxus automatic timing
  recording stays disabled per M3.5.

The [cancellation experiment](../../../scripts/cancel4.mjs) compares
Playwright fill/escape on a single plain input with Studio fill/escape
and synthetic value changes. The node increase also occurs without Rust
and reaches a plateau. This does not isolate a component-library failure
or establish an upstream browser defect. No new issue or duplicate report
is warranted. Status references above are historical; no claim about
current upstream fixes.
