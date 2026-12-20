use anyhow::{Result, ensure};
use cadrum::{DVec3 as V, Mesh};
use preview::Packet;
use std::collections::HashMap;
pub fn packet(mesh: &Mesh, rev: u32) -> Result<Packet> {
    let mut local = HashMap::new();
    let keys = mesh
        .face_ids
        .iter()
        .map(|&f| {
            let k = local.len() as u32;
            *local.entry(f).or_insert(k)
        })
        .collect();
    ensure!(
        mesh.vertices.len() <= u32::MAX as usize
            && mesh.indices.len().is_multiple_of(3)
            && mesh.indices.iter().all(|&x| x < mesh.vertices.len()),
        "invalid kernel indices"
    );
    let vertices = |v: &[V]| v.iter().map(|p| p.as_vec3().to_array()).collect();
    let mut packet = Packet::new(
        rev,
        vertices(&mesh.vertices),
        vertices(&mesh.normals),
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| [p[0] as u32, p[1] as u32, p[2] as u32])
            .collect(),
        keys,
    )
    .map_err(anyhow::Error::msg)?;
    // cadrum 0.9.3 Mesh::edges is a sequence of NaN-separated polylines.
    for line in mesh.edges.split(|p| p.is_nan()) {
        for pair in line.windows(2) {
            let a = pair[0].as_vec3();
            let b = pair[1].as_vec3();
            ensure!(a.is_finite() && b.is_finite(), "invalid kernel edge");
            if a != b {
                packet.edges.push([a.to_array(), b.to_array()]);
            }
        }
    }
    Ok(packet)
}
