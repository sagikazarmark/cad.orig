use std::geo2d::*;
use std::ops::*;

/// Bore size is the diameter of a round opening or the distance between opposite flats.
pub part Socket(profile = "Hexagonal", size = 10mm, outer = 20mm, height = 8mm) {
    if profile == "Round" {
        std::assert(outer >= size + 2mm, "outer: Leave at least 1 mm around the bore.");
        Ring(outer_diameter = outer, inner_diameter = size).extrude(height = height);
    } else if profile == "Square" {
        r = size / (2.0 * std::math::cos(45°));
        std::assert(outer >= 2.0 * r + 2mm, "outer: Leave at least 1 mm around the square corners.");
        (Circle(diameter = outer) - Ngon(n = 4, radius = r)).extrude(height = height);
    } else {
        std::assert(profile == "Hexagonal", "profile: Choose a supported bore shape.");
        r = size / (2.0 * std::math::cos(30°));
        std::assert(outer >= 2.0 * r + 2mm, "outer: Leave at least 1 mm around the hexagon corners.");
        (Circle(diameter = outer) - Ngon(n = 6, radius = r)).extrude(height = height);
    }
}
