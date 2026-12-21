Could the editable profile support an optional fixed-object property whose type is `["object","null"]`? For a settings editor, omission can mean “inherit”, `null` “disable”, `{}` “enable with defaults”, and a populated object “enable with overrides”. Each needs a distinct JSON round trip.

This would extend the [documented capability boundary](https://github.com/sagikazarmark/schemaform/blob/dfb76c2e90700e749d54d443bfae66ea5fbf17d3/README.md#capability-boundary). Tested `schemaform` [0.9.0](https://github.com/sagikazarmark/schemaform/commit/b06754b5339202b2aa37660b9ee2f084af1151d3) and [main](https://github.com/sagikazarmark/schemaform/commit/dfb76c2e90700e749d54d443bfae66ea5fbf17d3).

### Reproduction

In a new Rust binary with `schemaform = "=0.9.0"` and `serde_json = "1"`, run:

```rust
use schemaform::{FormDefinition, SubmissionOutcome};
use serde_json::json;

fn main() {
    let schema = json!({
        "$schema":"https://json-schema.org/draft/2020-12/schema",
        "type":"object", "additionalProperties":false,
        "properties":{"options":{"type":["object","null"],"additionalProperties":false,
            "properties":{"n":{"type":"number"}}}}
    });
    if let Err(e) = FormDefinition::compile(schema.clone()) {
        println!("{e}");
    }
    let analysis = FormDefinition::compiler(schema).analyze().unwrap();
    for seed in [json!({}), json!({"options":null}), json!({"options":{}}),
                 json!({"options":{"n":3}})] {
        let mut form = analysis.definition().create_form(seed.clone()).unwrap();
        assert_eq!(form.form_data(), &seed);
        assert!(matches!(form.prepare_submission().into_parts().1,
                         SubmissionOutcome::Blocked(_)));
    }
}
```

Strict compilation reports `validation.type.ambiguous` at `/options`. Lenient analysis preserves all four inputs and schema validation succeeds for each, but the capability finding blocks gated submission for all four. This is consistent with the [existing boundary test](https://github.com/sagikazarmark/schemaform/blob/dfb76c2e90700e749d54d443bfae66ea5fbf17d3/crates/schemaform/tests/generated_scalar_presence_facade.rs#L288-L323).

Using `"type":"object"` in a UI copy allows materialization and removal. An explicit `null` then fails validation. Mapping it to absence loses the distinction unless the host tracks a separate state and provides its own selector.

### Proposed acceptance test

Keep the non-null object root. For this property, strict compilation should succeed, and each seed should survive edit, reset, gated submission and JSON reload unchanged. Offer distinct actions to remove, set null and materialize an object. Leave absent and null values untouched until an explicit action. Verify a non-nullable object still rejects null and a nested `n` of the wrong type still blocks submission.
