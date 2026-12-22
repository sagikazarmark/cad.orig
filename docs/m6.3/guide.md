# Project snapshots · owner walkthrough

Use the [adapter](../m6.25/guide.md) in a private local project under
`?parts`. In the inspector choose **New assembly from snapshot**.
The assembly contains a value copy under definition `body`, occurrence
`first`. Duplicate creates another occurrence. Move copies apart before
planning. **Make independent** creates a second definition. **Extract
editable copy** creates another project document. Edit its dimensions
in the normal part workspace, then return to the assembly via Projects.
Select the intended occurrence. Check the copy count and source index
before **Replace**. Existing occurrences follow the selected definition.
Use Undo to return, or Download snapshot for private exchange. A later
edit in the source document does not propagate.

Attach, choose a child datum and a parent tool frame, preview and confirm.
Tool frames refer to the entry of the cutter, including overrun. They can
lie outside the stock. For missing references, keep the old snapshot,
detach in place, replace, then preview and confirm a new attachment.
If an imported file already has a broken link, restore its prior valid
backup. Review Prepare again after any design revision.

```
cad snapshot new thick.json --out a
cad snapshot frames a/design.json
cad snapshot extract a/design.json body --out b
cad snapshot replace a/design.json body wide.json --out c
cad snapshot --help
```

`insert`, `fork`, `attach` (zero local offset) and `detach` also write
fresh directories. Reuse `cad solid` on the extracted design. Keep all
editable artifacts private. No source path, plan or external lookup is
part of the component. Existing assembled STEP and manufacturing routes
remain distinct.

## Contract

Only v2's explicit allowlist admits `solid-part`. The ordinary component
validator checks versions, expression graph, typed ports, units and work.
One validated root builds one local definition. Checked resolution uses
`world(parent) · parent frame · offset · inverse(child frame)`. Versioned
keys store the producer ID, output role, index path and a digest over
the tool's input chain (IDs, op kinds, rotation axes). The part XY datum
is fixed. Renaming, changing dimensions or growing a pattern preserves
existing keys. Suppressing a cut removes its tool keys. An unrelated
replacement with identical IDs and structural roles is indistinguishable;
replacement is an explicit user choice. No assertion about surviving
faces, topology identity, output material or physical engagement follows.

The worker's bounded part cache stages the evaluated signature under a
recipe/version prefix. Independent copies can reuse solids. Local mesh
quality remains in its own key. Placement, reference state, occurrence IDs,
colours and names are applied outside the solid key. Assembly history
checks candidate project commits before moving the undo/redo stacks.
