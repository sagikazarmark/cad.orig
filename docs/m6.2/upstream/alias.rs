// Standalone probe, no project, editor, graph, transforms or file I/O.
use cadrum::{DVec3, Solid};

fn main() {
    let a = Solid::cube(DVec3::ZERO, DVec3::splat(10.));
    let b = Solid::cube(DVec3::ZERO, DVec3::splat(10.));
    println!("alias: {:?}", (&a * &a).build().map(|s| s.volume()));
    println!("distinct: {:?}", (&a * &b).build().map(|s| s.volume()));
}
