use std::geo2d::*;
use std::ops::*;

/// Regular polygon standoff with an optional 6 mm through bore. Radius is measured to a corner.
pub part Standoff(sides = 6, radius = 10mm, height = 12mm, drilled = true) {
    if drilled {
        std::assert(radius * std::math::cos(180° / sides) >= 4mm, "radius: Increase the radius to leave at least 1 mm around the bore.");
        (Ngon(n = sides, radius = radius) - Circle(radius = 3mm)).extrude(height = height);
    } else {
        Ngon(n = sides, radius = radius).extrude(height = height);
    }
}
