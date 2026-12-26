//! Catalog binding for project operations.
use cad_project::{Comparison, Resolver};
use parameters::{Design, Diagnostic};

#[derive(Clone, Debug, PartialEq)]
pub struct Catalog;

pub type Project = cad_project::Project<Catalog>;
pub type Writer = cad_project::Writer<Catalog>;

impl Resolver for Catalog {
    fn migrate(design: Design) -> Result<Design, Vec<Diagnostic>> {
        if design.model == "assembly" && design.model_version == 1 {
            crate::assembly::v2::Document::migrate(&design)
        } else {
            Ok(design)
        }
    }

    fn validate(design: &Design) -> Vec<Diagnostic> {
        crate::validate(design)
    }

    fn fork_origin(source_model: &str, derived_model: &str) -> bool {
        crate::supports_materialize(source_model) && derived_model == "assembly"
    }

    fn materialize(source: &Design) -> Result<Design, Vec<Diagnostic>> {
        crate::materialize(source).map(|layout| Design::new(&layout.document))
    }

    fn comparison(model: &str) -> Option<Comparison> {
        let entry = crate::registered(model)?;
        Some(Comparison {
            schema: &entry.spec.schema,
            ordered: entry.ordered,
        })
    }
}

pub fn checked(design: Design) -> Result<Design, String> {
    cad_project::checked::<Catalog>(design)
}

pub fn compare(old: &Design, new: &Design) -> Result<Vec<String>, String> {
    cad_project::compare::<Catalog>(old, new)
}

#[cfg(test)]
mod tests;
