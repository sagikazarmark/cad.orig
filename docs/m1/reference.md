# NUC rackmount v3.4 · private mechanical reference

Use the v3.4 STEP geometry for the rack and full fit trays. The v2 calibration
gauge and the M0.5 synthetic rack have different dimensions. This is a
baseline for comparison with M1 builds; all results here concern the supplied
files alone. Dimensions are millimetres. [Measurements](evidence/reference.json)
· [read-only checker](../../scripts/reference1.py).

**Two details matter for comparison.** The rear stops leave **92.4 / 94.4**
clear on NUC7 / NUC8. The README lists 91.4 / 93.4. The flat faces in all six
STEP exports and the stop placement in `mount.py` agree on the larger spans.
The source blank's right ear slots are 0.002857 higher than the left pair.
Using symmetric nominal heights changes the right half by that amount.

## Input and coordinates

`NUC-rackmount-v3.4.zip`, SHA-256
`28ec4724c65b35ed5650e3ffd57a0f583208c343ada9751763819352e9168a0d`,
includes `19-inch-blank.step` with **two** solids. The original blank is
available for private comparison. Manufacturer assemblies, physical samples
and printer output are absent. I read the README, source and logs separately
from the measurements. The checker reads the archive in memory, verifies the
digest and ZIP CRCs, and never invokes the supplied scripts.

* Looking from the front, left is negative X. Rack STEP and blank coordinates
  `(X,Y,Z)` run right, down and rearward. Convert to print coordinates
  `(x,y,z) = (X,Z,22.25−Y)`: right, rearward, up. The mating plane is x=0,
  the front is y=0 and the bed is z=0. The tray centreline is x=−120.65
  on the left, +120.65 on the right. Rack STLs retain these lateral offsets.
* Test trays, spacer and coupon already use print coordinates in STEP and
  STL. The fit tray is a trimmed section of a left module, centred at x=0,
  without the wings and outer braces. Below, **u** is x relative to the bay
  centreline, **m** is the chassis centre depth and **v** is y−m.
* Evidence bounds are `[xmin,ymin,zmin,xmax,ymax,zmax]` in the named frame.
  `slot_ends_xz` and `joint_yz_xmin_xmax` use global print coordinates;
  `foot_xy` uses `(u,y)`. The three spans are inside width, inside depth and
  rear opening width. Reported digits distinguish small CAD differences;
  they do not establish achievable printer accuracy.

## Seating and access

|Feature|NUC7|NUC8|
|---|---:|---:|
|README target|BOXNUC7PJYHN2|BOXNUC8i7BEH2|
|Nominal case width × depth from source|115 × 111|117 × 112|
|Case front / m / rear|4.5 / 60 / 115.5|4.5 / 60.5 / 116.5|
|Tray width × depth × height|123.4 × 120 × 33|125.4 × 121 × 33|
|Clear width × depth|115.4 × 111.6|117.4 × 112.6|
|Stop faces, y|4.2 / 115.8|4.2 / 116.8|
|Foot pitch across × along|95 × 90.80|95 × 90.85|
|Foot pattern shift toward rear|0|0.475|
|Foot rows, y|14.60 / 105.40|15.55 / 106.40|
|Hold-down rows, y|17.5 / 102.5|18 / 103|
|Approximate projection above face, per README|7.5|9.4|
|Measured STEP volume, tray / left / right (mm³)|58,832.15 / 95,067.11 / 95,132.79|60,686.37 / 96,565.65 / 96,631.33|

* Deck z=0…5, starting at y=3 with a 1 mm overlap into the face. The case
  sits on z=5. The face is open above the sill between the guides. Each
  side has 0.20 clearance; both ends have 0.30. Four Ø13.3 through holes
  at u=±47.5 give a nominal 0.40 radial allowance for Ø12.5 feet. Moving
  simultaneously by both clearances consumes √(0.20²+0.30²) ≈ 0.361,
  leaving only 0.039 radial margin before tolerances, rotation or shrinkage.
  The NUC8 shift applies to the feet alone. Vents and screws follow m.
* Let r be half the clear width and L the tray depth. The side walls are
  4 thick. Posts rise 28 above the deck. Between y=14 and L−11 the rail
  rises 3.5. Source rounds the profile by R2 and upper edges by R0.85.
  Stops are 12 wide × 4.2 deep at |u|=r−5.5, 6 high in front, 12 behind,
  with R2 and R0.8 top rounds. Each stop overlaps a side wall by 0.5,
  so the clear span between their straight inner faces is 2(r−11.5).
* Eight through vents have R3 corners. Centre `(u,v)` and width × depth:

  |Front group|Rear group|
  |---|---|
  |(−32,−20) 18 × 39|(−32,23) 18 × 36|
  |(−12,−20) 13 × 39|(−16,23) 8 × 36|
  |(9,−20) 11 × 39|(5.5,26) 13 × 24|
  |(30,−20) 24 × 39|(26,23) 18 × 36|

The checker found the expected 32 vent corner axes and eight foot/screw
cylindrical surfaces per tray or half. For each of the six exports it also
intersected the solid with ten boxes derived from `check.py`: full nominal
case to 50 above deck, front opening 96 wide above z=13.25, rear upper
90 wide above z=10.25, rear lower 36 wide at z=12.25…23.25, both sides at
v=−42.5…45.5 above z=9.75 and four expanded bottom openings. No intersection
contained a solid. These envelopes rely on the supplied NUC7CJY / NUC8ixBEH
opening assumptions. The PJYHN revision, plugs, cable bends, card extraction,
lock access, power button use and airflow still need physical checks.

## Fasteners and rack interfaces

* Two optional M3 chassis paths at u=0, v=±42.5 have Ø6.5 flat recesses
  from below to z=2 and Ø4.2 bores for the remaining 3. A nominal Ø5.7 ×
  1.65 button head has 0.40 radial and 0.35 axial clearance. `coupon.py`
  describes the same section at the centre of a 20 × 16 × 5 test piece.
  The optional BEH ring is Ø9 outside, Ø4.2 inside, 1.2 thick. Use two
  only if the actual gap warrants it. The assumed case gap is 0 for NUC7
  and 1.2 for NUC8. Projection into the case is under-head length minus
  3 minus that gap. Verify thread engagement and bottoming on the actual
  unit. The archive gives no approved screw length for this installation.
* Each blank face is 241.3 × 44.5 × 4 thick, outer corners R5 and front
  edge break 0.4. The pair spans 482.6. Two horizontal through slots per
  ear, 13 × 6.5 overall, have R3.25 ends at |x|=230.112 and 236.612.
  Left centre heights 6.375 and 38.125, right 6.377857 and 38.127857.
  The across-rack pitch of the slot midpoints is 466.724.
* The centre flange reaches y=44. Its 6 mm body flares to 15 at the root
  with R9 relief. The straight lower edge is at z=4, upper at z=40.5
  (R3 transitions near the face, R8 toward the rear). The three cross-bores
  along X are Ø5.2 at `(y,z)` = (13,22.25), (36,12), (36,32.5). Left hex
  pockets are 7.9 across flats, 4.6 deep to x=−1.4. Right circular seats
  are Ø9.5, 2.6 deep to x=3.4. The forward seat has additional R6 access
  at the root. Both variants keep the blank's ear and joint axes. Check
  actual nut fit, tool access and screw projection before using the README's
  suggested three M5 × 16 screws and nuts.
* Each triangular buttress starts at |u|=r+1, extends outward 28 at y=3
  and tapers back to its inner edge at y=44, z=0…8.25 before union. Load
  from above. Heights inferred from the README projections are about 47
  and 48.9 above deck; reserve overhead space even with a nominal 1U face.
  Check strength, deflection, sustained creep, retention and temperature
  under real loads. The handoff has no transport or thermal qualification.

## Mesh and project checks

All nine STEP files passed OCP validity checks: two solids in the blank,
one in every other file. All eight binary STLs had positive signed volume,
nonzero triangle areas and one opposite mate per directed edge using exact
float coordinates. Bounds differed from print-frame STEP by less than
0.01 mm; maximum absolute volume error was 0.0597% (ring), under 0.0041%
for the six NUC meshes. This checks orientation and coarse agreement.
Self-intersection and complete surface equivalence were not tested.

`project.py` describes two unsliced Bambu Studio projects. The checker
followed each build item through its component, verified the translation,
matched every triangle vertex to the recentered STL within 0.000001 mm and
checked each plate against the 256 mm bed after removing the 307.2 layout
pitch. Rack plates 1–4: NUC7 left, NUC8 right, NUC7 right, NUC8 left.
Choose 1+2 or 3+4. Minimum nominal lateral margin is 7.35 per side.
Manual support paint counts 78 / 81 / 81 / 78 are confined to the joint
region. The fit project has one plate per tray, support disabled and no
paint. These counts agree with `audit.txt`; the STL counts and seating
measurements agree with `verify.txt` and `fit.txt` where covered.

Project assumptions: A1 0.4 nozzle, 0.20 layers, textured PEI, PETG HF,
five walls, 30% infill. Rack support is manual, plate only, 0.2 top gap,
two interface layers. An STL or generic geometry-only 3MF does not carry
these settings. Inspect the 4 mm joint overhang, slot bridges, nut pockets
and 1.15 radial counterbore ledge before printing. Slicer import, toolpaths
and physical fit remain untested.

## Reproduce privately

From the repository root with the supplied ZIP and the existing Python 3.13
environment (`cadquery-ocp-novtk` 8.0.1.1.0; OCP reports 8.0.1.1):

```bash
source out/env
export LD_LIBRARY_PATH=$(ls -d /nix/store/{myhwfd*,nz6yl*,p3sfb*,mm4v6*,kp68n*}/lib | paste -sd:)
out/check05/bin/python scripts/reference1.py > out/reference.json
diff -u docs/m1/evidence/reference.json out/reference.json
sha256sum NUC-rackmount-v3.4.zip
```

The digest matched before and after inspection. OCP is a separate OCCT
build; shared kernel errors are possible. No private design input is included
in this evidence.

**Attribution and scope.** The supplied README credits
[Mauker’s 19-inch Modular Rack Mount Blanks](https://makerworld.com/en/models/770165)
and cites Mixmeister’s slim NUC mount as a dimensional reference. It identifies
the open face, braced trays, guides, stops, vents and mounting holes as
adaptations under the same **BY-NC-SA** terms. Both 3MF files declare BY-NC-SA.
The exact licence version and downstream redistribution rights were not
independently verified. Keep the inputs, measurements and derived designs
private pending review of attribution, noncommercial and share-alike terms.
