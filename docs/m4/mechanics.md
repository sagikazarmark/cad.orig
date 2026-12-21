# Mechanical scope and deviations

Only input: the supplied Appendix A, *Modular subrack mechanical interface
v0.2*, experimental, 21 December 2026. No P1-parametric ZIP, test card,
P2-parametric ZIP, bench guide or fit-options ZIP was present. No comparison
to those revisions, printed samples, vendor CAD or measured tolerances is
possible. The legacy NUC design is a separate product. All dimensions below
are nominal millimetres. **No load, hardware compatibility, fit or safety
qualification.**

|Layer|Implementation|
|---|---|
|Field|Aisle view: +X right, +Y rearward from the front face, +Z above the bearing. 420 wide, 84 positions; seam at 210 between 207.5 and 212.5. No centre exclusion. Grid origin is independent of neighbours. The 19-inch rack, post offsets, ears and fastener mounting are outside the model.|
|Stack|Lower 8.5 or 34, clear 120, upper 4 or 23. Overall 132.5 or 177. Lower bearing slab from Y=6.7 to 150 at Z=0, upper slab from Z=120. Both are simplified reference envelopes. No stiffness model, connection to posts or upper restraint.|
|Allocations|Width W=5n. Guided widths ≥15, fillers 5/10 reserve only and require separate retention. Deck width W−1, inset 0.5. Devices centered inside that width; a 12 mm device fits the 15 mm nominal lateral envelope analytically. No provision for protruding connectors.|
|Rail|Study solid, 420 × 2 × 8.5. 84 closed Y-axis bores on Z=−4.5 from X=2.5 at pitch 5. Even D38 leaves a nominal 0.6 end margin. Exceeds a 256 mm A1 bed. No automatic split.|
|Guide|X=5i+7.5. Head 10 × 3.7 × 8 at Y=2…5.7 in the open 4.7 well. Front pocket depth 2.1, side N/10. Through screw relief. Rib 2.4 wide × 1.5 high on the same centre from Y=2 to 150. The head and rib are one removable study solid. No locating detent, lift tool recess, rear receiver or independent keeper.|
|Carrier|Open 5 mm deck from Y=0…150, channel C/10 wide × 1.8 deep open at rear and clear along the key. Front shoulder at 0, 2 mm flange to Y=−2 with matching bore. Reference boxes 140 deep × 110 high seat on Z=5, top 115 ≤119. Empty deck top 5. A 117 chassis would exceed this design. No side supports or payload fasteners.|
|S intent|One DIN 562 M3 thin square nut (5.5 × 5.5 × 1.8) and one M3 per guided bay in the BOM only. Flange 2 + rail 2; M3 × 8 trial leaves 4 past the face and projects 0.3 past the modeled head. Confirm actual tip, thread and tool clearance. Service removes the screw and could drag the guide. Production length undecided.|
|Q/P|No geometry or substitution. Reject Q below 25 mm and reject unsupported mechanisms even at adequate width. Spring reach to −32, second peg, deeper tip relief and moving contacts remain unapplied trials.|

Fit options: C27/28/29, N57/59/61, D32/34/36/38. C28-N59-D36
gives 0.2 side, 0.3 roof and 1.4 between bores. If adjacent carriers
each use the full nominal side clearance toward one another, 0.6 remains
before error, thermal movement and yaw. This is a geometric budget only.
The early lift risk remains: a 1 mm vertical displacement leaves only
0.5 mm engagement. Angular guide insertion, loaded lift, long travel under
load, twisting, extraction, cable bends, service loops, door and finger
clearance, latch endurance and full-width stiffness are unresolved.
The interference command includes the references. Expected shared faces
include rail/head, rail/flange, bearing/rib, bearing/deck, head/deck and
deck/device. An overlap is possible interference. Unknown requires further
investigation. Neither a contact nor a separated pair proves feasibility.

## Short screen

This subset uses the same rib, channel, pocket, screw cutter and rail pitch
as the field. Each selection makes a single 20 × 60 key with a 3 mm base,
47 mm rib and plain raised stop, one 20 × 32 × 5 slide, one 60 × 10 × 2
eleven-hole gauge and one detached short head. The head matches the full
guide head without its rib. Gauge hole 6 covers the nut. Gauge centre Z=−4.5,
height 10, centered vertically. The chosen D controls both the gauge and
the relief. An M3 × 8 test screw protrudes 2.3 past the gauge/head stack
without a flange. This is separate from the field fastener decision.

Differences from full P1: one selection at a time, no recessed labels,
notches, multi-pocket bar, fixed 3.8 relief, separate bore ladder or
paired sets. Repeat the configurations manually and label specimens.
No P2 25 mm bench bay, cap, complete S fixture, spring or printed lock.
The 3MF packs four independent bodies in a single row with 5 mm gaps,
125 × 60 overall. Recenter together in the slicer if required. Field
and fork print layouts use ordinary unbounded export packing; they are
not approved plates. See [test card](test-card.md).
