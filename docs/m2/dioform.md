# Placement editor: integration and upstream feedback

The [editor and demo](../../crates/dioxus-parameters/src/placement.rs) use
[Dioform 0.10.0](https://github.com/sagikazarmark/dioform/tree/b756aafe48f513be56f55700df3752035e1f0609)
with its optional `dioxus-field` feature, `dioxus-field` 0.9.0, Dioxus 0.7.10
and the [DaisyUI kit at bc4656c](https://github.com/sagikazarmark/dioxus-daisyui-components/tree/bc4656cef841c87b4483c05aa407de0e34aecf64).
The kit's `InputField` accepts both `form.text(fields.name())` and
`use_number_with(...)` directly as `context`. This supplies the input, label,
live errors and ARIA associations. No widget adapter was necessary.

## Host contract

Mount one `PlacementForm` per page. Key it by occurrence ID and accepted
revision. `value` initializes the form once; a parent redraw keeps the draft.
Changing selection or loading a document must replace the key and clear the
host's dirty flag. Capture the target identity in `onapply` and verify it
before updating the document. The callback assumes synchronous acceptance;
on a host-side rejection, show the error and replace the editor from the
accepted document.

`ondirty` fires on transitions only. A typed change or an outstanding parse
error blocks export. Returning to the original typed values with no parse
errors clears the flag. Equivalent spellings such as `0.00` alone leave the
placement unchanged. Cancel or Escape resets all fields. Apply or Enter runs
`begin_submission()` and passes only a successful snapshot to `onapply`,
then clears the dirty flag. The demo displays the last applied placement
throughout editing.

The name must contain 1–64 Unicode scalar values after trimming. Control
characters anywhere in the input are rejected. Apply trims the name.
Translation is finite in [−1000, 1000] mm on each axis; rotation is finite
in [−360, 360] degrees around Z. The host still needs to enforce these
rules on imported documents and in headless code.

## Two small reproducers for Dioform

Both use the public API and are covered by `dioform_number_spelling_and_submit_preflight`
in the editor's unit tests. Start with:

```rust
use dioform::{Form, FormHandle};
#[derive(Clone, PartialEq, Form)]
struct Point { x: f64 }
let form = FormHandle::new(Point { x: 0.0 });
let x = form.number(Point::fields().x());
```

**Typing a fraction.** A successful parse immediately replaces the rendered
text with the formatter's output:

```rust
x.on_input("1.");
assert_eq!(x.value(), "1");
x.on_input("1.0");
assert_eq!(x.value(), "1");
```

`f64::from_str` accepts both spellings. In a controlled field, typing the
next `5` can turn `1.05` into `15`. The editor uses a text input with
`inputmode="decimal"`, treats a trailing point as incomplete, and keeps the
focused spelling for the formatter until focus exit, Cancel or Apply.
Dioform retains unparsed input across blur. An opt-in **preserve spelling
until focus exit** policy on parsed bindings would remove the local signal.
Clear the spelling on programmatic replacement, reset or reinitialization.
See [ADR 0052](https://github.com/sagikazarmark/dioform/blob/b756aafe48f513be56f55700df3752035e1f0609/docs/adr/0052-bind-parsed-fields-to-the-field-convention-as-rendered-text.md).

**A successful validation check can still leave submission blocked.**
With a fresh `Point`:

```rust
x.on_input("-");
assert!(!form.is_dirty());
assert!(form.validate_for_submit());
assert!(!form.can_submit());
assert!(form.begin_submission().is_blocked());
```

The typed value remains `0.0`. Validation of that value succeeds while
the mounted input has a parse blocker. The editor checks `is_dirty() ||
!parse_errors().is_empty()` after the kit writes the binding, and gates
submission with `begin_submission()`. Suggest documenting this example on
`validate_for_submit()` and linking to `begin_submission()` there. A
reactive `has_pending_edits()` covering both typed edits and parse errors
would help hosts that gate exports or warn before navigation.

## Verification

From a configured workspace, inside `devenv shell` with npm dependencies
installed and `CHROME` pointing to Chromium:

```sh
cargo test --locked --release -p dioxus-parameters --lib placement::tests
cargo check --locked --release --target wasm32-unknown-unknown -p dioxus-parameters --lib
sh scripts/ui.sh forms
node scripts/slices2.mjs
```

The [browser exercise](../../scripts/placement2.mjs) uses accessible names,
checks computed input styles and error associations, forces submission with
invalid drafts, completes a fractional edit, and checks keyboard navigation,
Cancel and Apply. It restores the initial example so callers can repeat it
under a second theme.

All three placement unit tests passed in native release mode. On the
forms-only release, `placement(page)` passed in headless Chromium
157.0.8103.78 (light at 1280 × 800 and dark at 320 × 680) and Playwright
WebKit 27.2 (Linux WPE, light). Both measured 32 px input height and 4 px
corner radius. Chromium's input border color changed with the theme. At
320 px, the placement section measured 248 px for both client and scroll
width, including with a 64-character applied name and four invalid numbers.
These checks cover the demo; assembly selection changes and host-side
rejections need separate integration tests.
