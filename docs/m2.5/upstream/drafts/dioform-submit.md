Could the rustdoc for `FormHandle::validate_for_submit()` explain what its `bool` covers and link to `begin_submission()`? A form can pass this check while the text the user sees still blocks submission.

### Reproduction

With `dioform = { version = "=0.10.0", features = ["dioxus-field"] }` in a new Rust binary, run `cargo run` with this `src/main.rs`:

```rust
use dioform::{Form, FormHandle, SubmitBlocker};

#[derive(Clone, PartialEq, Form)]
struct Point { x: f64 }

fn main() {
    let form = FormHandle::new(Point { x: 0.0 });
    let x = form.number(Point::fields().x());
    x.on_input("-");
    assert_eq!(x.value(), "-");
    assert_eq!(form.snapshot().x, 0.0);
    assert!(!form.is_dirty());
    assert_eq!(form.parse_errors().len(), 1);
    assert!(form.validate_for_submit());
    assert!(!form.can_submit());
    assert_eq!(form.begin_submission().blocker(), Some(SubmitBlocker::ParseErrors));
    assert_eq!(form.submit_attempt_count(), 2);
}
```

All assertions pass on [v0.10.0](https://github.com/sagikazarmark/dioform/releases/tag/v0.10.0) and [main at 3dc22c5](https://github.com/sagikazarmark/dioform/blob/3dc22c59769f0b074246442ffaa55564fb369bd7/crates/dioform/src/lib.rs#L10540-L10578). The adapter returns the core validation result even when it records a parse blocker. The [existing listener test](https://github.com/sagikazarmark/dioform/blob/b756aafe48f513be56f55700df3752035e1f0609/crates/dioform/tests/tracer_bullet.rs#L4778-L4807) covers this. It's easy to miss at the call site and save the old `0.0` by reading `snapshot()` after a `true` result.

### Suggested documentation

* Show the `"-"` case in a doctest. Calling both methods above is for comparison: each records an attempt here. For a synchronous submit, call `begin_submission()` directly and use only a started snapshot. Link to `can_submit()` / `submit_availability()` for current known blockers.
* Mention that `is_dirty()` compares typed values. A navigation guard that also wants to catch unparseable text can read `form.is_dirty() || !form.parse_errors().is_empty()` reactively. Correcting `"-"` to `"0.00"` clears that guard.

It would be enough for the doctest to pass and the method docs to distinguish these reads and actions. No change to dirty tracking, validation or submission semantics requested.
