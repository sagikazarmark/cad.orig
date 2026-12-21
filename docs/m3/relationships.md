# Named anchors and directed attachments

Open [attached.json](../../examples/attached.json). The two spacers share
one washer definition. Their bottom centres coincide with the two holes in
the top of `base`. Change the plate's `spacing` from 48 to 52 mm and its
`thickness` from 4 to 5 mm. The spacer origins move from `(±24, 0, 4)` to
`(±26, 0, 5)` in plate coordinates. Moving or rotating the plate carries
both spacers. The amber clearance ring is free and reference-only.

## Document and anchors

The [v1 definition, ID and component rules](../m2/document.md#file-contract)
still apply: 1–16 definitions, 1–32 occurrences, unique stable IDs within
each list, at least one occurrence per definition and at least one printable
definition. An occurrence stores an XYZ [placement](transforms.md) and
zero or one `attachment`. Omit `attachment` or use `null` for a free pose.
For example, the left spacer in v2 is:

```json
{
  "id": "spacer-left",
  "definition": "spacer",
  "name": "Left spacer",
  "translation": [0, 0, 0],
  "rotation": [0, 0, 0],
  "attachment": {
    "parent": "base",
    "parent_anchor": "left_hole",
    "child_anchor": "bottom_center"
  }
}
```

`parent` names an **occurrence**. Each anchor key is local to the
component recipe; store the bare key exactly as shown. These four frames share
the part's +X, +Y and +Z directions, including at the washer bottom. Origins
come from validated dimensions, independent of mesh quality and face IDs.

| Recipe | Key | Origin in part coordinates (mm) |
|---|---|---|
| `plate` | `left_hole` | `(-spacing / 2, 0, thickness)` |
| `plate` | `right_hole` | `(spacing / 2, 0, thickness)` |
| `washer` | `bottom_center` | `(0, 0, 0)` |
| `washer` | `top_center` | `(0, 0, thickness)` |

`Document::anchors(i)` accepts an occurrence index and returns the local
frames in table order for that recipe. It returns an empty list for an
invalid index or unavailable component. The Rust component registry binds
each typed recipe to its validator, anchor provider and optional kernel
builder. Attachments do not store world coordinates, topology names or
references to a particular tessellation.

## Resolution

Let `P` be the parent's world pose. `A` and `B` map the chosen parent and
child anchor frames into their respective parts. The child's translation
and rotation define an offset `O` in the parent anchor frame. Zeros give
the identity offset and coincident orientations. To turn a part over, use
an explicit rotation such as `[180, 0, 0]`. There is no automatic normal flip.

```text
child_world × B = P × A × O
child_world     = P × A × O × inverse(B)
```

[chain.json](../../examples/chain.json) has four levels. Its base maps
`(x,y,z)` to `(10+z,20+x,30+y)`. The left hole carries `lower` at
`(14,-4,30)`. The second spacer `upper` starts at `(16,-4,30)` with
an additional 90° turn about the anchor Z axis. Its top is `(18,-4,30)`.
The 4 mm offset puts the cap's **right hole** at `(22,-4,30)`. Subtracting
the rotated local right-hole position `(4,0,24)` gives the cap origin
`(18,-4,6)`. This checks the child-anchor inverse and rotation order.

[`Document::resolve`](../../crates/generators/src/assembly/v2.rs) validates
the document, derives the local frames and walks the parent links in
occurrence order. It resolves parents first, even for forward references.
Each successful world pose is reused within that call. Reordering the
arrays keeps the same results by ID. The walk is bounded by the occurrence
limit and returns the full pose list or diagnostics. No previous poses are
retained by the resolver. A failed edit must leave the accepted scene
visible and gate export until the edit is corrected or discarded.

Paths are JSON Pointers relative to `parameters`, except for top-level
envelope errors. For example, `/instances/1/attachment/parent` reports
`assembly.parent` for an unknown occurrence, `assembly.self` for a self-link
or `assembly.cycle` for a loop. A dependency trace identifies the links
leading to the error. `assembly.anchor` identifies the offending
`parent_anchor` or `child_anchor`. `assembly.extent` means the resolved
origin exceeds the [placement limits](transforms.md). Fix the offset or
move the parent. Invalid components and input ranges fail before traversal.

For a negative test, copy `chain.json` and set `base.attachment` to
`{"parent":"cap","parent_anchor":"right_hole","child_anchor":"left_hole"}`.
`cad validate` rejects the link that closes the walk at
`/instances/1/attachment/parent`, with the trace
`base → cap → upper → lower → base`. The closing link can differ from
the field just edited. Detach any link on the loop to break it.

## Editing semantics

* **Attach:** choose the two anchors and a parent, zero the offset to align
  the frames, preview the resolved document, then confirm or cancel.
  Editing an attached placement changes its offset. Definition edits
  affect all occurrences and the children using their frames.
* **Detach:** save the current world translation and equivalent XYZ angles
  on the child and remove its link in one edit. Its own children stay linked.
* **Remove:** detach direct children before removing their parent. Removing
  the last occurrence also removes its definition. Undo restores an accepted
  snapshot including IDs and links.
* **Duplicate:** create a free occurrence sharing the definition. Start
  from the world placement and shift X by 20 mm (−20 near the upper limit).
  Children stay with their original parent.
* **Make independent:** clone the definition with a new ID and redirect only
  the selected occurrence. Its occurrence ID and links stay intact.
* **Reference only:** exclude every occurrence of the definition from geometry
  exports. References can carry anchors; printable children retain their
  own export status. **Hide** only changes the view.

This is a directed placement model with one incoming attachment per child.
It does not solve simultaneous constraints or certify physical fit.

## Replay

From `devenv shell`, use fresh output directories:

```sh
cargo test --locked --release -p parameters -p generators
scripts/verified.sh cargo test --locked --release -p generators --features kernel
scripts/verified.sh cargo test --locked --release -p cad-kit
scripts/verified.sh cargo build --locked --release -p cad-cli --bin cad
target/release/cad validate examples/mount.json --json
target/release/cad generate examples/attached.json --out out/attached
target/release/cad generate examples/chain.json --out out/chain
target/release/cad inspect out/chain/assembly.step --json
```

Native release replay with the verified OCCT archive gave these results.
STEP extents below are rounded to the nearest 0.001 mm. The 3MF object IDs
are read from the build items in `3D/3dmodel.model`.

| Input | STEP solids | STEP XYZ extents (mm) | 3MF object IDs in build order |
|---|---:|---|---|
| `mount.json` (v1) | 3 | 72 × 30 × 6 | 1, 2, 2 |
| `attached.json` (v2) | 3 | 72 × 30 × 6 | 1, 2, 2 |
| `chain.json` (v2) | 4 | 12 × 75 × 75 | 1, 2, 2, 1 |

Each exported `config.json` matched the source when parsed as JSON. All
three builds kept identity print rotations for these flat parts, including
the chain with its vertical plates.
