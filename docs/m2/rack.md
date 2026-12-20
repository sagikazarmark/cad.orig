# Incremental NUC rack construction

The [rack recipe](../../crates/generators/src/rack.rs) still accepts the
[M1 Design v1 parameters and presets](../m1/generators/nuc-rackmount.md).
The following builders are internal Rust types. `Job::generate_cached`
validates the full design before the recipe projects it into part inputs.
Keep the adaptation and derived geometry private; the [attribution and
use restrictions](../m1/generators/nuc-rackmount.md#attribution-and-use)
still apply.

## Building a bay

Previously the assembly loop supplied the whole rack to the solid builder
and constructed every definition on every job:

```rust
let s = Seat::new(self, device);
let part = a.add(Part::new(id, &name, holder(self, &s, layout)?, color));
a.place(part, Pose::at(x, 0., 0.));
```

Now the loop selects a side and device, obtains a local definition from
the job's cache and places it. The same screw coordinates drive the deck
cutters and the two optional NUC8 rings:

```rust
let x = side.x();
let holder = Holder::new(self, side, device);
let part = a.add(holder.part(cache)?);
a.place(part, Pose::at(x, 0., 0.));

if spaced {
    let ring = shared(&mut a, &mut rings, || BEH.part(cache))?;
    for y in holder.screw_positions() {
        a.place(ring, Pose::at(x, y, DECK));
    }
}
```

`shared` adds each repeated definition once per assembly. A dual NUC8
with spacers and reference boxes has four definitions and eight occurrences:
two holders, four copies of one ring and two copies of one envelope.
Translations in mm are relative to the front of the rack, X right, Y rear,
Z up. Even an individual half sits at X = −120.65 or +120.65. The tray sits
at X = 0. A single right half uses `device`; a paired right half uses
`right_device`. Assembly poses stay separate from the local print geometry.

## What changes a key?

`key` serializes `[model ID, model version, recipe with version, inputs]`
as compact JSON. The inputs are the complete typed values used by the
builder. Dimensions retain full `f64` precision. Bump the relevant recipe
version when fixed dimensions, device tables or construction change.

| Recipe | Inputs and effect |
|---|---|
| `holder-v1` | Side (`left`, `right`, `tray`), selected device, side/end/foot clearances, ventilation, post height, and either the hold-down recess diameter and depth or `null`. The left flange has hex nut pockets; the right has round head seats. Ears face outwards. A tray has neither flange nor ear. |
| `spacer-v1` | Outside diameter 9, bore 4.2, height 1.2. One definition supplies all NUC8 rings when both spacers and hold-downs are enabled. |
| `envelope-v1` | Device and underside gap. Rings raise the NUC8 underside 1.2 mm and leave the top fixed. The envelope is reference-only. |
| `coupon-v1` | Only recess diameter and depth. The coupon uses the same `Recess::cutters` as the holder. |

For example, turning spacers on for a NUC8 with hold-downs and references
changes its envelope key from
`["nuc-rackmount",1,"envelope-v1",{"device":"nuc8","gap":0.0}]` to
`["nuc-rackmount",1,"envelope-v1",{"device":"nuc8","gap":1.2}]`.
The holder keys stay the same. Changing end clearance moves the envelopes
and rings with their screw pattern while changing the local holder geometry.

For a fresh cache, constant preview quality and the default pair without
accessories, `manifest.cache` reports counts per job:

| Edit | `solid_builds` | `solid_hits` | `mesh_hits` |
|---|---:|---:|---:|
| A: NUC7 left, NUC8 right | 2 | 0 | 0 |
| B: change only left to NUC8 | 1 | 1 | 1 |
| Return to A | 0 | 2 | 2 |
| Change shared side clearance from 0.2 to 0.45 mm | 2 | 0 | 0 |

These counts assume the definitions and meshes remain resident. Quality
belongs to the mesh cache; poses, revision-local picking keys and display
visibility are separate. A fresh `Job::generate` or `Rack::build` starts
with an empty cache. See [benchmarks](benchmarks.md) for the browser workload.

## Checks

```sh
devenv shell -- scripts/verified.sh cargo test --release --locked -p generators --features kernel rack
```

The tests compare cached jobs with fresh builds, probe rail clearances
and reference undersides, and check placement changes. The coupon test
changes mesh quality, rejects an invalid edit and probes the deeper recess.
After an interactive rack preview the export test reimports assembled STEP
with cadrum and checks the joint, ears and four ring locations. It computes
signed volume from the binary STL triangles and compares it with a clean export.
These checks cover selected geometry and quantities. Physical fit, load
capacity and thermal performance still need testing.
