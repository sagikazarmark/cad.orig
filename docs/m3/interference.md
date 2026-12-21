# Checking placed solids for interference

Run `cad interference DESIGN.json --json` explicitly. Omit `--json` for a
pair-by-pair text listing. From the repository root:

```sh
devenv shell -- scripts/verified.sh cargo run --locked --release -p cad-cli --bin cad -- interference examples/attached.json --json
devenv shell -- scripts/verified.sh cargo test --locked --release -p cad-kit -p cad-cli interference
```

In [attached.json](../../examples/attached.json) the plate touches each
spacer and the reference ring. Three of the six pairs need a kernel check.
The other three pairs have disjoint boxes. Try [chain.json](../../examples/chain.json)
to check the stack after the parent rotates. To reproduce an overlap, change
`spacer-right`'s `parent_anchor` to `left_hole` in a copy of `attached.json`.
The two copies of `spacer` now occupy the same volume.

## Reading the result

`instances` lists occurrences in job order with their part IDs, reference
flags and, when available, stable assembly occurrence IDs. Each entry in
`pairs` names two zero-based indices into that list, for example
`{"instances":[0,1],"status":"contact"}`. This includes reference geometry
even though manufacturing exports exclude it. `candidates` counts pairs
that survived the axis-aligned bounding box (AABB) filter.

| `status` | Evidence |
|---|---|
| `separation` | The world boxes are strictly disjoint on at least one axis. |
| `overlap` | OCCT returned common solids with positive finite volumes. `volume_mm3` sums all the pieces for this pair. |
| `contact` | No common solid, plus evidence of a shared boundary from the kernel union. |
| `unknown` | A kernel operation failed, its measurements were inconsistent, or there was insufficient evidence. Read `reason`. |

Exit success means a report was produced, including when a pair overlaps
or remains unresolved. Invalid input or a failed job returns a nonzero exit
code and diagnostics on stderr. No geometry files are written.

## Method and limits

[`Job::interference`](../../crates/cad-kit/src/interference.rs) applies each
resolved [world pose](transforms.md) to its retained solid. The CLI builds
a normal preview job; the check ignores mesh triangles and print poses.
Each candidate gets independent copies for the exact B-rep operations, even
when the two instances share a definition. All unordered pairs are visited
once (at most 496 for a 32-occurrence assembly). This can be expensive for
complex bodies and runs outside editing, generation and export.

Cadrum 0.9.3 returns only solids from a Boolean intersection. An empty
result can mean a gap or a face, edge or point contact. For face contact,
the union must fuse into one solid, conserve volume within a relative
`1e-9` and reduce total surface area by more than that fraction. For two
remaining solids, the check looks for matching edge endpoints within
`1e-9` mm on the resulting boundaries. Kernel modeling tolerances still
apply: tiny gaps or penetrations may be merged, and tangencies without a
matching vertex can be missed.

Overlapping or touching boxes alone never establish contact. For example,
a narrow pin poised over a washer bore can give `unknown` even with a real
gap. The binding offers no general solid-to-solid minimum-distance query.
This investigation reports no clearance, fit guarantee or manufacturing
tolerance. Review unresolved pairs and the intended purpose of each
reference before interpreting the result.
