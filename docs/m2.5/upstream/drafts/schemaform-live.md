Could `schemaform-dioxus` expose one reactive read of canonical data, blocked edits and validation status? A live preview should pause while a number is incomplete or outside its bounds, even if the form waits until blur to show errors.

Tested with both crates at [0.9.0](https://github.com/sagikazarmark/schemaform/commit/b06754b5339202b2aa37660b9ee2f084af1151d3) and [main](https://github.com/sagikazarmark/schemaform/commit/dfb76c2e90700e749d54d443bfae66ea5fbf17d3), Dioxus 0.7.10, native `VirtualDom`.

### Reproduction

Compile this schema with `FormDefinition::compile` and call `use_form` with `{"samples":[5,8]}` and default finding visibility.

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "type": "object", "additionalProperties": false,
  "properties": {"samples": {"type": "array", "items": {"type": "number", "minimum": 0}}}
}
```

In a `use_memo`, call `form.reader().read()` to subscribe, then `form.reader().form_data()`. For each `FindingProjection::Parse { target, .. }`, read `form.node(target)`'s `NodeProjection` for `binding` and `edit_buffer`. Take `first` from the array node's `collection_items[0]` and retain the node reader for `first.identity`. Read the memo after each action, without blurring until the last step:

| Action | Canonical `samples` | Blocked edit | Visible validation findings |
|---|---|---|---|
| First row `actions().input_text("5.")` | `[5,8]` | `/samples/0` → `5.` | 0 |
| Array `collection_actions().move_down(first.item)` | `[8,5]` | `/samples/1` → `5.` (same target) | 0 |
| Same row `input_text("5.25")` | `[8,5.25]` | none | 0 |
| Same row `input_text("-1")` | `[8,-1]` | none | 0 |
| `blur()` | `[8,-1]` | none | 1 |

`5.` advances only the state revision. A separate memo reading only `form_data()` stays at the initial value, as [documented](https://github.com/sagikazarmark/schemaform/blob/dfb76c2e90700e749d54d443bfae66ea5fbf17d3/crates/schemaform-dioxus/src/handle.rs#L515-L559). The last edit violates `minimum` before blur, but both form and node findings respect visibility. Setting validation visibility to `Immediate` exposes it at the cost of changing presentation. [Advisory submission](https://github.com/sagikazarmark/schemaform/issues/30) marks submission attempted and finalizes buffers.

### Proposal and acceptance test

Add an opt-in `FormReader` method returning both revisions, canonical JSON, blocked edits (target, current pointer, text and parse kind), the core validation outcome and whether any blocking findings apply independently of visibility. Keep buffers separate from JSON.

Run the sequence above from one memo. It should track the move and repair, report invalid data before blur, and clear blockers on reset. Reading should leave `submission_attempted`, edit buffers and finding visibility unchanged.
