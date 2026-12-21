//! Compiled design catalog.
use parameters::{Design, Diagnostic, Spec};
pub mod assembly;
mod enclosure;
mod gauge;
pub mod project;
mod rack;
pub mod subrack;
mod washer;

struct Entry {
    spec: Spec,
    #[cfg(feature = "kernel")]
    generate: Generate,
}
#[cfg(feature = "kernel")]
type Generate = fn(
    &Design,
    u32,
    cad_kit::Quality,
    &dyn Fn() -> f64,
    &mut cad_kit::BuildCache,
) -> Result<cad_kit::Job, Vec<Diagnostic>>;

fn entry<T: Registered>() -> Entry {
    Entry {
        spec: Spec::of::<T>(),
        #[cfg(feature = "kernel")]
        generate: |d, r, q, t, cache| cad_kit::Job::generate_cached::<T>(d, r, q, t, cache),
    }
}
#[cfg(feature = "kernel")]
use cad_kit::Build as Registered;
#[cfg(not(feature = "kernel"))]
use parameters::Parameters as Registered;

fn entries() -> Vec<Entry> {
    vec![
        entry::<rack::Rack>(),
        entry::<enclosure::Enclosure>(),
        entry::<gauge::Gauge>(),
        entry::<washer::Washer>(),
        entry::<subrack::Subrack>(),
        entry::<assembly::v2::Document>(),
    ]
}
pub fn catalog() -> Vec<Spec> {
    entries().into_iter().map(|e| e.spec).collect()
}
fn lookup(design: &Design) -> Result<Entry, Vec<Diagnostic>> {
    // Keep v1's schema, validator and original configuration on CLI export.
    // Only the latest version appears in the catalog.
    if design.model == "assembly" && design.model_version == 1 {
        return Ok(entry::<assembly::Document>());
    }
    entries()
        .into_iter()
        .find(|e| e.spec.id == design.model)
        .ok_or_else(|| {
            vec![Diagnostic::error(
                "/model",
                "model.unknown",
                format!("Unknown model: {}", design.model),
            )]
        })
}
pub fn validate(design: &Design) -> Vec<Diagnostic> {
    match lookup(design) {
        Ok(e) => e.spec.validate(design),
        Err(issues) => issues,
    }
}
#[cfg(feature = "kernel")]
pub fn generate(
    design: &Design,
    revision: u32,
    quality: cad_kit::Quality,
    now: impl Fn() -> f64,
) -> Result<cad_kit::Job, Vec<Diagnostic>> {
    generate_cached(design, revision, quality, now, &mut Default::default())
}

/// One cache per execution context. A CLI invocation starts cold.
#[cfg(feature = "kernel")]
pub fn generate_cached(
    design: &Design,
    revision: u32,
    quality: cad_kit::Quality,
    now: impl Fn() -> f64,
    cache: &mut cad_kit::BuildCache,
) -> Result<cad_kit::Job, Vec<Diagnostic>> {
    let mut job = (lookup(design)?.generate)(design, revision, quality, &now, cache)?;
    let fork;
    let assembly = if design.model == "modular-subrack" {
        let layout = subrack::materialize(design)?;
        job.manifest["subrack"] = serde_json::json!(layout.report);
        job.manifest["bom_text"] = layout.report.text().into();
        if layout.report.coupon {
            // Only compiled, constant names may enter the geometry-only export.
            job.manifest["prototype_parts"] =
                serde_json::json!(["key", "slide", "rail-gauge", "head"]);
            job.manifest["formats"]
                .as_array_mut()
                .unwrap()
                .push("prototype".into());
        }
        fork = Design::new(&layout.document);
        &fork
    } else {
        design
    };
    if assembly.model == "assembly" {
        for (index, item) in job.manifest["instances"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .enumerate()
        {
            let source = &assembly.parameters["instances"][index];
            item["id"] = source["id"].clone();
            item["name"] = source["name"].clone();
        }
    }
    // Preserve the published M0 gauge benchmark metadata.
    if design.model == "nuc-gauge" {
        let part = job.manifest["parts"][0].clone();
        job.manifest["inputs"] = serde_json::json!({"model":design.parameters["device"],"gap_mm":design.parameters["clearance"]});
        job.manifest["volume_mm3"] = part["volume_mm3"].clone();
        let [lo, hi] = job.assembly.parts[0].solid.bounding_box();
        job.manifest["dimensions"] = serde_json::json!((hi - lo).to_array());
    }
    Ok(job)
}
