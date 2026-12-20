# Authoring mechanical features

The useful level of abstraction in M1 is a **named mechanical feature
with explicit dimensions and a checked result**. Compare three ways to
build the same annular spacer, bottom at Z=0, centred on the Z axis.

```rust
// Direct cadrum 0.9.3
let stock = Solid::cylinder(4.5, V::Z * 1.2);
let tool = Solid::cylinder(2.1, V::Z * 3.2).translate(-V::Z);
let spacer: Solid = (&stock - &tool).build()?;

// cad_kit::features: outside diameter, bore diameter, height, all mm
let spacer = cad_kit::features::ring(9., 4.2, 1.2)?;
```

```python
# Reference idioms, illustrative. No Python runtime in the product.
from build123d import Cylinder, Pos
spacer = Pos(0, 0, .6) * (Cylinder(4.5, 1.2) - Cylinder(2.1, 3.2))
import cadquery as cq
spacer = cq.Workplane("XY").circle(4.5).circle(2.1).extrude(1.2)
```

The [shared helper](../../crates/cad-kit/src/features.rs) checks diameter
order, maintains the 1 mm cutting overrun on each end, and makes radius
conversion visible in one place. Both the rack and washer use it. It
adds no extra boolean operation. The washer's stronger minimum radial
wall belongs to its parameter validator. `Pose` similarly centralizes
the transform order used by all outputs.

## What stays in each recipe

* [Rack](../../crates/generators/src/rack.rs): model the joint profile with
  arcs and lines, extrude it, batched cuts for screw access and seats, then
  mirror the left panel. A `Seat` derives guide positions and pitch from the
  device. Local `block`, `prism`, `stop`, `rail`, `panel`, `holes` and
  `screw_cutters` express different alignments and machining intent. The
  holder reuses mirrored stock and builds a single boolean expression.
* [Enclosure](../../crates/generators/src/enclosure.rs): `rounded` fillets
  just the vertical edges, with offset radii for the cavity and locating
  lip. The slotted lid uses an extruded closed wire. Place all boss centres
  once and use them for both solids. The checked lip and corner constraints
  matter more than shortening the primitive calls.

Explicit axes and geometric edge predicates are easier to inspect and
test than face ordinals. Keep selector tolerances separate from fit
clearance. Use tool overrun or overlap for through holes and fused posts;
avoid overrun where a cut must leave a specific thickness. OCCT can still
reject an in-range boolean. Add context to kernel errors and preserve
the smallest failing design. Measurements in [benchmarks](benchmarks.md)
show solid construction dominates rack edits. Coarse triangles alone
cannot remove that bottleneck.

Prefer direct cadrum for surface-specific fillets, chamfers, mirrors and
profile work. For a future library, compare a dimensioned slot, an axis-aware
counterbore and a rounded plate across another independent part before
standardizing their reference points. These are discoverable functions an
agent can test using `cad describe`, `validate`, `generate` and `inspect`.
The [research notes](research.md) compare upstream alternatives.
