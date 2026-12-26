use std::geo2d::*;
use std::ops::*;

/// Tubular spacer with a through bore centered on the Z axis.
pub part Spacer(outer = 20mm, bore = 8mm, length = 12mm) {
    std::assert(outer > bore, "bore: The bore must be smaller than the outer diameter.");
    Ring(outer_diameter = outer, inner_diameter = bore).extrude(height = length);
}
