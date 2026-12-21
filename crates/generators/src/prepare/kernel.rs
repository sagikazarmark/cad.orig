//! Adapter for the retained job. Never use a preview mesh as a printability check.
use super::*;
use anyhow::{Context, Result, ensure};
use cad_kit::{Job, Quality};
use cadrum::{DVec3, Mesh, Solid};
use sha2::{Digest, Sha256};

/// Private worker requests ride the existing ticketed binary transfer.
pub fn transfer(job: &Job, ext: &str, payload: Option<&str>) -> Result<Vec<u8>> {
    match ext {
        "stock" => Ok(serde_json::to_vec(&Material::from_job(job)?.stock)?),
        "plate" | "plates" => {
            let (plan, plate): (Plan, Option<u32>) =
                serde_json::from_str(payload.context("Missing plan")?)?;
            ensure!(
                (ext == "plate") == plate.is_some(),
                "Specify one plate or all"
            );
            Material::from_job(job)?.export(job, &plan, plate)
        }
        _ => job.export(ext, payload),
    }
}

fn digest(data: impl Serialize) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(&data).unwrap()))
}
pub struct Material {
    pub stock: Stock,
    meshes: Vec<Option<Mesh>>,
}
impl Material {
    pub fn from_job(job: &Job) -> Result<Self> {
        let a = &job.assembly;
        let source = digest(&job.design);
        let coupon = job.manifest["prototype_parts"].is_array();
        if coupon {
            let ids = a.parts.iter().map(|p| p.id.as_str()).collect::<Vec<_>>();
            ensure!(
                job.manifest["prototype_parts"] == serde_json::json!(ids)
                    && a.instances.len() == ids.len()
                    && a.instances.iter().enumerate().all(|(i, c)| i == c.part),
                "Invalid coupon"
            );
        }
        let fork = if crate::supports_materialize(&job.design.model) {
            Some(parameters::Design::new(
                &crate::materialize(&job.design)
                    .map_err(|_| anyhow::anyhow!("Invalid layout"))?
                    .document,
            ))
        } else {
            None
        };
        let design = fork.as_ref().unwrap_or(&job.design);
        let definitions = design.parameters["definitions"].as_array();
        let mut meshes = Vec::new();
        let mut templates = Vec::new();
        for part in &a.parts {
            if part.reference {
                meshes.push(None);
                templates.push(None);
                continue;
            }
            let mesh = Solid::mesh([&part.solid], Quality::Manufacturing.tessellation())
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
            let recipe = definitions
                .and_then(|ds| ds.iter().find(|d| d["id"] == part.id))
                .map(|d| &d["component"]);
            let restricted = !coupon
                && (job.design.model == "modular-subrack"
                    || recipe.is_some_and(|r| r["model"] == "subrack-part"));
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
        for (i, c) in a.instances.iter().enumerate() {
            let Some(mut item) = templates[c.part].clone() else {
                continue;
            };
            counts[c.part] += 1;
            item.instance = i;
            item.occurrence = job.manifest["instances"][i]["id"].as_str().map_or_else(
                || format!("{}:{}", item.definition, counts[c.part]),
                str::to_owned,
            );
            ensure!(
                ids.insert(item.occurrence.clone()),
                "Duplicate printable occurrence"
            );
            parts.push(item);
        }
        ensure!(
            (1..=LIMIT).contains(&parts.len()),
            "Unsupported print quantity"
        );
        Ok(Self {
            stock: Stock {
                source,
                parts,
                coupon,
            },
            meshes,
        })
    }
    pub fn export(&self, job: &Job, plan: &Plan, only: Option<u32>) -> Result<Vec<u8>> {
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
                let mesh = self.meshes[job.assembly.instances[part.instance].part]
                    .as_ref()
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
        cad_kit::prepared_zip(&files)
    }
}
