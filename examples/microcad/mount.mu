use std::geo2d::*;
use std::ops::*;

/// Mounting plate with a through bore 12 mm from the right edge.
pub part Mount(width = 80mm, height = 50mm, thickness = 6mm, diameter = 8mm) {
    std::assert(width > 12mm + diameter / 2.0, "width: Increase the plate width to leave material around the bore.");
    (
        Rect(width, height, x = 0mm, y = 0mm)
        - Circle(diameter = diameter, center = (x = width - 12mm, y = 15mm))
    ).extrude(height = thickness);
}
