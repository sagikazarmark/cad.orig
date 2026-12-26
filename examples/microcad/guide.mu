use std::geo2d::*;
use std::ops::*;

/// One centered hole or a symmetric pair in a 24 mm wide block. Spacing is measured between centers.
pub part Guide(length = 60mm, height = 10mm, diameter = 6mm, paired = true, pitch = 32mm) {
    if paired {
        std::assert(pitch >= diameter + 2mm, "pitch: Leave at least 2 mm between the holes.");
        std::assert(pitch + diameter + 4mm <= length, "pitch: Leave at least 2 mm at both ends.");
        (
            Rect(length, 24mm)
            - Circle(diameter = diameter, center = (x = -pitch / 2.0, y = 0mm))
            - Circle(diameter = diameter, center = (x = pitch / 2.0, y = 0mm))
        ).extrude(height = height);
    } else {
        (Rect(length, 24mm) - Circle(diameter = diameter)).extrude(height = height);
    }
}
