use std::geo2d::*;
use std::ops::*;

/// Open tray, 20 mm tall. The floor and walls share one thickness. Keep at least 600 mm² of usable floor space.
pub part Tray(width = 80mm, depth = 50mm, wall = 3mm) {
    inside_width = width - wall * 2.0;
    inside_depth = depth - wall * 2.0;
    floor_area = inside_width * inside_depth;
    std::assert(floor_area >= 600mm², "wall: Enlarge the tray or thin the walls to leave at least 600 mm² of floor space.");
    Rect(width = width, height = depth).extrude(height = 20mm)
        - Rect(width = inside_width, height = inside_depth).extrude(height = 20mm).translate(z = wall);
}
