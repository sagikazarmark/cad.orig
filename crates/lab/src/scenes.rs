use preview::{Body, InstanceId, Packet, PartId, Scene};
use std::sync::Arc;

pub fn body(mesh: Arc<Packet>, index: u32, translation: [f32; 3]) -> Body {
    Body {
        mesh,
        rotation: Body::IDENTITY,
        tessellation: None,
        instance: InstanceId(index),
        part: PartId(index),
        translation,
        visible: true,
        color: [[0.18, 0.76, 0.83], [0.50, 0.55, 0.94], [0.38, 0.82, 0.56]][index as usize % 3],
    }
}

pub fn assembly(second: bool, visible: bool) -> Scene {
    let mut packet = Packet::fixed();
    packet.revision = 1 + second as u32;
    let mesh = Arc::new(packet);
    let mut other = body(mesh.clone(), 1, [if second { 126. } else { 98. }, 0., 0.]);
    other.visible = visible;
    Scene::new(vec![body(mesh, 0, [0.; 3]), other]).unwrap()
}

// Indexed, flat plate with separately selectable square patches. Equal surface
// density in all modes; only four perimeter edges per plate.
fn plate(side: u32) -> Packet {
    let mut vertices = Vec::with_capacity(((side + 1) * (side + 1)) as usize);
    let mut triangles = Vec::with_capacity((side * side * 2) as usize);
    let mut faces = Vec::with_capacity(triangles.capacity());
    for y in 0..=side {
        for x in 0..=side {
            vertices.push([x as f32, y as f32, 0.]);
            if x < side && y < side {
                let i = y * (side + 1) + x;
                let j = i + side + 1;
                triangles.extend([[i, i + 1, j + 1], [j + 1, j, i]]);
                faces.extend([y / 8 * side + x / 8; 2]);
            }
        }
    }
    let normals = vec![[0., 0., 1.]; vertices.len()];
    let mut p = Packet::new(1, vertices, normals, triangles, faces).unwrap();
    let a = side as f32;
    let corners = [[0., 0., 0.], [a, 0., 0.], [a, a, 0.], [0., a, 0.]];
    p.edges = (0..4).map(|i| [corners[i], corners[(i + 1) % 4]]).collect();
    p
}

pub fn stress(target: u32, mode: &str) -> Scene {
    let side = if mode == "mesh" {
        ((target as f32 / 2.).sqrt().round()) as u32
    } else {
        32
    };
    let count = if mode == "mesh" {
        1
    } else {
        target.div_ceil(2 * side * side)
    };
    let cols = (count as f32).sqrt().ceil() as u32;
    let shared = Arc::new(plate(side));
    let bodies = (0..count).map(|i| {
        let mesh = if mode == "objects" {
            Arc::new(plate(side))
        } else {
            shared.clone()
        };
        let mut b = body(
            mesh,
            i,
            [(i % cols) as f32 * 34., (i / cols) as f32 * 34., 0.],
        );
        if mode == "instances" {
            b.part = PartId(0);
        }
        b
    });
    Scene::new(bodies.collect()).unwrap()
}
