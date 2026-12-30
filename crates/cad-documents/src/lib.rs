//! Compiled design catalog.
use generators::{Expansion, enclosure, gauge, gridfinity, rack, subrack, washer};
pub mod fit;

/// Both applications use the same nominal fit test as the section drawing.
pub fn hardware_conflict(design: &parameters::Design, size: [f64; 3]) -> Option<&'static str> {
    if design.model != "enclosure" {
        return None;
    }
    parameters::decode::<enclosure::Enclosure>(&design.parameters)
        .ok()?
        .obstruction(size)
}
use parameters::{Design, Diagnostic, Spec};
pub mod assembly;
pub mod editing;
#[cfg(test)]
mod gridfinity_tests;
#[cfg(feature = "kernel")]
pub mod manufacturing;
pub mod project;
pub mod solid_inputs;
#[cfg(all(test, feature = "kernel"))]
mod subrack_tests;

struct Entry {
    spec: Spec,
    family: &'static str,
    expand: Option<Expand>,
    ordered: Option<(&'static str, &'static str)>,
    #[cfg(feature = "kernel")]
    generate: Generate,
}
type Expand = fn(&Design) -> Result<Expansion, Vec<Diagnostic>>;

impl Entry {
    fn family(mut self, name: &'static str) -> Self {
        self.family = name;
        self
    }
    fn ordered(mut self, field: &'static str, order: &'static str) -> Self {
        self.ordered = Some((field, order));
        self
    }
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
        family: "Parts",
        ordered: None,
        expand: None,
        #[cfg(feature = "kernel")]
        generate: |d, r, q, t, cache| cad_kit::Job::generate_cached::<T>(d, r, q, t, cache),
    }
}
#[cfg(feature = "kernel")]
use cad_kit::Build as Registered;
#[cfg(not(feature = "kernel"))]
use parameters::Parameters as Registered;

fn layout<T: Registered + generators::LayoutRecipe>() -> Entry {
    let mut entry = entry::<T>();
    entry.expand = Some(|design| {
        parameters::decode::<T>(&design.parameters)
            .map_err(|d| vec![d])?
            .expand()
    });
    #[cfg(feature = "kernel")]
    {
        entry.generate = |d, r, q, t, cache| {
            cad_kit::Job::generate_cached::<manufacturing::Layout<T>>(d, r, q, t, cache)
        };
    }
    entry
}

fn entries() -> Vec<Entry> {
    vec![
        entry::<rack::Rack>(),
        entry::<enclosure::Enclosure>(),
        entry::<gauge::Gauge>(),
        entry::<washer::Washer>(),
        entry::<cad_solid::Document>().ordered("history", "history_order"),
        layout::<subrack::Subrack>()
            .family("Rack")
            .ordered("bays", "bay_order"),
        entry::<assembly::v2::Document>().family("Assembly"),
        entry::<gridfinity::Bin>().family("Gridfinity"),
        entry::<gridfinity::Baseplate>().family("Gridfinity"),
        layout::<gridfinity::Layout>()
            .family("Gridfinity")
            .ordered("bins", "bin_order"),
    ]
}
static REGISTRY: std::sync::LazyLock<Vec<Entry>> = std::sync::LazyLock::new(entries);

fn registered(id: &str) -> Option<&'static Entry> {
    REGISTRY.iter().find(|e| e.spec.id == id)
}
pub fn family(id: &str) -> Option<&'static str> {
    registered(id).map(|e| e.family)
}
pub fn families() -> Vec<&'static str> {
    let mut names: Vec<_> = REGISTRY.iter().map(|e| e.family).collect();
    names.sort_unstable();
    names.dedup();
    names
}
pub fn supports_materialize(id: &str) -> bool {
    registered(id).is_some_and(|e| e.expand.is_some())
}
pub fn materialize(design: &Design) -> Result<Expansion<assembly::Catalog>, Vec<Diagnostic>> {
    let e = lookup(design)?;
    let expand = e.expand.ok_or_else(|| {
        vec![Diagnostic::error(
            "/model",
            "model.layout",
            "Choose a layout generator.",
        )]
    })?;
    let issues = e.spec.validate(design);
    if issues.iter().any(|d| !d.warning) {
        return Err(issues);
    }
    let Expansion {
        document,
        report,
        text,
        key,
        prototype,
    } = expand(design)?;
    let document = assembly::v2::Document::new(document.definitions, document.instances);
    document.resolve()?;
    Ok(Expansion {
        document,
        report,
        text,
        key,
        prototype,
    })
}
pub fn catalog() -> Vec<Spec> {
    REGISTRY.iter().map(|e| e.spec.clone()).collect()
}
fn lookup(design: &Design) -> Result<&'static Entry, Vec<Diagnostic>> {
    // Keep v1's schema, validator and original configuration on CLI export.
    // Only the latest version appears in the catalog.
    if design.model == "assembly" && design.model_version == 1 {
        static V1: std::sync::LazyLock<Entry> =
            std::sync::LazyLock::new(entry::<assembly::Document>);
        return Ok(&V1);
    }
    registered(&design.model).ok_or_else(|| {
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
/// At catalog entry points, report errors in the supplied model before
/// telling the caller that a valid design belongs to a different editor.
pub fn open_solid(design: &Design) -> Result<cad_solid::Document, Diagnostic> {
    use parameters::Parameters;
    if design.model != cad_solid::Document::ID
        && let Some(issue) = validate(design).into_iter().find(|i| !i.warning)
    {
        return Err(issue);
    }
    cad_solid::Document::open(design)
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
    if design.model == "solid-part"
        && let [part] = job.assembly.parts.as_slice()
        && let Some(source) = part.verified_source.clone()
    {
        job.manifest["selection_source"] = source.into();
    }
    let fork;
    let assembly = if supports_materialize(&design.model) {
        let layout = materialize(design)?;
        job.report_key = Some(layout.key);
        job.manifest[layout.key] = layout.report;
        job.manifest["bom_text"] = layout.text.into();
        if let Some(ids) = layout.prototype {
            // Only compiled, constant names may enter the geometry-only export.
            job.manifest["prototype_parts"] = serde_json::json!(ids);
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

#[test]
fn rejected_layout_envelopes_never_expand() {
    for spec in catalog().into_iter().filter(|s| supports_materialize(s.id)) {
        for (field, code) in [
            ("model", "model.unknown"),
            ("format_version", "format.version"),
            ("model_version", "model.version"),
        ] {
            let mut design = spec.defaults.clone();
            match field {
                "model" => design.model = "not-registered".into(),
                "format_version" => design.format_version = 999,
                _ => design.model_version = 999,
            }
            let errors = materialize(&design).err().unwrap();
            assert_eq!(errors, validate(&design));
            assert_eq!(errors[0].path, format!("/{field}"));
            assert_eq!(errors[0].code, code);
        }
    }
}

#[test]
fn registry_contract() {
    let mut ids = std::collections::BTreeSet::new();
    for spec in catalog() {
        assert!(ids.insert(spec.id) && !family(spec.id).unwrap().is_empty());
        for d in std::iter::once(&spec.defaults).chain(spec.presets.iter().map(|p| &p.1)) {
            assert_eq!(spec.id, d.model);
            assert!(validate(d).iter().all(|i| i.warning), "{d:?}");
            assert_eq!(materialize(d).is_ok(), supports_materialize(spec.id));
            let mut future = d.clone();
            future.model_version += 1;
            assert!(materialize(&future).is_err());
        }
    }
}
