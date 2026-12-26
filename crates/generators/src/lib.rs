//! Typed part families and layout recipes using a bounded component set.
pub mod enclosure;
pub mod gauge;
pub mod gridfinity;
pub mod primitives;
pub mod rack;
pub mod subrack;
pub mod washer;

/// Expand a typed recipe. The catalog checks the complete Design before decoding it.
pub trait LayoutRecipe: parameters::Parameters {
    fn expand(&self) -> Result<Expansion, Vec<parameters::Diagnostic>>;
}

pub struct Expansion<R = primitives::Primitives> {
    pub document: cad_assembly::v2::Document<R>,
    pub report: serde_json::Value,
    pub text: String,
    pub key: &'static str,
    pub prototype: Option<&'static [&'static str]>,
}
