# Editing and replay

See the [five-minute walkthrough](tutorial.md), [Rust commands](../../crates/generators/src/solid_part/commands.rs)
and [plate transcript](../../examples/solid/plate.edits.json). One command:

```json
{"expected_revision":0,"action":{"batch":{"edits":[
  {"formula":{"id":"width","text":"120mm"}},
  {"rename":{"id":"width","label":"Overall width"}}
]}}}
```

`cad solid apply SOURCE COMMAND --out NEW` accepts one command.
`cad solid replay ARRAY --source SOURCE --out NEW [--evaluate]` accepts
1–128 commands in one JSON array; omitting `--source` starts with catalog
defaults. `cad solid expression SOURCE TEXT` checks and prints the AST,
value, unit and display. `cad solid explain SOURCE` reports static
dependencies, values, active order, construction frames, signature and
budgets with zero executed calls. Responses are JSON. Add global `--json`
for structured errors on stderr. Exit 0 for success, 1 on rejection or
final evaluated failure, 2 for CLI grammar errors. Use a fresh destination.

## Shared Rust boundary

Use `Document::open`, `Session::new`, `Session::apply(Command)`, then
`Design::new(session.document())`. All standalone sessions start at zero,
including reopen. Use `Command::parse(bytes, single)` for external JSON
(at most 1 MiB); `single=false` requires an array. A command compares
`expected_revision` before staging
and advances once on success. A batch has 1–128 ordered edits, with
intermediate dangling links allowed. Allocation and command targets are
checked during staging. Final semantic validation is atomic. Rejection
leaves IDs, root, revision and both stacks unchanged.

|Edit|Fields|
|---|---|
|`add`, `insert`|`parameter` or `feature` with the complete typed source object. Append to display order.|
|`set`, `formula`|`id` and `expr` tree or `text` to resolve using current symbols.|
|`symbol`, `rename`|`id` plus `symbol` for a parameter or `label` for either kind.|
|`properties`|`id,op` complete same-kind replacement with identical shape links. Numeric bindings and axis may change.|
|`rewire`|`id,port,source`. Port is `input`, `left`, `right`, `target` or `{"cutter":{"index":0}}`. Source is a typed shape link.|
|`suppress`|`id,suppressed` boolean. Restore with false.|
|`delete`|`id`. Repair all consumers and root in the batch. No cascading delete.|
|`reorder`|`id,index`, final zero-based feature position.|
|`root`|`source` solid link.|

Actions `"undo"` and `"redo"` restore accepted snapshots on new revisions.
Keep at most 64 steps, clear redo on a branch, reserve up to 4096 allocated
IDs for that session, including deleted IDs. Do not recycle IDs across
saved versions. Standalone files have no tombstones. Only a supplied
transcript reconstructs history after exit. No file locks or concurrency
guarantee. A rejected transcript produces no output file; replay a valid
prefix to retain it. `--evaluate` runs exact builds after each accepted
change and records each failure. A failed final build still writes
`design.json`; edit it with `apply` or append a repair or undo. Save
without evaluation first when working with uncertain native inputs.

`Change` separates downstream effects on the old and new graph from
geometry signature change. `Evaluation` holds at most the last exact
result; `force=true` requests fresh replay. It exposes volume and work
for synchronous inspection. Use the registered Job path for export.
Persist accepted intent separately from build state. Studio project
document revisions start at 1 and count changed committed Designs.
Storage CAS compares the saved body and storage revision. Worker tickets
are transient runtime revisions and epochs; never use CLI revisions for
either role.
