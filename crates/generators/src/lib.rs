//! Compiled design catalog.
use parameters::{Design, Diagnostic, Spec};
mod enclosure;
mod gauge;
mod rack;
mod washer;

struct Entry {
    spec: Spec,
    #[cfg(feature = "kernel")]
    generate: Generate,
}
#[cfg(feature = "kernel")]
type Generate =
    fn(&Design, u32, cad_kit::Quality, &dyn Fn() -> f64) -> Result<cad_kit::Job, Vec<Diagnostic>>;

fn entry<T: Registered>() -> Entry {
    Entry {
        spec: Spec::of::<T>(),
        #[cfg(feature = "kernel")]
        generate: |d, r, q, t| cad_kit::Job::generate::<T>(d, r, q, t),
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
    ]
}
pub fn catalog() -> Vec<Spec> {
    entries().into_iter().map(|e| e.spec).collect()
}
fn lookup(design: &Design) -> Result<Entry, Vec<Diagnostic>> {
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
    let mut job = (lookup(design)?.generate)(design, revision, quality, &now)?;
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
