# Electronics enclosure · `enclosure` v1

The two printable parts are `base` and `lid`. The default box measures
96 × 64 × 32 mm assembled. It has four screw posts, nine rounded lid slots
and a solid front wall. Choose **Pocket** for a small box with a loose lid,
**Controller** for two diagonal screws and an offset connector window, or
**Instrument** for a larger box with four screws and 18 slots.

The implementation added the recipe, its schema, validation, tests and a
catalog entry. It uses the same part and print pose API as the rack; it
required no enclosure-specific form widget, worker command, scheduler,
rendering path or exporter. See the [native projection](../evidence/projection.png)
and [assembled view](../evidence/enclosure.png).

With the [native CLI](../cli.md) built, try:

```sh
mkdir -p out
target/release/cad defaults enclosure --preset Controller >out/controller.json
target/release/cad validate out/controller.json
target/release/cad generate --config out/controller.json --out out/controller
```

## Default design

```json
{
  "format_version": 1,
  "model": "enclosure",
  "model_version": 1,
  "parameters": {
    "width": 96, "depth": 64, "height": 32,
    "wall": 2.4, "corner_radius": 7, "clearance": 0.25, "lip_depth": 3,
    "boss_pattern": "four_corners",
    "ventilation": true, "vent_count": 9, "vent_width": 3, "vent_length": 32,
    "cutout": false, "cutout_width": 16, "cutout_height": 9, "cutout_offset": 0
  }
}
```

All distances are in millimetres. Keep the dimensions of disabled features
in the design. The schema checks their numeric ranges; geometric fit checks
apply when the feature is enabled.

## Placement and fit

- X runs along the front, Y points towards the back and Z points up. The
  origin is the front-left bottom corner of the bounding box. `height`
  includes the lid. `wall` applies to the sides, floor and lid plate.
  The base rim and the tops of the posts sit at `height − wall`.
- The lid's local Z = 0 plane rests on the rim. A 1.6 mm thick locating lip
  projects down by `lip_depth`. Its outside is inset by `wall + clearance`
  on each side. All corner arcs share centres, so the gap continues around
  the corners. The innermost radius must be at least 0.5 mm. A clearance
  below 0.2 mm raises a fit warning.
- `boss_pattern` selects `none`, `diagonal` (front left and rear right) or
  `four_corners`. The Ø8 posts have Ø2.5 blind pilots ending at the floor;
  aligned Ø3.4 holes pass through the lid. Each centre is inset from both
  nearest sides by the larger of `corner_radius` and
  `wall + clearance + 1.6 + 5`. This leaves at least 1 mm to the lip.
  The default centres form a 77.5 × 45.5 mm rectangle.
- Slots run along Y. `vent_length` includes the semicircular ends. Pitch
  equals twice `vent_width`. The front window is centred vertically between
  floor and lip. `cutout_offset` moves it along X from the centre of the
  wall. Both features stay in the straight central span, at least 1 mm
  clear of posts and corner transitions.

STEP and GLB show the assembled box. For STL and 3MF the base prints upright
and the lid turns 180° about X to put its outside face on the bed. Check the
plate size and any bridging over the connector window before slicing.
The lip locates the lid; without screws it can lift off. Screws, threads,
electronics and seals are omitted. Test pilot diameter, screw engagement,
clearance, connector access and cooling with the intended hardware, material
and printer. No physical fit, load, ingress or thermal rating is established.

## Checks

```sh
cargo test -p generators --release enclosure
scripts/verified.sh cargo test -p generators --features kernel --release enclosure
```

The first command covers configuration round trips, field diagnostics and
disabled options. The kernel test also checks the defaults, presets, a
30 mm square case with 0.05 mm clearance and a 300 mm case with 24 vents.
It verifies part bounds, poses, absence of solid interference, analytic
volumes, sections through the fit and openings, and the 3MF
writer's closed, consistently oriented mesh checks. Expected default volumes
are 39,192.350 mm³ for the base and 13,899.875 mm³ for the lid.

I also checked native CLI exports with the `step` and `enclosure` checks
in [verify1.py](../../../scripts/verify1.py) using OCP 8.0.1.1. Each STEP
assembly had two valid solids with no common solid volume. The paired holes,
corner and lip radii, slots and window edges matched the configuration.
Reading the binary STL coordinates directly, each directed triangle edge
occurred once with exactly one reverse edge in each part and combined plate.

| Design | Base mm³ | Lid mm³ | Combined STL triangles |
|---|---:|---:|---:|
| Default | 39,192.350 | 13,899.875 | 11,212 |
| Pocket | 8,921.198 | 4,567.014 | 2,232 |
| Controller | 36,379.343 | 13,943.455 | 8,704 |
| Instrument | 131,928.888 | 42,243.672 | 15,156 |
