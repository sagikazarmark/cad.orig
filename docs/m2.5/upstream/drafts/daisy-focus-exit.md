## Problem

`NativeSelect` reports a Focus Exit while the user is still choosing an option. A consumer validating on exit can show an error as soon as the picker opens, even if the user later cancels.

Reproduced with [bc4656c](https://github.com/sagikazarmark/dioxus-daisyui-components/commit/bc4656cef841c87b4483c05aa407de0e34aecf64), Dioxus Web 0.7.10, daisyUI 5.8.3, Tailwind 4.3.5 and Chromium 157.0.8103.78 on Linux. The computed `appearance` is `base-select`.

## Reproduce

Render the existing [Native form control example](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/bc4656cef841c87b4483c05aa407de0e34aecf64/src/components/native_select/docs/examples/form.rs) with the normal daisyUI styles. Start fresh for each row, focus `#form-native-select` and read the hidden `[data-testid="form-native-select-focus-exits"]` element's `textContent` after each key.

| Keys | Exit counts after each key | Final commits |
| --- | --- | --- |
| ArrowDown, Enter, Tab | 1, 2, 3 | 1 |
| ArrowDown, ArrowDown, Escape, Tab | 1, 2, 3, 4 | 0 |

In the second case, focus travels from the select to Pending, then to Active, back to the select and finally to the next control. For the first three `focusout` events, `select.contains(event.relatedTarget)` was true. The [handlers](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/bc4656cef841c87b4483c05aa407de0e34aecf64/src/components/native_select/component.rs#L295-L334) report a departure and rearm on focus-in, including transitions inside the picker.

## Expected / acceptance test

The [documented focus scope](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/bc4656cef841c87b4483c05aa407de0e34aecf64/src/components/native_select/README.md#conformance) includes the popup. With a keyboard-driven `base-select` picker, expect zero exits until Tab and exactly one after Tab in both cases, with the same commit counts as above. Cover both the binding and `on_focus_exit`. The [existing focus test](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/bc4656cef841c87b4483c05aa407de0e34aecf64/tests/browser/native_select.spec.ts#L134-L152) uses `selectOption()` and misses these internal focus moves.

Workaround tested in Chromium: `select.select, select.select::picker(select) { appearance: auto; }` avoids the internal option focus transitions, at the cost of changing the picker presentation and keyboard behavior.
