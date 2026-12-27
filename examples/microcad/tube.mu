use std::geo2d::*;
use std::ops::*;

/// Square tube with a uniform wall and an opening of at least 2 mm.
pub part Tube(outer = 20mm, wall = 2mm, length = 40mm) {
    inner = outer - wall * 2.0;
    std::assert(inner >= 2mm, "wall: Reduce the wall thickness or increase the outside width to leave a 2 mm opening.");
    (Rect(outer, outer) - Rect(inner, inner)).extrude(height = length);
}
