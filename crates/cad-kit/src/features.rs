//! Small, explicit mechanical features. Dimensions in millimetres.
use anyhow::{Result, ensure};
use cadrum::{DVec3 as V, Solid};

/// Flat annulus on Z=0, centred on the Z axis. Both widths are diameters.
pub fn ring(outer: f64, bore: f64, height: f64) -> Result<Solid> {
    ensure!(
        outer.is_finite() && height.is_finite() && outer > bore && bore > 0. && height > 0.,
        "invalid ring dimensions"
    );
    let blank = Solid::cylinder(outer / 2., V::Z * height);
    // Let the tool overrun both planar faces by 1 mm.
    let tool = Solid::cylinder(bore / 2., V::Z * (height + 2.)).translate(-V::Z);
    Ok((&blank - &tool).build()?)
}
