# M9 synthetic drawings · 2026-12-25

Frozen before implementation. Right-handed XYZ, mm and degrees. These
are mechanical test shapes only. Use binary64. For analytic checks require
0.0001 mm in lengths, 0.001 mm³ in volume and 1e-7 mm maximum absolute
sketch residual. Reject nonfinite or unresolved output. Preserve orientation.

1. Mounting plate: XY rectangle A(0,0), B(w,0), C(w,50), D(0,50),
   `w=80` then `100`. Fix A, make AB and CD horizontal, BC and DA vertical,
   set AB length w and BC length 50. Keep positive AB along X and BC along Y.
   Expect zero freedom. Repeat the width (redundant), then request w+1
   simultaneously (conflict). A separate unconstrained circle at (68,15)
   radius 4 has three freedoms before dimensions.
2. Extrude ABCD 6 along +Z. Through pocket Ø8 at `(w−12,15)` along Z
   using a tool from −1 to 7. Bounds (0,0,0)–(w,50,6), one valid solid,
   volume `6*(50*w−16π)`. The centre line must be empty; `(w−7,15,3)`
   and the reflected `(12,15,3)` must be material. The old centre (68,15,3)
   becomes material at w=100. A disjoint cut must not count as success.
3. Finish the vertical outside edge at A with R3, then the vertical
   outside edge at C with an equal setback 2. Expected additional removals
   `6*9*(1−π/4)` and `6*2` respectively. Preserve bore and extents.
   Splitting a selected edge, suppressing or replacing its owner or
   offering indistinguishable candidates requires an explicit repair.
4. Bushing: profile in XZ at Y=0, ordered `(r,z)` vertices (4,0),
   (10,0), (10,5), (7,5), (7,20), (4,20). Revolve around +Z, 360° or
   +90° toward +Y. Full bounds (−10,−10,0)–(10,10,20); quarter minima
   (0,0,0). Volume `π*(5*(100−16)+15*(49−16))` times the sweep fraction.
   Increase the upper outer radius from 7 to 8, replacing 49 with 64.
   Reject zero sweep and profiles crossing the axis.
