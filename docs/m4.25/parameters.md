# Keep typed parameters internal

**Decision:** retain the current boundary. No new dependency or public
integration crate. A plain Rust struct with Default, Serde and JsonSchema
derives plus a small application trait already provides most of it.

|Source / functions|Owner and policy|
|---|---|
|`parameters/src/lib.rs`: `Parameters::{validate,presets}`, `Diagnostic::{error,warning}`, `Design::new`|The model owns ID, display text, version, defaults, named examples and semantic constraints. The application owns the deny-unknown-fields envelope (`format_version=1`, model, model_version, parameters), warning policy, codes and serialization invariant. This is separate from the assembly format.|
|`Spec::{of,eq,validate}`|The application catalog discovers types through erased metadata and a typed function pointer. Schemars supplies draft 2020-12 inline schema. Root defaults, preset envelopes, equality ignoring callback identity, compatibility checks and validation order are local. Validate envelope first, then ranges, then decode and semantic checks only on success.|
|`decode`, `child`, `limits`|Serde handles structure. serde_path_to_error supplies sequence/map segments; the adapter escapes `~` and `/` into JSON Pointer and guesses missing fields from English error strings. Other segments are skipped. The root pointer is empty; parameter paths are relative to the payload, envelope errors to the document.|
|`rigid.rs`: `from_xyz`, `translation`, `degrees`, `compose`, `inverse`, `point`, `vector`|Transform order, numerical limits and drift belong to assembly math. They confer no value on a form library.|
|`dioxus-parameters/src/live.rs`: `Hints::{matches,render}`, `Annotated`, `step_text`, `Live::{fixed_object,shell,localize}`, `schema`, `definition`, `configuration`|Schemaform compiles the schema and field tree; DaisyUI provides controls. Title casing, property order, step/unit annotations, advanced fields, fixed-object layout and local messages are application presentation.|
|`draft`, `normalize_numbers`, `ParameterForm`, `BoundParameters`, `lib.rs::use_select_binding`|Adapter reconstructs invalid text, normalizes decimal spellings to binary64, keeps integer tokens, maintains stable keyed bindings, presets and current-revision external findings. Schemaform owns edit buffers, finding visibility and form state.|
|`placement.rs`: `editor`, `parse_number`, `Quantity`, `PlacementForm`, `AttachmentChoice::{reconcile,available}`, `clean_options`, `anchors_for`, `reset_parent_anchor`, `anchor_options`, `AttachmentForm`, `PlacementDemo`|Dioform supplies typed bindings and error state; DaisyUI renders them. Local numeric limits, parse-aware submit, coordinate labels, keyboard order, eligible frames, dependent choices and reset rules belong to the editor. `bin/forms.rs` owns sample models/defaults, presets, validation and routing.|

`limits` checks properties/required, recursive items, min/max items, Unicode
scalar length, inclusive numeric min/max via f64, and a two-arm nullable
`anyOf`. Null skips the range pass. No general reference resolution,
exclusive bounds, patterns, multipleOf, unions or exact large-integer
comparison. Schemaform can independently enforce more schema rules than
the CLI. Both call the same Spec validation for accepted designs, yet UI
draft spelling, duplicate required/range findings, trusted schema compilation,
Serde defaults for omitted fields and separate placement limits make visual
errors a poor substitute for a CLI acceptance test. Keep shared fixtures
for blocked decimals, absent versus null, nested paths and warnings.

**Second-use test.** A practice timer with tempo, optional count-in,
repeat counts and a maximum total duration needs a Default struct,
validation method and Schemaform theme. It does not need CAD placement,
worker precision rules, a type-erased catalog or versioned exchange.
An integration adapter could remove an estimated 30–60 lines of path
translation and external-finding batching. The existing Practice example
is a demonstration, not an independent downstream owner. Reconsider only
with a second production consumer agreeing on version semantics, JSON
paths, blocked edits, numeric precision, severity and release cadence.
Prefer a focused upstream binding lifetime or structured diagnostic fix
when a portable reproducer warrants one. See [existing reports](upstream/issues.md).
