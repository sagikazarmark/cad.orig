use bytemuck::{Pod, Zeroable};
use preview::{Packet, Scene};
use std::{
    borrow::Cow,
    collections::HashMap,
    sync::{Arc, Weak},
};
use wgpu::{Buffer, BufferDescriptor, BufferUsages, Device, IndexFormat, Queue, RenderPass};

type Point = [f32; 3];

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct InstanceData {
    translation: Point,
    color: Point,
    ids: [u32; 3],
}

struct Group<'a> {
    mesh: &'a Arc<Packet>,
    instances: Vec<InstanceData>,
}

fn groups(scene: &Scene) -> Vec<Group<'_>> {
    // Keep first-seen draw order, including for non-consecutive repeats.
    let mut groups = Vec::new();
    let mut slots = HashMap::new();
    for b in scene.bodies().iter().filter(|b| b.visible) {
        let slot = slots.entry(Arc::as_ptr(&b.mesh)).or_insert_with(|| {
            groups.push(Group {
                mesh: &b.mesh,
                instances: vec![],
            });
            groups.len() - 1
        });
        groups[*slot].instances.push(InstanceData {
            translation: b.translation,
            color: b.color,
            ids: [b.mesh.revision, b.part.0, b.instance.0],
        });
    }
    groups
}

struct Streams<'a> {
    positions: Cow<'a, [Point]>,
    normals: Cow<'a, [Point]>,
    triangles: Cow<'a, [[u32; 3]]>,
    faces: Vec<u32>,
    lines: Cow<'a, [[Point; 2]]>,
}

impl<'a> Streams<'a> {
    fn new(p: &'a Packet) -> Self {
        // WebGL2 has no portable per-primitive ID. Borrow the original streams
        // unless an index belongs to multiple faces; split just those seams.
        let mut positions = Cow::Borrowed(p.positions.as_slice());
        let mut normals = Cow::Borrowed(p.normals.as_slice());
        let mut triangles = Cow::Borrowed(p.triangles.as_slice());
        let mut faces = vec![0; p.positions.len()];
        for (&tri, &face) in p.triangles.iter().zip(&p.faces) {
            for i in tri {
                faces[i as usize] = face;
            }
        }
        let mut splits = HashMap::new();
        for (t, (&tri, &face)) in p.triangles.iter().zip(&p.faces).enumerate() {
            for (j, i) in tri.into_iter().enumerate() {
                if faces[i as usize] != face {
                    triangles.to_mut()[t][j] = *splits.entry((i, face)).or_insert_with(|| {
                        positions.to_mut().push(p.positions[i as usize]);
                        normals.to_mut().push(p.normals[i as usize]);
                        faces.push(face);
                        (faces.len() - 1) as u32
                    });
                }
            }
        }
        let lines = if p.edges.is_empty() {
            Cow::Owned(p.feature_edges())
        } else {
            Cow::Borrowed(p.edges.as_slice())
        };
        Self {
            positions,
            normals,
            triangles,
            faces,
            lines,
        }
    }
}

#[derive(Clone)]
struct Geometry {
    // Prevent address reuse without retaining the packet's CPU arrays.
    source: Weak<Packet>,
    positions: Buffer,
    normals: Buffer,
    faces: Buffer,
    indices: Buffer,
    count: u32,
    lines: Option<(Buffer, u32)>,
}

pub(super) struct Batch {
    geometry: Geometry,
    instances: Buffer,
    count: u32,
}

impl Batch {
    pub fn draw(&self, pass: &mut RenderPass<'_>) {
        let g = &self.geometry;
        pass.set_vertex_buffer(0, g.positions.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_vertex_buffer(2, g.normals.slice(..));
        pass.set_vertex_buffer(3, g.faces.slice(..));
        pass.set_index_buffer(g.indices.slice(..), IndexFormat::Uint32);
        pass.draw_indexed(0..g.count, 0, 0..self.count);
    }

    pub fn draw_lines(&self, pass: &mut RenderPass<'_>) {
        if let Some((lines, n)) = &self.geometry.lines {
            pass.set_vertex_buffer(0, lines.slice(..));
            pass.set_vertex_buffer(1, self.instances.slice(..));
            pass.draw(0..*n, 0..self.count);
        }
    }
}

struct Upload<'a> {
    device: &'a Device,
    queue: &'a Queue,
    limit: u64,
    bytes: u64,
}

impl Upload<'_> {
    fn buffer<T: Pod>(
        &mut self,
        label: &str,
        data: &[T],
        usage: BufferUsages,
    ) -> Result<Buffer, String> {
        let size = size_of_val(data) as u64;
        if size == 0 || size > self.limit {
            return Err(format!(
                "{label}: invalid buffer size {size} (limit {})",
                self.limit
            ));
        }
        let buffer = self.device.create_buffer(&BufferDescriptor {
            label: Some(label),
            size,
            usage: usage | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue
            .write_buffer(&buffer, 0, bytemuck::cast_slice(data));
        self.bytes += size;
        Ok(buffer)
    }

    fn geometry(&mut self, mesh: &Arc<Packet>) -> Result<Geometry, String> {
        let s = Streams::new(mesh);
        let vertex = BufferUsages::VERTEX;
        Ok(Geometry {
            source: Arc::downgrade(mesh),
            positions: self.buffer("positions", &s.positions, vertex)?,
            normals: self.buffer("normals", &s.normals, vertex)?,
            faces: self.buffer("faces", &s.faces, vertex)?,
            indices: self.buffer("indices", &s.triangles, BufferUsages::INDEX)?,
            count: (s.triangles.len() * 3) as u32,
            lines: if s.lines.is_empty() {
                None
            } else {
                Some((
                    self.buffer("lines", &s.lines, vertex)?,
                    (s.lines.len() * 2) as u32,
                ))
            },
        })
    }
}

pub(super) fn upload(
    device: &Device,
    queue: &Queue,
    scene: &Scene,
    previous: &[Batch],
) -> Result<(Vec<Batch>, u64), String> {
    let mut upload = Upload {
        device,
        queue,
        limit: device.limits().max_buffer_size,
        bytes: 0,
    };
    let existing: HashMap<_, _> = previous
        .iter()
        .map(|b| (b.geometry.source.as_ptr(), &b.geometry))
        .collect();
    let mut batches = vec![];
    for g in groups(scene) {
        let geometry = match existing.get(&Arc::as_ptr(g.mesh)) {
            Some(&geometry) => geometry.clone(),
            None => upload.geometry(g.mesh)?,
        };
        batches.push(Batch {
            geometry,
            instances: upload.buffer("instances", &g.instances, BufferUsages::VERTEX)?,
            count: g.instances.len() as u32,
        });
    }
    Ok((batches, upload.bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use preview::{Body, InstanceId, PartId};

    #[test]
    fn borrow_streams_except_shared_face_seams() {
        let mut p = Packet::fixed();
        let s = Streams::new(&p);
        assert_eq!(s.lines.len(), 12);
        assert!(matches!(s.positions, Cow::Borrowed(_)));
        assert!(matches!(s.triangles, Cow::Borrowed(_)));
        drop(s);
        p.faces[0] = u32::MAX;
        p.edges = vec![[p.positions[0], p.positions[1]]];
        let s = Streams::new(&p);
        assert_eq!(s.positions.len(), p.positions.len() + 2);
        assert!(matches!(s.lines, Cow::Borrowed(_)));
        assert_eq!(*s.lines, p.edges);
        for (t, tri) in s.triangles.iter().enumerate() {
            for (j, &i) in tri.iter().enumerate() {
                let old = p.triangles[t][j] as usize;
                assert_eq!(s.positions[i as usize], p.positions[old]);
                assert_eq!(s.normals[i as usize], p.normals[old]);
                assert_eq!(s.faces[i as usize], p.faces[t]);
            }
        }
    }

    #[test]
    fn batch_visible_instances_by_allocation() {
        let mesh = Arc::new(Packet::fixed());
        let body = |i, mesh| Body {
            mesh,
            part: PartId(22),
            instance: InstanceId(i),
            color: [0., 0.1 * i as f32, 1.],
            visible: i != 3,
            translation: [i as f32 * 100., 0., 0.],
        };
        let scene = Scene::new(vec![
            body(1, mesh.clone()),
            body(2, Arc::new(Packet::fixed())),
            body(3, mesh.clone()),
            body(4, mesh),
        ])
        .unwrap();
        let batches = groups(&scene);
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].instances.len(), 2);
        let last = batches[0].instances[1];
        assert_eq!(last.translation, [400., 0., 0.]);
        assert_eq!(last.color, [0., 0.4, 1.]);
        assert_eq!(last.ids, [0, 22, 4]);
    }
}
