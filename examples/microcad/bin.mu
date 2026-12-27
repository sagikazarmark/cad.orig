use std::geo2d::*;
use std::ops::*;

/// Open square bin with a floor as thick as its walls. Capacity is the space inside, up to the rim. Keep at least 10,000 mm³.
pub part Bin(side = 56mm, height = 43mm, wall = 3mm) {
    inside = side - wall * 2.0;
    inside_height = height - wall * 1.0;
    floor_area = inside * inside;
    capacity = (floor_area / 1mm²) * (inside_height / 1mm) * 1mm³;
    std::assert(capacity >= 10000mm³, "height: Increase the height or width, or thin the walls to hold at least 10,000 mm³.");
    Rect(side, side).extrude(height = height)
        - Rect(inside, inside).extrude(height = height).translate(z = wall);
}
