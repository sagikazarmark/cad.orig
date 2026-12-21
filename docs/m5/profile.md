# Experimental profile PS1 (immutable)

Require `profile: "PS1"` on each bin and plate including snapshots. A
changed interface needs another revision and decoder; no implicit defaults
on load. [Sources](gridfinity-research.md): S = Stu142, R = Rebuilt,
E = Extended, C = cq-gridfinity. All distances mm. No shrink or nozzle
compensation. Z zero on the underside, XY centred for bins. In any cell
the four arc centres are (±17, ±17); straight sides tangent to those
quarter circles. Given half-width a, radius = a − 17. Interpolate linearly
between successive (z,a) below. Add 42 per extra cell to overall span,
moving the outer arc centres accordingly.

|Feature / symbol|Published nominal and disagreement|PS1 datum, clearance and check|
|---|---|---|
|Grid p, u|S,R,E,C 42,7|Plate southwest origin; centres 21+42i,21+42j. Check centres and footprint after quarter turns.|
|Body W,D,R|S,R,E 41.5, R3.75; C nominal R4 before allowances|42n−0.5, R3.75; 0.25 edge, 0.5 between bodies. Check XY bounds.|
|Foot F|S,R,E 0.8/1.8/2.15 bands; C allows extra 0.25|Per cell (0,17.8),(.8,18.6),(2.6,18.6),(4.75,20.75). Both slopes 45°. Probe both ends and middle.|
|Socket P|S,R,E .7/1.8/2.15; C 4.75 high vs S 4.65|S (0,18.15),(.7,18.85),(2.5,18.85),(4.65,21). PS1 closed-bottom plate: shift up 2, stop at relative 4.25 to leave 0.4 edge and 0.8 web instead of a knife edge. Outer R4. Overall 42n × 42m × 6.25. Verify interior and edge, flat floor, min radial side gap .25.|
|Stack H,L|S sharp 4.4; R trimmed ~3.55, E 3.8|H=7h includes feet. Plain top H. Lipped top H+3.8; opening relative to H: (0,18.15),(.7,18.85),(2.5,18.85),(3.8,20.15). Flat .6 rim. Ledge below at H supports next foot at 7h pitch. Check two identical footprints; no interior support grid.|
|Wall w, floor t, divisions|C 1 wall/1.2 divider; S 2.25 floor over feet, E minimum .7|Local 1.2–2 wall and divider; 1.2–3 floor over 4.75. Rounded pockets leave continuous intersections; lip narrows opening near H. Check usable void, residual and one connected solid.|
|Hardware|S 26 pitch (±13), Ø6.5 × 2.4 for Ø6 × 2; bin Ø3 to depth 6, plate Ø3.5|Omit. At lowest floor top 5.95 a 6 deep bore breaks through; at plate floor 2 there is no 2.4 recess allowance. Reject extra fields.|

**Predeclared digital gates.** Compare exported STEP bounds and material
sections within 0.01 mm (well below .25 gap; avoid boundaries by ≥.02);
mesh envelope within .1 mm, oriented manifold. Build independent S nominal
foot and socket gauges from published coordinates without production inputs.
Candidate bin in S socket, S foot in candidate plate, and stacked bins at
H: require seating distance ≤.001 mm and common volume ≤.001 mm³ (reader
noise budget, as in M4). Shift .6 sideways or enlarge foot by .5 radially:
must penetrate. Separately test invalid cell coordinates and asymmetric
rotations. Distinguish analytical envelopes from measured artifacts; these
checks cannot establish printer fit, strength or universal compatibility.
