use crate::{Camera, Packet};
use bincode::Options;
use bvh::{
    aabb::{Aabb, Bounded},
    bounding_hierarchy::{BHShape, BoundingHierarchy},
    flat_bvh::{FlatBvh, FlatNode},
};
use glam::{DVec3, Vec3};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FaceId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PartId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct InstanceId(pub u32);

/// Triangle is the original packet index. Position and ray distance are in world mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub revision: u32,
    pub face: FaceId,
    pub part: PartId,
    pub instance: InstanceId,
    pub triangle: u32,
    pub position: [f32; 3],
    pub distance: f32,
}

/// One translated instance of one part. Scene identity supersedes legacy Packet::parts.
#[derive(Clone, Debug)]
pub struct Body {
    pub mesh: Arc<Packet>,
    pub instance: InstanceId,
    pub part: PartId,
    pub translation: [f32; 3],
    pub visible: bool,
    pub color: [f32; 3],
}

pub struct Scene {
    bodies: Vec<Body>,
    bounds: [[f32; 3]; 2],
    instances: Index,
    meshes: Vec<Index>,
    mesh_ids: Vec<usize>,
}

#[derive(Serialize, Deserialize)]
struct WireBody {
    mesh: u32,
    instance: InstanceId,
    part: PartId,
    translation: [f32; 3],
    visible: bool,
    color: [f32; 3],
}

const SCENE_V1: &[u8] = b"CADSC\x01";

impl Scene {
    /// Store each distinct mesh once. Acceleration is rebuilt locally on decode.
    pub fn encode(&self) -> Vec<u8> {
        let mut packets = Vec::with_capacity(self.meshes.len());
        let mut instances = Vec::with_capacity(self.bodies.len());
        for (b, &mesh) in self.bodies.iter().zip(&self.mesh_ids) {
            if mesh == packets.len() {
                packets.push(b.mesh.as_ref());
            }
            instances.push(WireBody {
                mesh: mesh as u32,
                instance: b.instance,
                part: b.part,
                translation: b.translation,
                visible: b.visible,
                color: b.color,
            });
        }
        crate::encode_tagged(SCENE_V1, &(packets, instances))
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let payload = bytes
            .strip_prefix(SCENE_V1)
            .ok_or("missing or unsupported scene schema version")?;
        let (packets, instances): (Vec<Packet>, Vec<WireBody>) = crate::wire_options(payload)
            .deserialize(payload)
            .map_err(|e| e.to_string())?;
        let meshes: Vec<_> = packets.into_iter().map(Arc::new).collect();
        let mut bodies = Vec::with_capacity(instances.len());
        for b in instances {
            let mesh = meshes
                .get(b.mesh as usize)
                .ok_or("invalid mesh reference")?;
            bodies.push(Body {
                mesh: mesh.clone(),
                instance: b.instance,
                part: b.part,
                translation: b.translation,
                visible: b.visible,
                color: b.color,
            });
        }
        let scene = Self::new(bodies)?;
        if scene.meshes.len() != meshes.len() {
            return Err("unreferenced mesh".into());
        }
        Ok(scene)
    }

    /// Convenience for a validated packet. Use `new` for fallible construction.
    pub fn single(packet: Packet) -> Self {
        Self::new(vec![Body {
            mesh: Arc::new(packet),
            instance: InstanceId(0),
            part: PartId(0),
            translation: [0.; 3],
            visible: true,
            color: [0.19, 0.78, 0.85],
        }])
        .expect("Scene::single requires a valid packet")
    }

    pub fn new(bodies: Vec<Body>) -> Result<Self, String> {
        let mut ids = HashSet::new();
        let mut shared = HashMap::new();
        let mut mesh_ids = Vec::new();
        let mut meshes = Vec::new();
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = -lo;
        let (mut all_lo, mut all_hi) = (lo, hi);
        let mut boxes = Vec::new();
        if bodies.len() > u32::MAX as usize / 3 {
            return Err("too many instances".into());
        }
        for body in &bodies {
            if !ids.insert(body.instance) {
                return Err("duplicate instance ID".into());
            }
            let shift = Vec3::from(body.translation);
            if !shift.is_finite() || body.color.iter().any(|v| !(0. ..=1.).contains(v)) {
                return Err("invalid instance translation or RGB".into());
            }
            let id = match shared.entry(Arc::as_ptr(&body.mesh)) {
                std::collections::hash_map::Entry::Occupied(e) => *e.get(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    body.mesh.validate()?;
                    let id = meshes.len();
                    meshes.push(Index::mesh(&body.mesh));
                    e.insert(id);
                    id
                }
            };
            mesh_ids.push(id);
            let [a, b] = body.mesh.bounds.map(|p| Vec3::from(p) + shift);
            if !a.is_finite()
                || !b.is_finite()
                || (0..3).any(|axis| {
                    a[axis] == b[axis] && body.mesh.bounds[0][axis] != body.mesh.bounds[1][axis]
                })
            {
                return Err("invalid transformed bounds".into());
            }
            all_lo = all_lo.min(a);
            all_hi = all_hi.max(b);
            boxes.push(Leaf::new(a, b));
            if body.visible {
                lo = lo.min(a);
                hi = hi.max(b);
            }
        }
        if boxes.is_empty() || !lo.is_finite() {
            lo = Vec3::splat(-0.5);
            hi = -lo;
        }
        if !boxes.is_empty() && !crate::valid_extent(all_lo, all_hi, boxes.len()) {
            return Err("invalid scene extent".into());
        }
        Ok(Self {
            bodies,
            bounds: [lo.into(), hi.into()],
            instances: Index::build(boxes),
            meshes,
            mesh_ids,
        })
    }

    pub fn bodies(&self) -> &[Body] {
        &self.bodies
    }
    pub fn bounds(&self) -> [[f32; 3]; 2] {
        self.bounds
    }

    /// Retained flat node and per-instance index buffers; excludes input and build scratch.
    pub fn index_bytes(&self) -> usize {
        self.instances.bytes()
            + self.meshes.iter().map(Index::bytes).sum::<usize>()
            + self.mesh_ids.capacity() * size_of::<usize>()
            + self.meshes.capacity() * size_of::<Index>()
    }

    /// Normalized canvas coordinates, origin at the top left.
    pub fn pick(&self, camera: &Camera, x: f32, y: f32) -> Option<Hit> {
        self.trace(camera, x, y, true)
    }
    /// Exhaustive reference path for measuring broad-phase accuracy and cost.
    pub fn pick_linear(&self, camera: &Camera, x: f32, y: f32) -> Option<Hit> {
        self.trace(camera, x, y, false)
    }
    fn trace(&self, camera: &Camera, x: f32, y: f32, indexed: bool) -> Option<Hit> {
        let (origin, dir) = camera.ray(x, y)?;
        let world = Ray {
            o: origin.as_dvec3(),
            d: dir.as_dvec3().normalize(),
        };
        let depth_scale = world.d.dot(camera.dir.as_dvec3());
        let mut best = (f64::INFINITY, usize::MAX, usize::MAX);
        let visit_body = |i: usize| {
            let body = &self.bodies[i];
            if !body.visible {
                return;
            }
            let mesh = &body.mesh;
            let local = Ray {
                o: world.o - Vec3::from(body.translation).as_dvec3(),
                ..world
            };
            let mut visit_triangle = |j: usize| {
                let Some(t) = local.intersect(mesh.vertices(mesh.triangles[j])) else {
                    return;
                };
                let depth = t * depth_scale;
                if depth >= camera.near as f64 && depth <= camera.far as f64 && (t, i, j) < best {
                    best = (t, i, j);
                }
            };
            if indexed {
                self.meshes[self.mesh_ids[i]].visit(local, |k| {
                    let start = k * GROUP;
                    (start..(start + GROUP).min(mesh.triangles.len()))
                        .for_each(&mut visit_triangle);
                });
            } else {
                (0..mesh.triangles.len()).for_each(visit_triangle);
            }
        };
        if indexed {
            self.instances.visit(world, visit_body);
        } else {
            (0..self.bodies.len()).for_each(visit_body);
        }
        let (distance, i, j) = best;
        let body = self.bodies.get(i)?;
        Some(Hit {
            revision: body.mesh.revision,
            face: FaceId(body.mesh.faces[j]),
            part: body.part,
            instance: body.instance,
            triangle: j as u32,
            distance: distance as f32,
            position: (world.o + world.d * distance).as_vec3().into(),
        })
    }
}

// Keep input order and amortize build cost over short runs of adjacent triangles.
const GROUP: usize = 8;
struct Leaf {
    bounds: Aabb<f32, 3>,
    node: usize,
}
impl Leaf {
    fn new(lo: Vec3, hi: Vec3) -> Self {
        Self {
            bounds: Aabb::with_bounds(lo.to_array().into(), hi.to_array().into()),
            node: 0,
        }
    }
}
impl Bounded<f32, 3> for Leaf {
    fn aabb(&self) -> Aabb<f32, 3> {
        self.bounds
    }
}
impl BHShape<f32, 3> for Leaf {
    fn set_bh_node_index(&mut self, index: usize) {
        self.node = index
    }
    fn bh_node_index(&self) -> usize {
        self.node
    }
}

struct Index(FlatBvh<f32, 3>);
impl Index {
    fn mesh(m: &Packet) -> Self {
        Self::build(
            m.triangles
                .chunks(GROUP)
                .map(|group| {
                    let mut lo = Vec3::splat(f32::INFINITY);
                    let mut hi = -lo;
                    for v in group.iter().flat_map(|&t| m.vertices(t)) {
                        lo = lo.min(v);
                        hi = hi.max(v);
                    }
                    Leaf::new(lo, hi)
                })
                .collect(),
        )
    }
    fn build(mut leaves: Vec<Leaf>) -> Self {
        let mut tree = FlatBvh::build(&mut leaves);
        tree.shrink_to_fit();
        Self(tree)
    }
    fn bytes(&self) -> usize {
        self.0.capacity() * size_of::<FlatNode<f32, 3>>()
    }
    fn visit(&self, ray: Ray, mut f: impl FnMut(usize)) {
        // Flat branches guard every leaf except a singleton root.
        let mut i = 0;
        while let Some(node) = self.0.get(i) {
            i = node.exit_index as usize;
            if node.is_leaf() {
                f(node.shape_index as usize);
            } else if ray.overlaps(&node.aabb) {
                i = node.entry_index as usize;
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Ray {
    o: DVec3,
    d: DVec3,
}
impl Packet {
    /// M0 exhaustive ray query, returning only the face key.
    pub fn pick(&self, o: [f32; 3], d: [f32; 3]) -> Option<u32> {
        let ray = Ray {
            o: Vec3::from(o).as_dvec3(),
            d: Vec3::from(d).as_dvec3(),
        };
        self.triangles
            .iter()
            .zip(&self.faces)
            .filter_map(|(&triangle, &face)| {
                let t = ray.intersect(self.vertices(triangle))?;
                (t >= 0. && t.is_finite()).then_some((t, face))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, face)| face)
    }
}
impl Ray {
    // Include parallel rays lying on a slab. The upstream ray treats these as misses.
    fn overlaps(self, aabb: &Aabb<f32, 3>) -> bool {
        let mut near = 0f64;
        let mut far = f64::INFINITY;
        for axis in 0..3 {
            let lo = aabb.min[axis].next_down() as f64 - self.o[axis];
            let hi = aabb.max[axis].next_up() as f64 - self.o[axis];
            let d = self.d[axis];
            if d == 0. {
                if lo > 0. || hi < 0. {
                    return false;
                }
                continue;
            }
            let (a, b) = (lo / d, hi / d);
            near = near.max(a.min(b));
            far = far.min(a.max(b));
            if near > far {
                return false;
            }
        }
        true
    }
    fn intersect(self, vertices: [Vec3; 3]) -> Option<f64> {
        let [a, b, c] = vertices.map(|v| v.as_dvec3());
        let e = b - a;
        let f = c - a;
        let h = self.d.cross(f);
        let det = e.dot(h);
        if det == 0. {
            return None;
        }
        let s = self.o - a;
        let u = s.dot(h) / det;
        if !(0. ..=1.).contains(&u) {
            return None;
        }
        let q = s.cross(e);
        let v = self.d.dot(q) / det;
        (v >= 0. && u + v <= 1.).then(|| f.dot(q) / det)
    }
}
