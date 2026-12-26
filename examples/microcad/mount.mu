use std::geo2d::*;
use std::ops::*;

/// Mounting plate with a through bore 12 mm from the right edge.
pub part Mount(width = 80mm, height = 50mm, thickness = 6mm, diameter = 8mm) {
    // The browser adapter reads these ordered dimensions from Mount().
    std::print("width = {width}");
    std::print("height = {height}");
    std::print("thickness = {thickness}");
    std::print("diameter = {diameter}");
    std::assert(width > 12mm + diameter / 2.0, "Leave material around the bore.");
    (
        Rect(width, height, x = 0mm, y = 0mm)
        - Circle(diameter = diameter, center = (x = width - 12mm, y = 15mm))
    ).extrude(height = thickness);
}
