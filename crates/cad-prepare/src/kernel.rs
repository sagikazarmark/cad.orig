//! Manufacturing from retained solids and a trusted, non-serialized policy.
//! Never use a preview mesh as a printability check.
use super::*;
use anyhow::{Context, Result, ensure};
use cad_kit::{Definition, Job, Quality};
use cadrum::{DVec3, Mesh};
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

fn digest(data: impl Serialize) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(&data).unwrap()))
}
pub struct Material<'job> {
    job: &'job Job,
    stock: Stock,
    meshes: Vec<Option<Mesh>>,
}
impl<'job> Material<'job> {
    /// Planning can modify a copy; exports always check the measured stock.
    ///
    /// ```compile_fail,E0596
    /// fn override_restriction(material: &mut cad_prepare::kernel::Material<'_>) {
    ///     material.stock().parts[0].restricted = false;
    /// }
    /// ```
    pub fn stock(&self) -> &Stock {
        &self.stock
    }

    /// A caller cannot supply edited recipes or clear a restriction.
    ///
    /// ```compile_fail,E0061
    /// fn grant(job: &cad_kit::Job) {
    ///     let mut policy = job.manufacturing().unwrap();
    ///     policy.definitions[0] = cad_kit::Definition::Standalone;
    ///     cad_prepare::kernel::Material::measure(job, policy).unwrap();
    /// }
    /// ```
    pub fn measure(job: &'job Job) -> Result<Self> {
        let a = &job.assembly;
        let inputs = job.manufacturing()?;
        let parts = job.manifest["parts"].as_array().context("Missing parts")?;
        let instances = job.manifest["instances"]
            .as_array()
            .context("Missing instances")?;
        ensure!(
            job.manifest["configuration"] == json!(job.design)
                && parts.len() == a.parts.len()
                && instances.len() == a.instances.len(),
            "Inconsistent source"
        );
        let source = digest(&job.design);
        ensure!(
            inputs.definitions.len() == a.parts.len()
                && inputs.occurrences.len() == a.instances.len(),
            "Incomplete manufacturing policy"
        );
        ensure!(
            inputs.approved_group == job.prototype_parts()
                && job.manifest.get("prototype_parts")
                    == inputs.approved_group.map(|ids| json!(ids)).as_ref(),
            "Invalid coupon"
        );
        if let Some(ids) = inputs.approved_group {
            ensure!(
                a.parts
                    .iter()
                    .map(|p| p.id.as_str())
                    .eq(ids.iter().copied())
                    && a.instances.len() == ids.len()
                    && inputs.definitions.iter().all(|d| matches!(
                        d,
                        Definition::Component {
                            restricted: false,
                            ..
                        }
                    ))
                    && a.instances.iter().enumerate().all(|(i, c)| i == c.part),
                "Invalid coupon"
            );
        }
        let mut meshes = Vec::new();
        let mut templates = Vec::new();
        for ((part, definition), retained) in a.parts.iter().zip(inputs.definitions).zip(parts) {
            ensure!(
                retained["id"] == part.id
                    && retained["reference"] == part.reference
                    && part.reference == matches!(definition, Definition::Reference),
                "Inconsistent manufacturing reference"
            );
            let (recipe, restricted) = match definition {
                Definition::Reference => {
                    meshes.push(None);
                    templates.push(None);
                    continue;
                }
                Definition::Standalone => (None, false),
                Definition::Component { recipe, restricted } => (Some(recipe), restricted),
            };
            let mesh = part
                .mesh(Quality::Manufacturing)
                .context("Manufacturing mesh")?;
            let mut low = DVec3::splat(f64::INFINITY);
            let mut high = -low;
            let mut vertices = BTreeSet::new();
            let basis = DVec3::AXES.map(|axis| {
                (part.print.point(axis) - DVec3::from(part.print.translation)).to_array()
            });
            for &v in &mesh.vertices {
                let p = part.print.point(v) - DVec3::from(part.print.translation);
                ensure!(
                    p.is_finite() && p.abs().max_element() < 100_000.,
                    "Invalid manufacturing vertex"
                );
                low = low.min(p);
                high = high.max(p);
                vertices.insert(p.to_array().map(|v| (v * 1e5).round() as i64));
            }
            let size = (high - low).to_array().map(|v| (v * 1000.).ceil() as i64);
            ensure!(size.iter().all(|&d| d > 0), "Empty manufacturing geometry");
            let geometry = digest(("print-v1", recipe, vertices, size, part.print));
            templates.push(Some(Part {
                definition: part.id.clone(),
                occurrence: String::new(),
                geometry,
                instance: 0,
                low: low.to_array(),
                high: high.to_array(),
                basis,
                size,
                restricted,
            }));
            meshes.push(Some(mesh));
        }
        let mut parts = vec![];
        let mut ids = BTreeSet::new();
        let mut counts = vec![0; templates.len()];
        for (i, (c, occurrence)) in a.instances.iter().zip(inputs.occurrences).enumerate() {
            ensure!(
                instances[i]["part"] == c.part
                    && instances[i].get("id") == occurrence.as_ref().map(|id| json!(id)).as_ref(),
                "Inconsistent occurrence"
            );
            let template = templates.get(c.part).context("Missing definition")?;
            counts[c.part] += 1;
            let Some(mut item) = template.clone() else {
                continue;
            };
            item.instance = i;
            item.occurrence =
                occurrence.unwrap_or_else(|| format!("{}:{}", item.definition, counts[c.part]));
            ensure!(
                !item.occurrence.is_empty() && ids.insert(item.occurrence.clone()),
                "Duplicate printable occurrence"
            );
            parts.push(item);
        }
        ensure!(counts.into_iter().all(|n| n > 0), "Unplaced definition");
        ensure!(
            (1..=LIMIT).contains(&parts.len()),
            "Unsupported print quantity"
        );
        Ok(Self {
            job,
            stock: Stock {
                source,
                parts,
                coupon: inputs.approved_group.is_some(),
            },
            meshes,
        })
    }
    pub fn export(&self, job: &Job, plan: &Plan, only: Option<u32>) -> Result<Vec<u8>> {
        self.export_marked(job, plan, only, cad_kit::ExportMark::None)
    }

    pub fn export_marked(
        &self,
        job: &Job,
        plan: &Plan,
        only: Option<u32>,
        mark: cad_kit::ExportMark,
    ) -> Result<Vec<u8>> {
        ensure!(std::ptr::eq(job, self.job), "Different manufacturing job");
        let errors = plan.errors(&self.stock, only);
        ensure!(errors.is_empty(), "{}", errors.join("; "));
        let mut files = vec![];
        for &plate in &plan.plates {
            if only.is_some_and(|p| p != plate) {
                continue;
            }
            let mut objects = vec![];
            for c in plan.copies.iter().filter(|c| c.plate == Some(plate)) {
                let part = self.stock.part(c).context("Missing copy")?;
                let instance = job
                    .assembly
                    .instances
                    .get(part.instance)
                    .context("Missing instance")?;
                let mesh = self
                    .meshes
                    .get(instance.part)
                    .and_then(Option::as_ref)
                    .context("Missing mesh")?;
                let m = part.matrix(c);
                let mut min = [f64::INFINITY; 3];
                let mut max = [f64::NEG_INFINITY; 3];
                for v in &mesh.vertices {
                    for j in 0..3 {
                        let t = v.x * m[j] + v.y * m[j + 3] + v.z * m[j + 6] + m[j + 9];
                        ensure!(t.is_finite(), "Invalid placement");
                        min[j] = min[j].min(t);
                        max[j] = max[j].max(t);
                    }
                }
                let [w, h] = part.extent(c.turn);
                for (j, (lower, size)) in [(c.xy[0], w), (c.xy[1], h), (0, part.size[2])]
                    .into_iter()
                    .enumerate()
                {
                    ensure!(
                        (min[j] - mm(lower)).abs() < 1e-8 && max[j] <= mm(lower + size) + 1e-8,
                        "Manufacturing bounds changed"
                    );
                }
                objects.push((mesh, m));
            }
            if objects.is_empty() {
                continue;
            }
            let data = cad_kit::prepared_plate(&objects)?;
            if only.is_some() {
                return Ok(data);
            }
            files.push((plate, data));
        }
        cad_kit::prepared_zip_marked(&files, mark)
    }
}
