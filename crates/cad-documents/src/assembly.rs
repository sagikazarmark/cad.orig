//! Bind both registered assembly versions to the same compiled component set.
use cad_assembly::{Component, Resolver, Snapshots, reference::Reference};
use generators::primitives::Primitives;
use parameters::{Design, Diagnostic};
use std::sync::LazyLock;

#[cfg(test)]
mod tests;

/// The full catalog only permits construction with its own kernel feature.
#[cfg_attr(
    not(feature = "kernel"),
    doc = r#"
```compile_fail,E0277
fn require_build<R: cad_assembly::BuildResolver>() {}
require_build::<cad_documents::assembly::Catalog>();
```
"#
)]
#[derive(Clone, Debug, PartialEq)]
pub struct Catalog;

/// Components offered for insertion, excluding internal layout and snapshot types.
pub fn components() -> Vec<parameters::Spec> {
    generators::primitives::components()
}

pub type Document = cad_assembly::Document<Catalog>;
pub mod v2 {
    pub type Document = cad_assembly::v2::Document<super::Catalog>;
    #[cfg(test)]
    mod tests;
}

#[cfg(feature = "kernel")]
impl cad_assembly::BuildResolver for Catalog {
    const MANUFACTURING: Option<cad_kit::ManufacturingPolicy> =
        Some(crate::manufacturing::assembly_policy);
}

impl Resolver for Catalog {
    fn default_document() -> Document {
        let mount = Primitives::default_document();
        Document::new(mount.definitions, mount.instances)
    }

    fn lookup(model: &str) -> Option<&'static Component> {
        static EXTRA: LazyLock<[Component; 2]> = LazyLock::new(|| {
            let frames = |design: &Design| {
                parameters::decode::<cad_solid::Document>(&design.parameters)
                    .expect("validated snapshot")
                    .keyed_frames()
                    .unwrap_or_default()
            };
            #[cfg(not(feature = "kernel"))]
            let solid = Component::snapshot::<cad_solid::Document>(frames);
            #[cfg(feature = "kernel")]
            let solid = Component::buildable_snapshot::<cad_solid::Document>(frames, |design| {
                let part = parameters::decode::<cad_solid::Document>(&design.parameters)
                    .map_err(cad_kit::BuildFailure)?;
                Ok(part
                    .compile()
                    .map_err(cad_kit::BuildFailure)?
                    .assembly_signature())
            });
            #[cfg(feature = "kernel")]
            let reference = Component::buildable::<Reference>();
            #[cfg(not(feature = "kernel"))]
            let reference = Component::of::<Reference>();
            [reference, solid]
        });
        Primitives::lookup(model).or_else(|| EXTRA.iter().find(|c| c.spec().id == model))
    }
}

impl Snapshots for Catalog {
    fn check_snapshot(part: &Design) -> Result<(), Diagnostic> {
        crate::open_solid(part).map(drop)
    }
}

pub fn reference_only(design: &Design) -> bool {
    cad_assembly::reference_only::<Catalog>(design)
}
