use std::geo2d::*;
use std::ops::*;

/// Square frame with a 5 mm deep recess and a 3 mm thick ledge. Leave at least a 4 mm opening.
pub part Frame(outer = 60mm, rim = 6mm, ledge = 4mm) {
    recess = outer - rim * 2.0;
    opening = recess - ledge * 2.0;
    std::assert(opening >= 4mm, "ledge: Narrow the ledge or rim, or increase the outside width to leave a 4 mm opening.");
    (Rect(outer, outer) - Rect(opening, opening)).extrude(height = 8mm)
        - Rect(recess, recess).extrude(height = 6mm).translate(z = 3mm);
}
