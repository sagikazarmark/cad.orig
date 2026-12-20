//! Project a trusted assembly STEP on stdin into an isometric PNG or SVG.
use anyhow::{Result, ensure};
use cad_kit::Quality;
use cadrum::Solid;
use std::io::{stdin, stdout};

fn main() -> Result<()> {
    let format = std::env::args().nth(1).unwrap_or_default();
    ensure!(
        matches!(format.as_str(), "svg" | "png"),
        "choose svg or png"
    );
    let solids = Solid::read_step(&mut stdin().lock(), Default::default())?;
    ensure!(!solids.is_empty(), "STEP file contains no solids");
    let mesh = Solid::mesh(&solids, Quality::Preview.tessellation())?;
    let scene = mesh.scene(Default::default());
    let mut output = stdout().lock();
    if format == "svg" {
        scene.write_svg(&mut output)?;
    } else {
        scene.write_png([960, 720], &mut output)?;
    }
    Ok(())
}
