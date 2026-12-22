# Blank-part laboratory

The [frozen drawings](plan.md) use millimetres, X right, Y rearward and Z up.
Only the dimensions in those drawings were used. A matching historical ZIP
digest establishes provenance; it says nothing about fit. There was no
manufacturer or physical inspection. All geometry and projects in the
evidence are synthetic. Do not send them to a printer.

## What changed when the dimensions changed

1. **NUC adapter.** Follow the [guide](guide.md). A diameter of 13.7 comes
   from `foot + 2 * clearance`. The two independent hole patterns have
   different dependencies. Changing the Y pitch, then the offset, left
   volume at 87551.772374 mm³. Classification and cylinder positions
   distinguish these states. Trying the wrong sign and zero against the
   signed export failed in each reader run. The signed rows are −44.95 and
   +45.90. Width 150 moved only the attachment X centres; volume became
   94051.772374, then 112862.126849 at height 6. The four slots subtract
   another `4 × (12 − 5) × 5 × 6 = 840`. End centres lie 3.5 either side
   of Y ±30. Side ligament is 5.5. Undo restored round, Redo restored
   slots. The round branch remains in the source.
2. **Carrier.** Drive width with `deviceX + 2 * (side + wall)` and
   depth with `deviceY + 8mm`. Mirror the right guide across X=0.
   One millimetre of its height intersects the base. Each guide adds
   `3 × depth × 8`. The side gap stays 1 as the device grows. The
   through window at (12,−20) removes 1800 mm³. The reflected point
   stays in material. A point above the base on each guide and one just
   inside each guide check the two walls independently.
3. **Square mounting study.** Use two 2×2 surface cutters, each starting
   at (−pitch/2,−pitch/2). Change only the inner square from 75 to 80.
   Verify outer Ø4 from Z0–6 and Ø8 from 6–8 with probes just above and
   below the ledge. Constant volume alone cannot detect the change.
   This is a pitch exercise with no standards or load rating.
4. **Ear.** Union a 60×30×4 foot with a 60×4×30 web centred at Y13.
   Subtract two 12×5 Y slots and a cylinder rotated around X at Z20.
   Moving both slots rearward from Y−3 to −2 changes the near
   margin from 6 to 7. Check the Y cylinder limits 11–15 and a point
   in the open corner. No bent sheet or bend allowance is implied.
5. **Hex recess.** Intersect three 20-wide strips of depth
   `flats + 2 * gap` at 0°, 60° and 120°. Start at `height - pocket`,
   overrun 1. Subtract the pocket and a Ø5 through bore. Use cleared
   flats F=10.4 then 11.4. Volume is
   `7200 − 3√3 F²/2 − 5π(2.5)²`. Check the +Y flat at F/2, +X corner at
   F/√3 and signed floor at Z5. Rotating 30° interchanges those radii.
   This uses ordinary history; no dedicated fastener feature.
6. **Surface section.** The previous raw Tapered tool has a 6⅔ mouth
   in the legacy cut. The [surface tool](holes.md) specifies 8 at entry
   even as overrun changes from 1 to 2. Check 7091.091455 mm³ both times,
   then thickness 8, mouth 9, shaft 5, included angle 60° (half-angle
   30°, depth 3.464102), then bottom entry. In a separate branch, blind
   counterbore depth 4 leaves 4 of floor; mirror to the underside. Tests
   probe both sides of the actual wall, ledge, transition and floor.
   Missing opt-in, mouth 3 over shaft 4 and blind depth 8 in thickness 8
   were rejected. The SVG is a local analytic section; it cannot detect
   a previous pocket cutting through a declared floor. Confirm the stock
   interval against the solid.
7. **Rail assembly.** Pattern Ø4 at 10 from each end using `width - 20mm`
   pitch, add the stop at `width / 2 - 3mm`, then lengthen 120→130.
   The stop adds `6 × 12 × 4`. Duplicate the snapshot before separation:
   measured overlap 7769.203553 mm³. Move rails to (0,−70) and (20,70).
   Insert the UI-saved carrier and ear as snapshots, move ear to (110,0).
   Cancel the first 125 proposal. Confirm 125 shared and then 110 as a
   fork of the first rail, with Undo/Redo after each. Reopen: four solids,
   all six pairs separated. This demonstrates placement, not fastening.
8. **Transfer.** Start another blank document. Cut a centred pocket in
   80×50×30 using `width - 2 * wall`, `depth - 2 * wall`, height `height`,
   Z3. Wall 2→3 changes volume 25608→32088. Verify the side and floor.
   The earlier plate, bracket, window and case controls run separately.

## Measurements

Final Chromium 157 release sessions. Fit counts include per-state exports,
invalid attempts, Undo and Redo, and end before storage. Full traces span
reopens, including file actions and the assembly section for rail. Automation
time includes browser startup, file and frame waits, and local downloads.

| Study | Accepted records incl. reopen | Through Fit clicks / scroll | Full clicks / input / scroll | Full scroll px | Seconds | Reopened part mm³ |
|---|---:|---:|---:|---:|---:|---:|
| Carrier | 15 | 74 / 19 | 84 / 100 / 19 | 3525 | 9.27 | 61601.417899 |
| Square | 8 | 40 / 18 | 50 / 56 / 18 | 3497 | 15.57 | 123667.964715 |
| Ear | 13 | 63 / 13 | 73 / 80 / 13 | 1011 | 8.26 | 12924.380551 |
| Hex | 14 | 70 / 16 | 80 / 83 / 16 | 3224 | 9.34 | 6764.179245 |
| Sections | 13 | 69 / 19 | 79 / 73 / 19 | 5026 | 21.94 | 9474.336294 |
| Rail | 9 | 42 / 5 | 92 / 66 / 11 | 394 | 11.54 | 9497.203553 |
| Case | 7 | 30 / 3 | 40 / 39 / 3 | 60 | 6.47 | 32088.000000 |

`evidence/final/TASK` contains `tour.json`, `friction.json`, `rack.log.json`,
named states, browser downloads, `native/` CLI files, `validation.json` and
synthetic backups. Names: `carrier vesa ear hex holes rail case`. Compare
the 79 states using `scripts/read645.py`. UI creation uses ordinary controls.
The rail tour uses Open JSON only for its previously created parts. Generated
CLI prefixes must equal the corresponding saved source. Reader expectations
come from the drawings. OCP checks validity, solid/shell counts, mass, axial
surfaces and point classification; Core 3MF and binary STL are checked for
orientation, connectivity, dimensions and placement. Thresholds: 0.0001 mm,
0.001 mm³, mesh 0.05 mm / 0.2%. Largest part mesh volume error among
these seven sets was under 0.0034%. Integral reports round to six decimals
after testing tolerances. The initial runs and two reruns agreed on these
reports. The surface form still requires considerable scrolling, especially
when correcting several fields. No observed human performance is available.

## Assembly readback

`evidence/context/adapter/nuc-fork` contains the reopened world assembly.
First bounds (−75,−65,0)–(75,65,6); second (−50,95,0)–(90,225,6).
Volumes 112022.126849 and 104222.126849 mm³. The copy keeps Duplicate's
X offset of 20. Slots and feet are checked in both coordinate systems.
`evidence/final/rail/assembly` contains the four-body result. The ordinary
assembly mesh export lays parts out in a row at Z0 with 5 mm gaps. The two
NUC part centres are (75,65) and (225,65); the four rack centres are (55,6),
(177.5,6), (307.5,60), (405,15). These layouts extend beyond a 256 mm bed.
They are separate from a reviewed Prepare plan. Never infer a bed or world
pose from the other representation. The single-part arranged NUC control
has translation (128,128,0).
