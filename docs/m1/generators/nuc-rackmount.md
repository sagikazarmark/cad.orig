# NUC rackmount · `nuc-rackmount` v1

The default design pairs a NUC7 left half with a NUC8 right half, viewed
from the front. Each half includes a tray, a braced open face, a slotted
rack ear and a centre flange. Start with **NUC7 fit tray** or **NUC8 fit
tray** to check seating on a smaller print. The **M3 recess coupon** checks
the screw head alone.

With the [native CLI](../cli.md) built, choose fresh output directories:

```sh
target/release/cad presets nuc-rackmount
target/release/cad defaults nuc-rackmount --preset "NUC8 fit tray" >out/tray.json
target/release/cad validate out/tray.json
target/release/cad generate --config out/tray.json --out out/tray
target/release/cad generate --model nuc-rackmount --out out/rack
```

## Default design

```json
{
  "format_version": 1,
  "model": "nuc-rackmount",
  "model_version": 1,
  "parameters": {
    "layout": "paired", "device": "nuc7", "right_device": "nuc8",
    "side_clearance": 0.2, "end_clearance": 0.3, "foot_clearance": 0.4,
    "ventilation": true, "hold_downs": true, "spacers": false,
    "show_devices": false, "post_height": 28,
    "recess_diameter": 6.5, "recess_depth": 2
  }
}
```

All distances are in millimetres. Retain the complete parameter object when
editing JSON, including disabled settings.

- `layout` selects `paired`, `left`, `right`, `tray` or `coupon`. `device`
  selects the single bay or the left of a pair; `right_device` applies only
  to a pair. Either side accepts either device, including two of the same
  type. The part IDs are `left`, `right`, `tray` or `coupon` as applicable.
- `side_clearance` and `end_clearance` apply at each side and each end.
  The front stop stays at y=4.2. The chassis centre, feet, vents and
  hold-downs move rearward by the change in end clearance. Tray depth
  changes by twice that amount. `foot_clearance` is radial: Ø12.5 feet
  get Ø13.3 holes by default. Allow for movement on both axes, rotation,
  print shrinkage and actual feet. `post_height` is measured from the
  5 mm deck. The open sides have 3.5 mm rails; front/rear stops rise 6/12.
- `ventilation` opens eight rounded deck windows. Use a solid deck for fit
  checks only. `hold_downs` cuts two Ø4.2 holes on 85 mm pitch with flat
  underside seats. `recess_diameter` and `recess_depth` tune both seats or
  the 20 × 16 × 5 coupon, which requires hold-downs. Other tray dimensions
  have no effect on the coupon.
- With hold-downs enabled, `spacers` adds two occurrences of `spacer`
  per NUC8. Measure the actual recessed plate before using Ø9 × 1.2 rings.
  This option requires a NUC8 bay. The optional `show_devices` reference
  boxes (`nuc7`, `nuc8`) are initially hidden in the scene. Toggle their
  visibility to check overhead space. They omit details, feet and ports;
  for rings, the entire reference underside is raised by 1.2. Printable
  geometry excludes the references.

## Relationship to v3.4

See the [private reference measurements](../reference.md) for all axes,
case variants, interface dimensions, opening envelopes and project settings.
The supplied ZIP includes the two-solid blank. This Rust implementation
constructs the face, slots, chamfers, braces and mating flanges from measured
dimensions. Generation and tests need no archive, imported solids, Python
or manufacturer models.

| Default | NUC7 | NUC8 |
|---|---:|---:|
| Nominal chassis width × depth | 115 × 111 | 117 × 112 |
| Inside width × depth | 115.4 × 111.6 | 117.4 × 112.6 |
| Fit tray width × depth × height | 123.4 × 120 × 33 | 125.4 × 121 × 33 |
| Foot pitch across × along | 95 × 90.80 | 95 × 90.85 |
| Rearward foot offset | 0 | 0.475 |
| Clear span between rear stops | 92.4 | 94.4 |

These stop spans follow the supplied STEP and construction dimensions.
The archive README understates both by 1 mm. Both ears here use slot
heights 6.375 and 38.125, removing the original 0.002857 right-side offset.
The standalone tray omits the entire outer brace, including a small remnant
at the rounded rail edge retained by the original trimming operation.

All parts use X right, Y rear, Z up, with z=0 on the print bed. This matches
the supplied STL axes; for rack STEP in the archive convert `(X,Y,Z)` to
`(X,Z,22.25−Y)`. Part definitions centre on their bay in X. Rack occurrences
translate by −120.65 or +120.65 even when generating just one half.
The pair spans 482.6 × 44.5 at the front. Three Ø5.2 joint holes line up
across x=0, with hex nut pockets on the left and round head seats on the
right. Assembly STEP preserves this placement. STL and 3MF arrange printable
copies side by side. **Print individual halves on separate plates** for
a 256 mm bed. The generic exports omit the source Bambu Studio profiles,
plate layout, support painting and slicer instructions.

## Checks

```sh
cargo test -p generators --release rack
scripts/verified.sh cargo test -p generators --features kernel --release rack
```

Tests cover presets, invalid combinations, both trays, the default joint,
clearance extremes, screw sections, openings, coupon, shared spacers and
mesh closure. The kernel's conservative part bounds can extend about
0.165 mm past rounded edges. Use the actual geometry for fit checks.

I also exported both mixed pairs and both fit trays through the native CLI.
I read the assembly STEP files with OCP 8.0.1.1 and applied the surface,
seating and joint checks from [the reference checker](../../../scripts/reference1.py)
in the generator's Z-up frame. All six solids passed BRepCheck, the ten
keep-out boxes per solid, foot and screw sections, guide and stop dimensions
and 32 vent corners. Joint axes and pocket sections passed for all four
halves. The individual STL files had positive volumes, nonzero triangle
areas and a unique reverse mate per directed edge. STL volumes differed
from the corresponding generated STEP by less than 0.004%.

| Generated STEP volume (mm³) | Tray | Left | Right |
|---|---:|---:|---:|
| NUC7 | 58,829.89 | 95,067.75 | 95,133.32 |
| NUC8 | 60,684.11 | 96,566.29 | 96,631.86 |

Differences from the supplied STEP are below 2.27 mm³ for trays and
0.65 mm³ for halves. These checks cover selected dimensions and overall
volume; they do not prove complete surface equivalence.

## Before use

Inspect the slice, especially bridges, counterbores, slots and the 4 mm
relief beneath the centre joint. Plan support there. Test nut fit, tool
access and hardware lengths, including M3 engagement and bottoming in the
actual inserts. The default recess leaves 3 mm of floor. Check each unit
for seating, plug, card and lock access and cable strain. Load from above;
allow approximately 7.5 mm (NUC7) or 9.4 mm (NUC8) above the face plus
installation and ventilation space. Check deflection with support under
the rack and monitor creep and temperatures. No physical print, fit,
strength, transport or thermal qualification is claimed.

## Attribution and use

Adapted from the supplied NUC rackmount v3.4 design, itself based on
[Mauker’s 19-inch Modular Rack Mount Blanks](https://makerworld.com/en/models/770165).
The handoff also credits Mixmeister’s slim NUC mount as a dimensional
reference. Treat this adaptation and derived geometry as **BY-NC-SA**
per the handoff. Keep the work private pending verification of the exact
licence, attribution, noncommercial restrictions and share-alike scope.
