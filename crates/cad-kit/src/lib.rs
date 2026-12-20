//! Retained exact assemblies and derived geometry.
use anyhow::{Result, ensure};
use cadrum::{DQuat, DVec3 as V, Solid, Tessellation};
use parameters::{Design, Diagnostic, Parameters};
use preview::{Body, InstanceId, PartId, Scene};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

mod cache;
mod export;
pub mod features;
mod packet;
pub use cache::BuildCache;
pub use packet::packet;

pub trait Build: Parameters {
    /// Build from checked inputs. Use `Job::generate` for untrusted designs:
    /// it enforces both schema limits and semantic rules before calling this.
    fn build(&self) -> Result<Assembly>;
    /// Opt in to reuse by obtaining definitions through [`BuildCache::part`].
    fn build_cached(&self, _cache: &mut BuildCache) -> Result<Assembly> {
        self.build()
    }
    const PREVIEW: Quality = Quality::Preview;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Pose {
    pub translation: [f64; 3],
    /// Extrinsic XYZ angles, degrees. Applied before translation.
    pub rotation: [f64; 3],
}
impl Pose {
    pub fn at(x: f64, y: f64, z: f64) -> Self {
        Self {
            translation: [x, y, z],
            ..Self::default()
        }
    }
    fn rotation(self) -> DQuat {
        let [x, y, z] = self.rotation.map(f64::to_radians);
        DQuat::from_rotation_z(z) * DQuat::from_rotation_y(y) * DQuat::from_rotation_x(x)
    }
    pub fn point(self, p: V) -> V {
        self.rotation() * p + V::from(self.translation)
    }
    pub fn apply(self, mut solid: Solid) -> Solid {
        for (axis, degree) in [V::X, V::Y, V::Z].into_iter().zip(self.rotation) {
            if degree != 0. {
                solid = solid.rotate(V::ZERO, axis, degree.to_radians());
            }
        }
        if self.translation != [0.; 3] {
            solid = solid.translate(V::from(self.translation));
        }
        solid
    }
    fn valid(self) -> bool {
        self.rotation
            .into_iter()
            .chain(self.translation)
            .all(f64::is_finite)
    }
}

#[derive(Clone)]
pub struct Part {
    pub id: String,
    pub name: String,
    pub color: [f32; 3],
    pub print: Pose,
    pub reference: bool,
    geometry: PartGeometry,
}

/// Read-only access through `part.solid`. Replacing a solid while retaining
/// its old cache key could associate a mesh with the wrong exact geometry.
#[derive(Clone)]
pub struct PartGeometry {
    pub solid: Solid,
    key: Option<Arc<str>>,
}

impl std::ops::Deref for Part {
    type Target = PartGeometry;

    fn deref(&self) -> &Self::Target {
        &self.geometry
    }
}

impl Part {
    pub fn new(id: &str, name: &str, solid: Solid, color: [f32; 3]) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            color,
            print: Pose::default(),
            reference: false,
            geometry: PartGeometry { solid, key: None },
        }
    }
    pub fn into_solid(self) -> Solid {
        self.geometry.solid
    }
    pub fn print(mut self, pose: Pose) -> Self {
        self.print = pose;
        self
    }
    pub fn reference(mut self) -> Self {
        self.reference = true;
        self
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Instance {
    pub part: usize,
    pub pose: Pose,
}
#[derive(Default)]
pub struct Assembly {
    pub parts: Vec<Part>,
    pub instances: Vec<Instance>,
}
impl Assembly {
    pub fn add(&mut self, part: Part) -> usize {
        self.parts.push(part);
        self.parts.len() - 1
    }
    pub fn place(&mut self, part: usize, pose: Pose) {
        self.instances.push(Instance { part, pose });
    }
    pub fn single(part: Part) -> Self {
        let mut a = Self::default();
        let index = a.add(part);
        a.place(index, Pose::default());
        a
    }
    fn validate(&self) -> Result<()> {
        let mut ids = HashSet::new();
        ensure!(self.parts.iter().any(|p| !p.reference), "No printable part");
        for (index, p) in self.parts.iter().enumerate() {
            ensure!(
                !p.id.is_empty()
                    && p.id
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                    && ids.insert(&p.id),
                "Unsafe or duplicate part ID: {}",
                p.id
            );
            ensure!(
                p.print.valid()
                    && p.solid.volume() > 0.
                    && self.instances.iter().any(|i| i.part == index),
                "Invalid or unplaced part {}",
                p.id
            );
        }
        ensure!(
            self.instances
                .iter()
                .all(|i| i.part < self.parts.len() && i.pose.valid()),
            "Invalid placement"
        );
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Interactive,
    Preview,
    Manufacturing,
}
impl Quality {
    pub fn tessellation(self) -> Tessellation {
        let (deflection_linear, deflection_angular) = match self {
            Self::Interactive => (0.35, 0.65),
            Self::Preview => (0.1, 0.3),
            Self::Manufacturing => (0.025, 0.12),
        };
        Tessellation {
            deflection_linear,
            deflection_angular,
            relative_linear: false,
        }
    }
    fn settings(self) -> Value {
        let t = self.tessellation();
        json!({"quality":self,"linear_mm":t.deflection_linear,"angular_rad":t.deflection_angular})
    }
}
pub struct Job {
    pub design: Design,
    pub assembly: Assembly,
    pub manifest: Value,
    pub scene: Scene,
}
impl Job {
    /// Caller supplies a monotonic millisecond clock (including on wasm).
    pub fn generate<T: Build>(
        design: &Design,
        revision: u32,
        quality: Quality,
        now: impl Fn() -> f64,
    ) -> Result<Self, Vec<Diagnostic>> {
        Self::generate_cached::<T>(design, revision, quality, now, &mut BuildCache::default())
    }

    /// As [`Self::generate`], reusing definitions across successful jobs.
    pub fn generate_cached<T: Build>(
        design: &Design,
        revision: u32,
        quality: Quality,
        now: impl Fn() -> f64,
        cache: &mut BuildCache,
    ) -> Result<Self, Vec<Diagnostic>> {
        let quality = if quality == Quality::Preview {
            T::PREVIEW
        } else {
            quality
        };
        let start = now();
        let issues = parameters::Spec::of::<T>().validate(design);
        if issues.iter().any(|d| !d.warning) {
            return Err(issues);
        }
        let params = parameters::decode::<T>(&design.parameters).map_err(|d| vec![d])?;
        let validated = now();
        let mut run = || -> Result<Self> {
            let mut pending = cache.begin_job();
            let assembly = params.build_cached(&mut pending)?;
            assembly.validate()?;
            let built = now();
            let meshes = assembly
                .parts
                .iter()
                .map(|p| pending.mesh(p, quality))
                .collect::<Result<Vec<_>>>()?;
            let meshed = now();
            // Bake one packet per distinct orientation. All translated copies
            // share its vertices, BVH and GPU buffers on each canvas.
            let mut packets: HashMap<_, Arc<preview::Packet>> = HashMap::new();
            let mut bodies = Vec::new();
            for (index, &Instance { part, pose }) in assembly.instances.iter().enumerate() {
                let key = (part, pose.rotation.map(f64::to_bits));
                let mesh = match packets.entry(key) {
                    std::collections::hash_map::Entry::Occupied(e) => e.get().clone(),
                    std::collections::hash_map::Entry::Vacant(e) => {
                        let mesh = meshes[part].as_ref();
                        let packet = if pose.rotation == [0.; 3] {
                            packet(mesh, revision)?
                        } else {
                            let mut mesh = mesh.clone();
                            let q = pose.rotation();
                            for p in mesh
                                .vertices
                                .iter_mut()
                                .chain(&mut mesh.normals)
                                .chain(&mut mesh.edges)
                            {
                                *p = q * *p;
                            }
                            packet(&mesh, revision)?
                        };
                        e.insert(Arc::new(packet)).clone()
                    }
                };
                bodies.push(Body {
                    mesh,
                    part: PartId(part as u32),
                    instance: InstanceId(index as u32),
                    translation: pose.translation.map(|v| v as f32),
                    visible: true,
                    color: assembly.parts[part].color,
                });
            }
            let scene = Scene::new(bodies).map_err(anyhow::Error::msg)?;
            let parts=assembly.parts.iter().zip(&meshes).map(|(p,m)|{
                let [lo,hi]=p.solid.bounding_box();
                json!({"id":p.id,"name":p.name,"reference":p.reference,"print":p.print,"color":p.color,
                    "bounds":[lo.to_array(),hi.to_array()],"volume_mm3":p.solid.volume(),"triangles":m.indices.len()/3})
            }).collect::<Vec<_>>();
            let mut manifest = json!({
                "configuration":design,"diagnostics":issues,"parts":parts,"instances":assembly.instances,
                "cache":pending.stats(),
                "units":"mm","angles":"XYZ degrees","revision":revision,"bounds":scene.bounds(),
                "versions":{"generator":env!("CARGO_PKG_VERSION"),"cadrum":"0.9.3","OCCT":"8.0.2 rev0"},
                "tessellation":quality.settings(),"manufacturing":Quality::Manufacturing.settings(),
                "formats":["step","stl","glb","3mf","json","manifest","zip"],
                "triangles":scene.bodies().iter().map(|b|b.mesh.triangles.len()).sum::<usize>()
            });
            *cache = pending;
            let end = now();
            manifest["timings_ms"] = json!({"validation":validated-start,"solid":built-validated,"mesh":meshed-built,"packet":end-meshed,"total":end-start});
            Ok(Self {
                design: design.clone(),
                assembly,
                manifest,
                scene,
            })
        };
        run().map_err(|e| vec![Diagnostic::error("", "geometry.build", format!("{e:#}"))])
    }
}
