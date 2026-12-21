Could `use_number` offer an opt-in way to keep successfully parsed user text until Focus Exit? In a controlled `f64` field, typing `1.05` one key at a time can produce `105` with no parse error.

### Reproduction

Tested with [Dioform v0.10.0](https://github.com/sagikazarmark/dioform/releases/tag/v0.10.0) and [main at 3dc22c5](https://github.com/sagikazarmark/dioform/blob/3dc22c59769f0b074246442ffaa55564fb369bd7/crates/dioform/src/lib.rs#L3031-L3043), Dioxus Web 0.7.10 and Chromium 157 on Linux. In a Dioxus Web app add `dioform = { version = "=0.10.0", features = ["dioxus-field"] }` and use:

```rust
use dioform::{Form, use_form, use_number};
use dioxus::prelude::*;

#[derive(Clone, PartialEq, Form)]
struct Point { x: f64 }

fn main() { dioxus::launch(app); }

fn app() -> Element {
    let form = use_form(Point { x: 0.0 });
    let x = use_number(&form, Point::fields().x());
    let typed = form.snapshot().x;
    rsx! {
        input { r#type: "text", inputmode: "decimal",
            value: x.value(), oninput: x.oninput(), onblur: x.onblur() }
        output { "{typed}" }
    }
}
```

Select the initial `0`. Press `1`, `.`, `0`, `5`, letting the input rerender after each key. The `.` event has text `1.` and caret offset 2. After rendering, the text is `1`, caret 1, typed value `1`. The next keys produce `10`, then `105`. Replacing the whole input with `1.0` also gives `1` (caret 3 → 1), so appending `5` gives `15`. Pasting `1.05` at once works.

### Proposed behavior

The current default follows [ADR 0052](https://github.com/sagikazarmark/dioform/blob/b756aafe48f513be56f55700df3752035e1f0609/docs/adr/0052-bind-parsed-fields-to-the-field-convention-as-rendered-text.md): both `1.` and `1.0` parse, so the formatter sees only `1.0` as an `f64`. A workaround is `use_number_with` plus a separate signal holding the focused text. The application must clear it on focus exit and external changes. Rejecting just the trailing point still loses `1.0`.

With the option enabled:

* Keep `1.` and `1.0` in the focused input with the caret after the last character, updating the typed value to `1` immediately. The next `5` after `1.0` should yield `1.05`. Check negative values too.
* Format successful text on Focus Exit (Commit can happen while focused). Discard saved spelling on programmatic replacement, reset, reinitialization or unmount.
* Keep existing behavior for failures: `-` survives blur and blocks submission until corrected or cleared. Leave the default formatting policy unchanged.
