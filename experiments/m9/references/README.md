# M9.0 · One exterior edge of the mounting plate

From the repository root, with stable Rust (1.65+), no Cargo or dependencies:

```sh
mkdir -p out
dir=$(mktemp -d out/m9-references.XXXXXXXX)
rustc --edition=2021 --test experiments/m9/references/references.rs -o "$dir/references" \
  ${CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER:+-C "linker=$CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER"}
"$dir/references" --test-threads=1
```

The [drawing](../fixtures.md) fixes the two intended finish inputs. This
probe tests selection policy using synthetic straight edges and explicit
contributor lists. It does **not** make a solid, execute either finish, read
kernel history or establish that a real packet supplies the join.

## What the assertions compare

|Change|Unsafe control|Required guarded outcome|
|---|---|---|
|Width 80 → 100, reversed enumeration|Old slot selects B; old coordinates miss|A stays at (0,0), C moves to (100,50), both Z0–6|
|Delete C|Closest midpoint selects B|`MissingEdge`|
|Remove C between Z2 and Z4|Closest midpoint ties; order chooses the fragment|`Split` in either order|
|Fill the notch and unify|One apparently exact line|`Merged` (lower, filler, upper)|
|Two identical C records|First match looks correct|`Ambiguous(2)` even for a live pick|
|Suppress pocket, bypass to stock|Same external coordinates|`Suppressed`|
|Change producer ID, profile link or incarnation|Same corner and shape|`MissingProducer` or `Replaced`|
|Reissue preview, revise source or restart worker|Same triangle can name B instead of C|`StalePick`, including a still-visible old preview|

The durable key is scoped to one part, a fixed +Z plate and one pocket
result. It names the pocket ID, profile link, producer incarnation and
outside corner. A structural replacement must change a link or get a new
incarnation. Reusing all of them is undetectable. Width is evaluated in mm;
the role supplies the expected current line. Only one descendant with one
parent and matching support qualifies. Empty provenance blocks resolution;
the adapter must distinguish a complete empty result from unavailable
history. The split diagnostic recognizes two disjoint anchored fragments;
other multiple matches remain ambiguous. No fallback or automatic repair.

The repair test explicitly changes chamfer C to B on the notched draft.
Cancel drops the proposal; a fresh selection and the edit commit together.
Undo reapplies the previous source at a new revision. Replay rebuilds edges
from typed source with both enumeration orders. This is a transaction
fixture, without serialization, a real undo stack or persistence across
processes. It assumes filleting A leaves the other named edges intact.

## Scope and bounds

* Binary64, finite vertical segments with increasing Z, 0.0001 mm absolute
  component tolerance; the fixture accepts widths 20–1000 mm only.
* At most 64 candidate edges, four parent entries per edge, two consumers.
  Each resolution checks the bounds before visiting parent entries and
  examines at most 256 of them. Excess work fails without truncation.
  Fixture generation has at most five records. These bounds cover neither
  kernel work nor untrusted input decoding.
* One occurrence and root. Picks assume a verified boundary-side mapping,
  indexed directly by triangle in this toy packet. A triangle alone cannot
  establish edge identity. The host must retire tickets on cancellation,
  reissue, undo, document switch and restart. Scene slots never enter a key.
* Conditional support only for authored roles with a complete, verified
  relation. Lost merge contributors, unannounced replacement or an incorrect
  but plausible side mapping can fool this model. Keep arbitrary subshape
  selection on hold pending independent adapter and geometry evidence.
