//! Retained exact assemblies and derived geometry.
use anyhow::{Result, ensure};
use cadrum::{DMat3, DVec3 as V, Solid, Tessellation};
use parameters::{Design, Diagnostic, Parameters, Rigid};
use preview::{Body, InstanceId, PartId, Scene};
use serde::Serialize;
use serde_json::{Value, json};
use std::{collections::HashSet, sync::Arc};

mod cache;
mod export;
pub use export::{ExportMark, prepared_plate, prepared_zip, prepared_zip_marked};
pub mod features;
pub mod interference;
mod packet;
pub use cache::BuildCache;
pub use packet::packet;

/// Preserve generator-specific paths and repairs through the fallible Build adapter.
#[derive(Debug)]
pub struct BuildFailure(pub Diagnostic);
impl std::fmt::Display for BuildFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.message)
    }
}
impl std::error::Error for BuildFailure {}

pub trait Build: Parameters {
    /// Resolve only when measuring a completed job, after manifest enrichment.
    /// Component builders have no independent manufacturing permission.
    const MANUFACTURING: Option<ManufacturingPolicy> = None;
    /// Build from checked inputs. Use `Job::generate` for untrusted designs:
    /// it enforces both schema limits and semantic rules before calling this.
    fn build(&self) -> Result<Assembly>;
    /// Opt in to reuse by obtaining definitions through [`BuildCache::part`].
    fn build_cached(&self, _cache: &mut BuildCache) -> Result<Assembly> {
        self.build()
    }
    /// Only a compiled builder can approve a complete prototype. Never
    /// infer eligibility from mutable manifest fields or a plan.
    fn prototype_parts(&self) -> Option<&'static [&'static str]> {
        None
    }
    const PREVIEW: Quality = Quality::Preview;
}

pub type ManufacturingPolicy = fn(&Job) -> Result<Manufacturing>;

/// Transient inputs in retained definition and occurrence order. Never read
/// from a plan. The builder chooses the resolver before the job is issued.
pub struct Manufacturing {
    pub definitions: Vec<Definition>,
    pub occurrences: Vec<Option<String>>,
    pub approved_group: Option<&'static [&'static str]>,
}

pub enum Definition {
    Reference,
    Standalone,
    Component { recipe: Value, restricted: bool },
}

impl Manufacturing {
    pub fn standalone(job: &Job) -> Result<Self> {
        let a = &job.assembly;
        Ok(Self {
            definitions: a
                .parts
                .iter()
                .map(|p| {
                    if p.reference {
                        Definition::Reference
                    } else {
                        Definition::Standalone
                    }
                })
                .collect(),
            occurrences: vec![None; a.instances.len()],
            approved_group: None,
        })
    }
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
    fn rigid(self) -> Rigid {
        Rigid::from_xyz(self.translation, self.rotation).expect("validated pose")
    }
    fn rotation(self) -> DMat3 {
        let r = self.rigid();
        DMat3::from_cols_array_2d(&V::AXES.map(|axis| r.vector(axis.to_array())))
    }
    pub fn point(self, p: V) -> V {
        self.rigid().point(p.to_array()).into()
    }
    pub fn apply(self, mut solid: Solid) -> Solid {
        // OCCT accepts axis-angle operations. Apply the same extrinsic
        // sequence as Rigid::from_xyz, retaining the original exact angles.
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
        Rigid::from_xyz(self.translation, self.rotation).is_some()
    }
}

#[derive(Clone)]
pub struct Part {
    triangle_limit: Option<usize>,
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
    /// Optional document digest for verified feature correspondence on
    /// this exact part. Never identifies an occurrence or a mesh.
    pub verified_source: Option<String>,
    key: Option<Arc<str>>,
}

impl std::ops::Deref for Part {
    type Target = PartGeometry;

    fn deref(&self) -> &Self::Target {
        &self.geometry
    }
}

impl Part {
    pub fn with_triangle_limit(mut self, n: usize) -> Self {
        self.triangle_limit = Some(n);
        self
    }
    pub fn mesh(&self, quality: Quality) -> Result<cadrum::Mesh> {
        let mesh = Solid::mesh([&self.solid], quality.tessellation())?;
        if let Some(max) = self.triangle_limit {
            ensure!(
                !mesh.indices.is_empty() && mesh.indices.len() / 3 <= max,
                "Expected 1–{max} triangles, got {}; simplify the solid",
                mesh.indices.len() / 3
            );
            if quality == Quality::Manufacturing {
                export::check_print_mesh(&mesh, self.solid.volume())?;
            }
        }
        Ok(mesh)
    }
    pub fn new(id: &str, name: &str, solid: Solid, color: [f32; 3]) -> Self {
        Self {
            triangle_limit: None,
            id: id.into(),
            name: name.into(),
            color,
            print: Pose::default(),
            reference: false,
            geometry: PartGeometry {
                solid,
                key: None,
                verified_source: None,
            },
        }
    }
    pub fn into_solid(self) -> Solid {
        self.geometry.solid
    }
    pub fn with_verified_source(mut self, source: String) -> Self {
        self.geometry.verified_source = Some(source);
        self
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
    // Keep exact volumes for this job only. Meshing changes triangulation,
    // but leaves the analytic solids used for validation and export intact.
    fn validate(&self) -> Result<Vec<f64>> {
        let mut ids = HashSet::new();
        let mut volumes = Vec::with_capacity(self.parts.len());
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
            let volume = p.solid.volume();
            ensure!(
                p.print.valid() && volume > 0. && self.instances.iter().any(|i| i.part == index),
                "Invalid or unplaced part {}",
                p.id
            );
            volumes.push(volume);
        }
        ensure!(
            self.instances
                .iter()
                .all(|i| i.part < self.parts.len() && i.pose.valid()),
            "Invalid placement"
        );
        Ok(volumes)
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
/// Validated input and the exact geometry it produced. Both remain readable
/// through `job.design` and `job.assembly` for the lifetime of the job.
pub struct Retained {
    pub design: Design,
    pub assembly: Assembly,
}

/// Never let a replacement recipe or solid inherit another build's permissions.
///
/// ```compile_fail,E0596
/// fn replace(job: &mut cad_kit::Job, recipe: serde_json::Value) {
///     job.design.parameters["definitions"][0]["component"] = recipe;
///     job.manifest["configuration"] = serde_json::json!(job.design);
/// }
/// ```
/// ```compile_fail,E0596
/// fn replace(job: &mut cad_kit::Job, mut part: cad_kit::Part) {
///     part.id.clone_from(&job.assembly.parts[0].id);
///     job.assembly.parts[0] = part;
/// }
/// ```
/// ```compile_fail,E0596
/// fn drop_occurrence(job: &mut cad_kit::Job) {
///     job.assembly.instances.pop();
/// }
/// ```
pub struct Job {
    retained: Retained,
    manufacturing: Option<ManufacturingPolicy>,
    prototype_parts: Option<&'static [&'static str]>,
    pub manifest: Value,
    pub report_key: Option<&'static str>,
    pub scene: Scene,
}
impl std::ops::Deref for Job {
    type Target = Retained;

    fn deref(&self) -> &Self::Target {
        &self.retained
    }
}
impl Job {
    pub fn manufacturing(&self) -> Result<Manufacturing> {
        let resolve = self
            .manufacturing
            .ok_or_else(|| anyhow::anyhow!("No manufacturing policy"))?;
        resolve(self)
    }

    pub fn prototype_parts(&self) -> Option<&'static [&'static str]> {
        self.prototype_parts
    }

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
            let volumes = assembly.validate()?;
            let built = now();
            let meshes = assembly
                .parts
                .iter()
                .map(|p| pending.mesh(p, quality))
                .collect::<Result<Vec<_>>>()?;
            let meshed = now();
            // Keep the worker's local coordinates for every occurrence.
            let packets = meshes
                .iter()
                .map(|mesh| packet(mesh, revision).map(Arc::new))
                .collect::<Result<Vec<_>>>()?;
            let t = quality.tessellation();
            let tessellation = Some(preview::Tessellation {
                linear: t.deflection_linear,
                angular: t.deflection_angular,
                relative_linear: t.relative_linear,
            });
            let mut bodies = Vec::new();
            for (index, &Instance { part, pose }) in assembly.instances.iter().enumerate() {
                bodies.push(Body {
                    mesh: packets[part].clone(),
                    tessellation,
                    rotation: pose.rotation().as_mat3().to_cols_array_2d(),
                    part: PartId(part as u32),
                    instance: InstanceId(index as u32),
                    translation: pose.translation.map(|v| v as f32),
                    visible: true,
                    color: assembly.parts[part].color,
                });
            }
            let scene = Scene::new(bodies).map_err(anyhow::Error::msg)?;
            let parts=assembly.parts.iter().zip(&meshes).zip(volumes).map(|((p,m),volume)|{
                let [lo,hi]=p.solid.bounding_box();
                json!({"id":p.id,"name":p.name,"reference":p.reference,"print":p.print,"color":p.color,
                    "bounds":[lo.to_array(),hi.to_array()],"volume_mm3":volume,"triangles":m.indices.len()/3})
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
                manufacturing: T::MANUFACTURING,
                prototype_parts: params.prototype_parts(),
                retained: Retained {
                    design: design.clone(),
                    assembly,
                },
                manifest,
                report_key: None,
                scene,
            })
        };
        run().map_err(|e| match e.downcast_ref::<BuildFailure>() {
            Some(f) => vec![f.0.clone()],
            None => vec![Diagnostic::error("", "geometry.build", format!("{e:#}"))],
        })
    }
}
