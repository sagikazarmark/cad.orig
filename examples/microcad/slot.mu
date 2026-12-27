use std::geo2d::*;
use std::ops::*;

/// A rectangular through slot in a 60 × 36 mm plate. Positive angles turn counterclockwise from the long edge.
pub part Slot(angle = 30°, length = 32mm, width = 6mm, thickness = 5mm) {
    rise = length * std::math::abs(std::math::sin(angle)) + width * std::math::abs(std::math::cos(angle));
    std::assert(rise <= 32mm, "angle: Rotate or shorten the slot to leave 2 mm at both edges.");
    (
        Rect(60mm, 36mm)
        - Rect(width = length, height = width).rotate(angle)
    ).extrude(height = thickness);
}
