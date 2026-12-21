## Problem

When the owner declines a `NativeSelect` change by retaining its controlled value, the visible option and native form data can still change. A form can submit a value the owner never accepted.

Reproduced with [bc4656c](https://github.com/sagikazarmark/dioxus-daisyui-components/commit/bc4656cef841c87b4483c05aa407de0e34aecf64), Dioxus Web 0.7.10, daisyUI 5.8.3 and Chromium 157.0.8103.78 on Linux.

## Reproduce

Render this component in a Dioxus Web app with the registry library imported as `daisy`. The no-op models a rejected proposal. Leave the parent idle so another render doesn't mask the result.

```rust
use daisy::components::native_select::{NativeSelect, NativeSelectOption};
use dioxus::prelude::*;

#[component]
fn Fixed() -> Element {
    let selected = use_signal(|| Some("Side"));
    rsx! {
        form {
            NativeSelect {
                id: "fixed", name: "view", aria_label: "Locked view",
                options: vec![
                    NativeSelectOption::new("Front", "Front").form_value("front"),
                    NativeSelectOption::new("Side", "Side").form_value("side"),
                ],
                value: ReadSignal::from(selected),
                on_change: move |_| {},
            }
            output { {selected().unwrap()} }
        }
    }
}
```

Focus the select. With `appearance: base-select`, press ArrowDown to open, ArrowUp to highlight Front, then Enter. After the picker closes, run:

```js
const s = document.querySelector("#fixed");
[s.nextElementSibling.textContent, s.value, new FormData(s.form).get("view")]
```

Observed: `["Side", "front", "front"]`. The select still has focus.

## Expected / acceptance test

The [controlled value](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/bc4656cef841c87b4483c05aa407de0e34aecf64/src/components/native_select/component.rs#L199-L210) should remain authoritative. After the declined pick, expect `["Side", "side", "side"]` without a parent update, remount or extra change/commit callbacks. Also verify that accepting Front updates all three. [ADR 0039](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/bc4656cef841c87b4483c05aa407de0e34aecf64/docs/adr/0039-native-checkedness-follows-the-rendered-binding.md) describes a similar case for checkable controls.

Workaround tested here: make `selected` mutable and explicitly write `selected.set(Some("Side"))` in the rejection branch, even though the signal already holds that value.
