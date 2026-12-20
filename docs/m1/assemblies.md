# Parts, placements and selection

`cad_kit::Assembly` owns definitions with one `cadrum::Solid` each and a
flat vector of occurrences. Name each definition with a unique, stable
ASCII slug (`left`, `right`, `lid`, `spacer`, …). Validation rejects duplicate
IDs, invalid placements, unplaced parts and empty printable output.
`Part::reference()` excludes a definition from manufacturing. The rack
envelopes are a useful way to check visual access. They are approximate.

```rust
let mut a = Assembly::default();
let i = a.add(Part::new("spacer", "Spacer", features::ring(9., 4.2, 1.2)?,
                        [0.95, 0.61, 0.20]));
for y in [-42.5, 42.5] {
    a.place(i, Pose::at(0., y, 5.));
}
```

In part-local Cartesian millimetres, apply rotations about fixed X, Y,
then Z (degrees), then translation. `Pose::point` uses a quaternion;
`Pose::apply` uses the solid transforms. STEP assembly, GLB and the
assembled preview use the same poses. [Print placement](exports.md) has
its own rotation and automatic packing. Never derive it from a camera,
an exploded view or a hidden part. The enclosure lid is upside down on
the bed relative to its seated position.

The worker meshes each definition once per quality request. At the scene
boundary it rotates vertices, normals and CAD edges once per distinct
`(definition, rotation)` and shares an `Arc<Packet>` for all translations
of that orientation. Each canvas uploads its own indexed geometry. This
preserves M0.5's two-level BVH, ray intersections and uniform-only
highlighting. Repeated parts with **different** rotations duplicate the
rotated packet and its index. Many unique rotations would justify
per-instance matrices and inverse ray transforms.

* `Hit.part` indexes the manifest's `parts`; `Hit.instance` indexes
  `instances`. Face and triangle keys live only for that accepted revision.
  The parts list uses a whole-part highlight on a representative occurrence.
  Clicking the canvas selects an actual face and activates the matching row.
* Checking visibility or exploding a design rebuilds a display scene from
  shared packets. This rebuilds local spatial indexes and may cause uploads.
  Displayed overall dimensions follow the visible pose. Row dimensions use
  local OCCT bounds; these can be slightly conservative around blends.
* Three viewports share one CPU scene and selection. Main, top and front
  have independent navigation. Reset remounts GPU surfaces and restores
  cameras. It leaves the worker and current design intact.

Tests: [rotation and picking](../../crates/cad-kit/tests/assembly.rs),
[rotated exports](../../crates/cad-kit/src/export.rs), [STEP and print
coordinates](verification.md), [live multi-view](evidence/multi.png) and
[exploded enclosure](evidence/exploded.png). No mating constraints,
collision solver or persistent face naming are provided.
